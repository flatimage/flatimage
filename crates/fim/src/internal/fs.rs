//! Filesystem conveniences over `std::fs`, shaped for the trees the
//! runtime creates and leaves behind.

use anyhow::{Context, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Filesystem operations shared across the crate.
pub struct Fs;

impl Fs {
  /// Idempotent recursive mkdir; returns the path for chaining.
  pub fn create_directories(path: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(path).with_context(|| format!("create_directories '{}'", path.display()))?;
    Ok(path.to_path_buf())
  }

  /// Idempotent recursive mkdir of `path`'s parent. A path without a parent
  /// is a no-op.
  pub fn create_parent(path: &Path) -> Result<()> {
    match path.parent() {
      Some(parent) => Fs::create_directories(parent).map(|_| ()),
      None => Ok(()),
    }
  }

  /// Regular files directly under `dir`.
  pub fn regular_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("read_dir '{}'", dir.display()))? {
      let path = entry?.path();
      if path.is_file() {
        out.push(path);
      }
    }
    Ok(out)
  }

  /// Canonicalize (resolves symlinks); POSIX `realpath`-like.
  pub fn realpath(path: &Path) -> Result<PathBuf> {
    std::fs::canonicalize(path).with_context(|| format!("realpath '{}'", path.display()))
  }

  /// Remove `path` if present; true when a file was actually removed.
  pub fn remove_if_present(path: &Path) -> bool {
    if !path.exists() {
      return false;
    }
    match std::fs::remove_file(path) {
      Ok(()) => {
        log::debug!("Removed file '{}'", path.display());
        true
      }
      Err(e) => {
        log::error!("Could not remove '{}': {e}", path.display());
        false
      }
    }
  }

  /// Copy bytes `[range.0, range.1)` from `src` to `dst`.
  pub fn copy_range(src: &Path, dst: &Path, range: (u64, u64)) -> Result<()> {
    let mut f_in = File::open(src).with_context(|| format!("open in '{}'", src.display()))?;
    let mut f_out = File::create(dst).with_context(|| format!("open out '{}'", dst.display()))?;
    f_in.seek(SeekFrom::Start(range.0))?;
    let mut remaining = range.1.saturating_sub(range.0);
    let mut buf = [0u8; 4096];
    while remaining > 0 {
      let want = remaining.min(buf.len() as u64) as usize;
      f_in.read_exact(&mut buf[..want])?;
      f_out.write_all(&buf[..want])?;
      remaining -= want as u64;
    }
    Ok(())
  }

  /// Recursive remove matched to the trees the runtime leaves behind: the
  /// bare rmdir runs first (an empty directory is removable through a
  /// writable parent regardless of its own mode or owner — this alone
  /// disposes of the kernel overlayfs `work` dir, created with mode 0000),
  /// with a chmod-then-recurse fallback for non-empty directories. Symlinks
  /// are removed, never followed. A path that vanishes mid-removal counts as
  /// success, so concurrent removers race harmlessly.
  pub fn remove_directories(path: &Path) -> Result<()> {
    use std::io::ErrorKind;
    let meta = match std::fs::symlink_metadata(path) {
      Ok(meta) => meta,
      Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
      Err(e) => return Err(e).with_context(|| format!("remove_directories '{}'", path.display())),
    };
    if !meta.is_dir() {
      return match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| context_owner(path, &meta)),
      };
    }
    // Bare rmdir first: needs only write+execute on the parent.
    match std::fs::remove_dir(path) {
      Ok(()) => return Ok(()),
      Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
      Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => {}
      Err(e) => return Err(e).with_context(|| context_owner(path, &meta)),
    }
    // Non-empty: make it enumerable for the owner (mode-0 dirs), recurse,
    // then remove the emptied directory. The chmod is best-effort — it can
    // only fail for a foreign owner, and then read_dir reports the error.
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
    for entry in std::fs::read_dir(path).with_context(|| context_owner(path, &meta))? {
      let entry = entry.with_context(|| context_owner(path, &meta))?;
      Fs::remove_directories(&entry.path())?;
    }
    match std::fs::remove_dir(path) {
      Ok(()) => Ok(()),
      Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
      Err(e) => Err(e).with_context(|| context_owner(path, &meta)),
    }
  }
}

/// Error context naming the path and its owning uid — the uid tells a user
/// why a leftover from a root run cannot be removed without root.
fn context_owner(path: &Path, meta: &std::fs::Metadata) -> String {
  use std::os::unix::fs::MetadataExt;
  format!("remove '{}' (owner uid {})", path.display(), meta.uid())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::os::unix::fs::PermissionsExt;

  // A real on-disk tree for one test, removed on drop.
  struct Tree {
    root: PathBuf,
  }

  impl Tree {
    fn new(tag: &str) -> Tree {
      let root = std::env::temp_dir().join(format!("fim-fs-{tag}-{}", std::process::id()));
      std::fs::create_dir_all(&root).unwrap();
      Tree { root }
    }
  }

  impl Drop for Tree {
    fn drop(&mut self) {
      let _ = Fs::remove_directories(&self.root);
    }
  }

  fn chmod0(path: &Path) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
  }

  #[test]
  fn missing_path_is_ok() {
    let tree = Tree::new("missing");
    assert!(Fs::remove_directories(&tree.root.join("no-such-entry")).is_ok());
  }

  #[test]
  fn plain_file_is_removed() {
    let tree = Tree::new("file");
    let file = tree.root.join("file.txt");
    std::fs::write(&file, b"bytes").unwrap();
    Fs::remove_directories(&file).unwrap();
    assert!(!file.exists());
  }

  // The kernel-shaped leftover: overlayfs creates `work` inside the
  // workdir with mode 0000, which std::fs::remove_dir_all cannot open;
  // the rmdir-first path removes it regardless of its mode.
  #[test]
  fn empty_mode0_dir_is_removed() {
    let tree = Tree::new("mode0-empty");
    let dir = tree.root.join("work");
    std::fs::create_dir_all(&dir).unwrap();
    chmod0(&dir);
    Fs::remove_directories(&dir).unwrap();
    assert!(!dir.exists());
  }

  // The owner case for a non-empty mode-0 dir: chmod restores access,
  // then the recursion drains the contents.
  #[test]
  fn tree_with_a_populated_mode0_subdir_is_removed() {
    let tree = Tree::new("mode0-populated");
    let top = tree.root.join("pid");
    let inner = top.join("work");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("leftover.tmp"), b"junk").unwrap();
    chmod0(&inner);
    Fs::remove_directories(&top).unwrap();
    assert!(!top.exists());
  }

  // Symlinks are unlinked, never followed: the link target survives.
  #[test]
  fn symlink_is_removed_without_touching_its_target() {
    let tree = Tree::new("symlink");
    let target = tree.root.join("target");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("keep.txt"), b"keep").unwrap();
    let top = tree.root.join("tree");
    std::fs::create_dir_all(&top).unwrap();
    std::os::unix::fs::symlink(&target, top.join("link")).unwrap();
    Fs::remove_directories(&top).unwrap();
    assert!(!top.exists());
    assert!(target.join("keep.txt").exists());
  }

  // NotFound tolerance: a second remover racing the first sees success.
  #[test]
  fn second_call_after_success_is_ok() {
    let tree = Tree::new("idempotent");
    let dir = tree.root.join("dir");
    std::fs::create_dir_all(&dir).unwrap();
    Fs::remove_directories(&dir).unwrap();
    assert!(Fs::remove_directories(&dir).is_ok());
  }

  struct TempFile(PathBuf);

  impl TempFile {
    fn new(name: &str, content: &[u8]) -> TempFile {
      let path = std::env::temp_dir().join(format!("fim-fs-copy-{}-{name}", std::process::id()));
      std::fs::write(&path, content).unwrap();
      TempFile(path)
    }

    fn empty(name: &str) -> TempFile {
      let path = std::env::temp_dir().join(format!("fim-fs-copy-{}-{name}", std::process::id()));
      let _ = std::fs::remove_file(&path);
      TempFile(path)
    }
  }

  impl Drop for TempFile {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }

  #[test]
  fn copy_range_creates_the_output_with_the_full_range() {
    let payload: Vec<u8> = (0u32..1000).map(|i| (i % 251) as u8).collect();
    let src = TempFile::new("full-src", &payload);
    let dst = TempFile::empty("full-dst");
    Fs::copy_range(&src.0, &dst.0, (0, payload.len() as u64)).unwrap();
    assert_eq!(std::fs::read(&dst.0).unwrap(), payload);
  }

  #[test]
  fn copy_range_slices_the_requested_range() {
    let src = TempFile::new("range-src", b"0123456789AB");
    let dst = TempFile::empty("range-dst");
    Fs::copy_range(&src.0, &dst.0, (3, 9)).unwrap();
    assert_eq!(std::fs::read(&dst.0).unwrap(), b"345678");
  }

  #[test]
  fn copy_range_errors_on_a_missing_input() {
    let missing = std::env::temp_dir().join("fim-fs-copy-missing-input");
    let dst = TempFile::empty("missing-dst");
    assert!(Fs::copy_range(&missing, &dst.0, (0, 4)).is_err());
  }

  #[test]
  fn copy_range_with_an_empty_range_writes_an_empty_file() {
    let src = TempFile::new("empty-src", b"payload");
    let dst = TempFile::empty("empty-dst");
    Fs::copy_range(&src.0, &dst.0, (5, 5)).unwrap();
    assert_eq!(std::fs::read(&dst.0).unwrap(), b"");
  }

  #[test]
  fn copy_range_spans_multiple_internal_buffers() {
    // 3 full 4096-byte chunks plus a 123-byte tail exercises the loop.
    let payload: Vec<u8> = (0u32..(3 * 4096 + 123)).map(|i| (i % 251) as u8).collect();
    let src = TempFile::new("large-src", &payload);
    let dst = TempFile::empty("large-dst");
    Fs::copy_range(&src.0, &dst.0, (0, payload.len() as u64)).unwrap();
    assert_eq!(std::fs::read(&dst.0).unwrap(), payload);
  }
}
