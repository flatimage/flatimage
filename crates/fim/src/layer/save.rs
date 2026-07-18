//! The layer save pipeline: compress a directory (or the live overlay) into
//! a DwarFS layer and route it to the binary, a layers directory, or a file.
//! A layer appended to the binary is also recorded on the binary's layer
//! ledger (see `reserved::layer_kinds`), and a save from the live overlay
//! removes the compressed files from the overlay afterwards.

use super::frames::Frames;
use crate::config::{FlatImage, Naming};
use crate::internal::env::Env;
use crate::internal::hash::Sha256;
use crate::internal::process::Subprocess;
use crate::reserved::layer_kinds::{Entry, LayerKind};
use crate::reserved::Store;
use anyhow::{ensure, Context, Result};
use nix::unistd::{access, AccessFlags};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where a freshly-produced layer file lands: appended to the binary's
/// stack, auto-numbered inside a layers directory, or written to a literal
/// file path.
enum CommitMode {
  Binary,
  Layer,
  File,
}

/// One mkdwarfs compression run at a fixed level.
pub struct Compressor {
  level: u32,
}

impl Compressor {
  pub fn new(level: u32) -> Compressor {
    Compressor { level }
  }

  /// Build the mkdwarfs input list (paths relative to `src`, one per line)
  /// into `list` and compress `src` into `dst`. Regular files, symlinks,
  /// and empty directories are listed; unenterable directories are skipped
  /// with a warning.
  pub fn compress(&self, src: &Path, dst: &Path, list: &Path) -> Result<()> {
    // mkdwarfs accepts compression levels 0-9.
    let mkdwarfs = Env::search_path("mkdwarfs")?;
    ensure!(self.level <= 9, "Out-of-bounds compression level '{}'", self.level);

    log::debug!("Gathering files to compress...");
    let file_list = std::fs::File::create(list)
      .with_context(|| format!("Could not open list of files '{}' to compress", list.display()))?;
    let mut writer = BufWriter::new(file_list);
    Self::validate_source(src)?;

    let walker = walkdir::WalkDir::new(src)
      .follow_links(false)
      .into_iter()
      .filter_entry(|e| {
        // Skip subdirectories the walk cannot descend into (no r+x
        // permission) — mkdwarfs would abort on them mid-compression.
        // Returning false prunes the whole subtree. Depth 0 is `src`
        // itself, already validated and never pruned.
        if e.depth() > 0 && e.file_type().is_dir() && !Self::dir_enterable(e.path()) {
          log::warn!("Insufficient permissions to enter directory '{}'", e.path().display());
          return false;
        }
        true
      });

    for entry in walker.filter_map(|e| e.ok()) {
      // mkdwarfs wants list entries relative to the input root: strip
      // the `src` prefix, e.g. `<upper>/usr/bin/tool` → `usr/bin/tool`.
      // The root itself strips to an empty path and is not listed.
      let rel = match entry.path().strip_prefix(src) {
        Ok(r) if !r.as_os_str().is_empty() => r,
        _ => continue,
      };
      let ft = entry.file_type();
      if ft.is_file() || ft.is_symlink() {
        writeln!(writer, "{}", rel.to_string_lossy())?;
      } else if ft.is_dir() {
        // An empty directory must be listed explicitly to appear in
        // the image; a non-empty one is created implicitly by the
        // paths listed inside it. Unreadable counts as non-empty.
        if std::fs::read_dir(entry.path())
          .map(|mut d| d.next().is_none())
          .unwrap_or(false)
        {
          writeln!(writer, "{}", rel.to_string_lossy())?;
        }
      } else {
        log::debug!("Ignoring file '{}'", entry.path().display());
      }
    }
    writer.flush().context("write compression list")?;

    log::debug!("Compression level: '{}'", self.level);
    log::debug!("Compress filesystem to '{}'", dst.display());
    let code = Subprocess::run(
      Command::new(mkdwarfs)
        .arg("-f")
        .arg("-i")
        .arg(src)
        .arg("-o")
        .arg(dst)
        .arg("-l")
        .arg(self.level.to_string())
        .arg("--input-list")
        .arg(list),
    )?;
    ensure!(code == 0, "mkdwarfs exited with code {code}");
    Ok(())
  }

  /// The pre-spawn source checks: mkdwarfs never runs on a missing or
  /// non-dir source (its own diagnostics would otherwise leak past the
  /// launcher).
  fn validate_source(src: &Path) -> Result<()> {
    ensure!(src.exists(), "Source directory '{}' does not exist", src.display());
    ensure!(src.is_dir(), "Source '{}' is not a directory", src.display());
    Ok(())
  }

  /// Whether a directory can be entered for the recursive walk (`R_OK | X_OK`).
  fn dir_enterable(path: &Path) -> bool {
    access(path, AccessFlags::R_OK | AccessFlags::X_OK).is_ok()
  }
}

/// Saves a source directory as a layer at a chosen destination.
pub struct Save<'a> {
  fim: &'a FlatImage,
}

impl<'a> Save<'a> {
  pub fn new(fim: &'a FlatImage) -> Save<'a> {
    Save { fim }
  }

  /// Save a layer. The source defaults to the live overlay (the upper
  /// dir); the destination defaults to the binary (appending to the
  /// in-binary stack).
  pub fn run(&self, path_from: Option<&Path>, path_to: Option<&Path>) -> Result<()> {
    let src: PathBuf = path_from
      .map(|p| p.to_path_buf())
      .unwrap_or_else(|| self.fim.config.fuse.path_dir_upper.clone());
    let is_live_overlay = path_from.is_none();

    let (mode, dst) = match path_to {
      None => (CommitMode::Binary, None),
      Some(to) if to.is_dir() => (CommitMode::Layer, Some(to.to_path_buf())),
      Some(to) => (CommitMode::File, Some(to.to_path_buf())),
    };

    let tmp = self.fim.paths.scratch.path_file_layer();
    let list = self.fim.paths.scratch.path_file_compression_list();
    Compressor::new(self.fim.config.fuse.compression_level).compress(&src, &tmp, &list)?;
    let path_bin = &self.fim.paths.bin.path_bin_self;
    let location = self.commit(mode, &tmp, dst.as_deref())?;

    // `location` is set only when the layer was appended into the
    // binary: record it on that binary's layer ledger. A layer saved
    // to an external file or directory is inside no binary, so there
    // is nothing to record.
    if let Some((offset, size)) = location {
      let digest = Sha256::hex_of_slice(path_bin, offset, size)?;
      Store::new(path_bin).layers().upsert(Entry {
        hash: digest,
        offset,
        size,
        kind: LayerKind::Committed,
        dst: None,
      })?;
    }

    // A save with no explicit source compressed the live overlay (the
    // writable upper dir). Its files now live in the layer, so remove
    // them from the overlay to reclaim space — same file list that fed
    // mkdwarfs. An explicit source directory is user data, left intact.
    if is_live_overlay {
      Self::prune(&src, &list);
    }
    Ok(())
  }

  /// Route the temp layer file to its destination, consuming it: appended to
  /// the binary (and removed), renamed to the next `layer-NNN.layer` in a
  /// directory, or renamed onto a not-yet-existing file path.
  fn commit(&self, mode: CommitMode, path_layer_tmp: &Path, dst: Option<&Path>) -> Result<Option<(u64, u64)>> {
    match mode {
      CommitMode::Binary => {
        let location = Frames::append(&self.fim.paths.bin.path_bin_self, path_layer_tmp)?;
        log::debug!("Included novel layer from file '{}'", path_layer_tmp.display());
        std::fs::remove_file(path_layer_tmp)
          .with_context(|| format!("Could not erase layer file '{}'", path_layer_tmp.display()))?;
        log::debug!("Filesystem appended to binary without errors");
        Ok(Some(location))
      }
      CommitMode::Layer => {
        let dst = dst.context("Layer mode requires a destination directory")?;
        ensure!(dst.is_dir(), "Destination should be a directory");
        let num = Self::next_layer_number(dst)?;
        let path_layer = Naming::path_file_layer_numbered(dst, num);
        log::debug!("Layer number: {num}");
        log::debug!("Layer path: {}", path_layer.display());
        std::fs::rename(path_layer_tmp, &path_layer)?;
        log::debug!("Layer saved to '{}'", path_layer.display());
        Ok(None)
      }
      CommitMode::File => {
        let dst = dst.context("File mode requires a destination path")?;
        ensure!(!dst.exists(), "Destination file already exists");
        std::fs::rename(path_layer_tmp, dst)?;
        log::debug!("Layer saved to '{}'", dst.display());
        Ok(None)
      }
    }
  }

  /// The next available `layer-NNN.layer` number in a managed layers
  /// directory (max + 1 across gaps, capped at 999). The name convention is
  /// parsed by [`Naming::layer_number`] — the same definition that writes it.
  fn next_layer_number(dir: &Path) -> Result<u32> {
    ensure!(dir.is_dir(), "Layers directory is missing or not a directory");
    let mut max: Option<u32> = None;
    for entry in std::fs::read_dir(dir)?.flatten() {
      if let Some(n) = Naming::layer_number(&entry.path()) {
        max = Some(max.map_or(n, |m| m.max(n)));
      }
    }
    let next = max.map_or(0, |m| m + 1);
    ensure!(next <= 999, "Maximum number of layers exceeded");
    Ok(next)
  }

  /// After a live-overlay commit, prune the source files referenced in the
  /// input list (each line a path relative to the overlay root), removing
  /// each file and any parent directory that becomes empty. Best-effort:
  /// failures only warn.
  fn prune(src: &Path, list: &Path) {
    let Ok(content) = std::fs::read_to_string(list) else {
      log::warn!("Could not open file list for erasing files...");
      return;
    };
    for line in content.lines() {
      let target = src.join(line);
      let is_dir = std::fs::symlink_metadata(&target).map(|m| m.is_dir()).unwrap_or(false);
      if is_dir {
        if std::fs::remove_dir(&target).is_err() {
          log::warn!("Could not remove directory {}", target.display());
        }
      } else if std::fs::remove_file(&target).is_err() {
        log::warn!("Could not remove file {}", target.display());
      }
      if let Some(parent) = target.parent() {
        if std::fs::read_dir(parent)
          .map(|mut d| d.next().is_none())
          .unwrap_or(false)
          && std::fs::remove_dir(parent).is_err()
        {
          log::warn!("Could not remove directory {}", parent.display());
        }
      }
    }
    log::debug!("Finished erasing files");
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::PathBuf;

  /// A per-test temp directory removed on drop.
  struct Dir(PathBuf);

  impl Dir {
    fn new(name: &str) -> Dir {
      let path = std::env::temp_dir().join(format!("fim-layer-test-{}-{name}", std::process::id()));
      let _ = std::fs::remove_dir_all(&path);
      std::fs::create_dir_all(&path).unwrap();
      Dir(path)
    }
  }

  impl Drop for Dir {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.0);
    }
  }

  #[test]
  fn next_layer_number_starts_at_zero_in_an_empty_dir() {
    let dir = Dir::new("num-empty");
    assert_eq!(Save::next_layer_number(&dir.0).unwrap(), 0);
  }

  #[test]
  fn next_layer_number_is_max_plus_one_across_gaps() {
    let dir = Dir::new("num-gaps");
    std::fs::write(dir.0.join("layer-000.layer"), b"x").unwrap();
    std::fs::write(dir.0.join("layer-002.layer"), b"x").unwrap();
    std::fs::write(dir.0.join("unrelated.txt"), b"x").unwrap();
    assert_eq!(Save::next_layer_number(&dir.0).unwrap(), 3);
  }

  #[test]
  fn next_layer_number_rejects_past_the_maximum() {
    let dir = Dir::new("num-max");
    std::fs::write(dir.0.join("layer-999.layer"), b"x").unwrap();
    let err = Save::next_layer_number(&dir.0).unwrap_err();
    assert_eq!(err.to_string(), "Maximum number of layers exceeded");
  }

  #[test]
  fn next_layer_number_requires_a_directory() {
    let dir = Dir::new("num-missing");
    let err = Save::next_layer_number(&dir.0.join("absent")).unwrap_err();
    assert_eq!(err.to_string(), "Layers directory is missing or not a directory");
  }

  #[test]
  fn source_validation_rejects_a_missing_directory() {
    let dir = Dir::new("src-missing");
    let src = dir.0.join("absent");
    let err = Compressor::validate_source(&src).unwrap_err();
    assert_eq!(err.to_string(), format!("Source directory '{}' does not exist", src.display()));
  }

  #[test]
  fn source_validation_rejects_a_non_directory() {
    let dir = Dir::new("src-file");
    let src = dir.0.join("file.txt");
    std::fs::write(&src, b"x").unwrap();
    let err = Compressor::validate_source(&src).unwrap_err();
    assert_eq!(err.to_string(), format!("Source '{}' is not a directory", src.display()));
  }

  #[test]
  fn prune_removes_listed_files_and_emptied_parents() {
    let dir = Dir::new("prune");
    let src = dir.0.join("overlay");
    std::fs::create_dir_all(src.join("usr/bin")).unwrap();
    std::fs::write(src.join("usr/bin/tool"), b"x").unwrap();
    std::fs::write(src.join("keep.txt"), b"x").unwrap();
    // An empty directory is listed the same as a file; prune must remove
    // it with remove_dir rather than warning and leaving it behind.
    std::fs::create_dir_all(src.join("sys")).unwrap();
    let list = dir.0.join("compression.list");
    std::fs::write(&list, "usr/bin/tool\nsys\n").unwrap();
    Save::prune(&src, &list);
    assert!(!src.join("usr/bin/tool").exists());
    assert!(!src.join("usr/bin").exists());
    assert!(!src.join("sys").exists());
    assert!(src.join("keep.txt").exists());
  }
}
