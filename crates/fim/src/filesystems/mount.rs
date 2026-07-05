//! FUSE mounts as owned objects: a filesystem is alive while its [`Mount`]
//! is held and is torn down on drop.

use crate::internal::env::Env;
use crate::internal::ffi::Cstr;
use crate::internal::process::{DieWithParent, Subprocess};
use anyhow::{bail, ensure, Context, Result};
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const FUSE_SUPER_MAGIC: u64 = 0x6573_5546;

/// One path in its role as a FUSE mountpoint: detection, the wait-for-mount
/// handshake, and the lazy unmount.
pub struct Mountpoint<'a>(&'a Path);

impl<'a> Mountpoint<'a> {
  pub fn new(path: &'a Path) -> Mountpoint<'a> {
    Mountpoint(path)
  }

  /// True iff the path is the mount point of a FUSE filesystem.
  pub fn is_fuse(&self) -> Result<bool> {
    let c = Cstr::path(self.0)?;
    // SAFETY: buf is written by statfs; we only read it on success.
    let mut buf: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut buf) } < 0 {
      bail!("statfs('{}'): {}", self.0.display(), std::io::Error::last_os_error());
    }
    Ok(buf.f_type as u64 == FUSE_SUPER_MAGIC)
  }

  /// Block until the path becomes a FUSE mount, failing fast if the mount
  /// `child` exits first, or after a 60-second timeout.
  ///
  /// The mount check runs BEFORE the child-exit check: a FUSE helper
  /// launched without `-f` (ciopfs) daemonizes, so its direct child exits 0
  /// right after libfuse completes the mount — a visible mount must count
  /// as success even when that exit lands in the same poll interval. A
  /// helper that dies without mounting still fails on the next iteration.
  pub fn wait_mounted(&self, child: &mut Child) -> Result<()> {
    let start = Instant::now();
    loop {
      if self.is_fuse()? {
        return Ok(());
      }
      if let Some(status) = child.try_wait().context("try_wait on FUSE child")? {
        bail!("FUSE process exited ({:?}) before mount appeared at '{}'", status.code(), self.0.display());
      }
      ensure!(start.elapsed() <= Duration::from_secs(60), "timed out waiting for FUSE mount '{}'", self.0.display());
      std::thread::sleep(Duration::from_millis(50));
    }
  }

  /// Lazily unmount via `fusermount -zu`, then wait for the detach.
  pub fn unmount(&self) -> Result<i32> {
    let fusermount = Env::search_path("fusermount")?;
    let code = Subprocess::run(Command::new(fusermount).arg("-zu").arg(self.0))?;
    log::debug!("unmount '{}' -> {code}", self.0.display());
    // The filesystem can stay busy for a moment after fusermount returns.
    while self.is_fuse()? {
      std::thread::sleep(Duration::from_millis(100));
    }
    Ok(code)
  }
}

/// DwarFS image identification.
pub struct Dwarfs;

impl Dwarfs {
  /// Whether `path` holds a DwarFS image at `offset` (magic `DWARFS`).
  pub fn is_image(path: &Path, offset: u64) -> bool {
    let read = || -> std::io::Result<bool> {
      let mut file = std::fs::File::open(path)?;
      file.seek(SeekFrom::Start(offset))?;
      let mut magic = [0u8; 6];
      file.read_exact(&mut magic)?;
      Ok(&magic == b"DWARFS")
    };
    read().unwrap_or(false)
  }
}

/// What to spawn at the mountpoint — one variant per FUSE backend,
/// carrying exactly the inputs that backend needs.
pub enum Backend<'a> {
  /// A DwarFS image slice, read-only: a high-compression filesystem with
  /// on-the-fly decompression, mounted from a byte offset within the
  /// FlatImage binary (or a standalone layer file).
  Dwarfs {
    path_file_image: &'a Path,
    offset: u64,
    size_image: u64,
  },
  /// A case-insensitive (ciopfs) view of `path_dir_lower` at the
  /// mountpoint: CIOPFS maps requested names onto the on-disk ones, so
  /// `File.txt`, `file.txt`, and `FILE.TXT` all resolve to the same file
  /// — useful for Windows applications under Wine. The lower dir holds
  /// the actual case-sensitive files.
  Ciopfs { path_dir_lower: &'a Path },
  /// fuse-overlayfs: copy-on-write over the read-only layers with a
  /// writable upper.
  Overlayfs {
    path_dir_upper: &'a Path,
    path_dir_work: &'a Path,
    layers: &'a [PathBuf],
  },
  /// unionfs-fuse — the copy-on-write overlay with the broadest
  /// compatibility, used where fuse-overlayfs or the builtin overlay
  /// cannot be. `read_only` marks every branch RO for a host-readable
  /// merge that must never write the upper (two writers to one upper
  /// corrupt it; the same directory is shared with bwrap's native
  /// overlay).
  Unionfs {
    path_dir_upper: &'a Path,
    layers: &'a [PathBuf],
    read_only: bool,
  },
}

impl Backend<'_> {
  /// Backend name for error messages.
  fn name(&self) -> &'static str {
    match self {
      Backend::Dwarfs { .. } => "dwarfs",
      Backend::Ciopfs { .. } => "ciopfs",
      Backend::Overlayfs { .. } => "fuse-overlayfs",
      Backend::Unionfs { .. } => "unionfs-fuse",
    }
  }

  /// Build the spawn command for this backend at `path_dir_mount`,
  /// validating that the directories it spawns over exist.
  fn command(&self, path_dir_mount: &Path) -> Result<Command> {
    ensure!(path_dir_mount.is_dir(), "'{}' does not exist or is not a directory", path_dir_mount.display());
    match self {
      Backend::Dwarfs {
        path_file_image,
        offset,
        size_image,
      } => {
        ensure!(path_file_image.is_file(), "'{}' does not exist or is not a regular file", path_file_image.display());
        let bin = Env::search_path("dwarfs")?;
        let opts = format!(
          "uid={},gid={},auto_unmount,offset={offset},imagesize={size_image}",
          nix::unistd::getuid(),
          nix::unistd::getgid(),
        );
        let mut cmd = Command::new(bin);
        cmd
          .arg(path_file_image)
          .arg(path_dir_mount)
          .args(["-f", "-o"])
          .arg(opts);
        Ok(cmd)
      }
      Backend::Ciopfs { path_dir_lower } => {
        ensure!(path_dir_lower.is_dir(), "'{}' does not exist or is not a directory", path_dir_lower.display());
        let bin = Env::search_path("ciopfs")?;
        let mut cmd = Command::new(bin);
        cmd.arg(path_dir_lower).arg(path_dir_mount);
        Ok(cmd)
      }
      Backend::Overlayfs {
        path_dir_upper,
        path_dir_work,
        layers,
      } => {
        ensure!(path_dir_upper.is_dir(), "'{}' does not exist or is not a directory", path_dir_upper.display());
        let bin = Env::search_path("overlayfs")?;
        // `layers` arrive bottom-up; the `lowerdir=` option wants
        // top-down, hence the reversal.
        let lowerdir: String = layers
          .iter()
          .rev()
          .map(|p| p.to_string_lossy().into_owned())
          .collect::<Vec<_>>()
          .join(":");
        let mut cmd = Command::new(bin);
        cmd
          .arg("-f")
          .args(["-o", &format!("squash_to_uid={}", nix::unistd::getuid())])
          .args(["-o", &format!("squash_to_gid={}", nix::unistd::getgid())])
          .args(["-o", &format!("lowerdir={lowerdir}")])
          .args(["-o", &format!("upperdir={}", path_dir_upper.display())])
          .args(["-o", &format!("workdir={}", path_dir_work.display())])
          .arg(path_dir_mount);
        Ok(cmd)
      }
      Backend::Unionfs {
        path_dir_upper,
        layers,
        read_only,
      } => {
        ensure!(path_dir_upper.is_dir(), "'{}' does not exist or is not a directory", path_dir_upper.display());
        let bin = Env::search_path("unionfs")?;
        // The upper is the first branch; `layers` reversed follow
        // as RO branches (the list is bottom-up, branch priority
        // is first-wins).
        let mut branches = format!("{}={}", path_dir_upper.display(), if *read_only { "RO" } else { "RW" });
        for layer in layers.iter().rev() {
          branches.push_str(&format!(":{}=RO", layer.display()));
        }
        let mut cmd = Command::new(bin);
        cmd.arg("-f");
        // cow (copy-up to the writable branch) is meaningless with
        // no RW branch.
        if !*read_only {
          cmd.args(["-o", "cow"]);
        }
        cmd.arg(branches).arg(path_dir_mount);
        Ok(cmd)
      }
    }
  }
}

/// A mounted FUSE filesystem, unmounted on drop.
pub struct Mount {
  path_dir_mount: PathBuf,
  child: Option<Child>,
}

impl Mount {
  /// Spawn `backend`'s FUSE process at `path_dir_mount` — logging to
  /// `path_file_log`, dying with us — and wait until the mountpoint is a
  /// live FUSE mount.
  pub fn new(backend: Backend, path_dir_mount: &Path, path_file_log: &Path) -> Result<Mount> {
    let cmd = backend.command(path_dir_mount)?;
    spawn_fuse(cmd, path_dir_mount, path_file_log)
      .with_context(|| format!("Failed to mount {} at '{}'", backend.name(), path_dir_mount.display()))
  }

  /// The mountpoint that is unmounted/waited-on when this `Mount` drops.
  pub fn mountpoint(&self) -> &Path {
    &self.path_dir_mount
  }
}

impl Drop for Mount {
  fn drop(&mut self) {
    if let Err(e) = Mountpoint::new(&self.path_dir_mount).unmount() {
      log::debug!("could not unmount '{}': {e}", self.path_dir_mount.display());
    }
    if let Some(mut child) = self.child.take() {
      let pid = child.id() as i32;
      if pid > 0 {
        let _ = kill(Pid::from_raw(pid), Signal::SIGTERM);
      }
      let _ = child.wait();
    }
  }
}

/// Spawn `cmd` as a foreground FUSE process logging to `path_file_log`,
/// dying with us, and wait until `path_dir_mount` becomes a FUSE mount.
fn spawn_fuse(mut cmd: Command, path_dir_mount: &Path, path_file_log: &Path) -> Result<Mount> {
  let log = OpenOptions::new()
    .create(true)
    .append(true)
    .open(path_file_log)
    .with_context(|| format!("open fuse log '{}'", path_file_log.display()))?;
  let log_err = log.try_clone()?;
  cmd
    .stdout(Stdio::from(log))
    .stderr(Stdio::from(log_err))
    .die_with_parent(std::process::id() as i32);
  let mut child = cmd.spawn().context("failed to spawn FUSE process")?;
  Mountpoint::new(path_dir_mount)
    .wait_mounted(&mut child)
    .with_context(|| format!("failed to mount at '{}'", path_dir_mount.display()))?;
  Ok(Mount {
    path_dir_mount: path_dir_mount.to_path_buf(),
    child: Some(child),
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::internal::process::Subprocess;
  use std::path::PathBuf;

  struct TempDir(PathBuf);

  impl TempDir {
    fn new(name: &str) -> TempDir {
      let path = std::env::temp_dir().join(format!("fim-mount-test-{}-{name}", std::process::id()));
      let _ = std::fs::remove_dir_all(&path);
      std::fs::create_dir_all(&path).unwrap();
      TempDir(path)
    }
  }

  impl Drop for TempDir {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.0);
    }
  }

  /// Build a real DwarFS image (root file + nested file) and return
  /// `(image, mountpoint, log)` paths inside `dir`.
  fn dwarfs_fixture(dir: &TempDir) -> (PathBuf, PathBuf, PathBuf) {
    let src = dir.0.join("src");
    std::fs::create_dir_all(src.join("nested/deep")).unwrap();
    std::fs::write(src.join("hello.txt"), b"hello").unwrap();
    std::fs::write(src.join("nested/deep/file.txt"), b"nested-content").unwrap();

    let image = dir.0.join("fixture.dwarfs");
    let mkdwarfs = Env::search_path("mkdwarfs").unwrap();
    let code = Subprocess::run(
      Command::new(mkdwarfs)
        .arg("-i")
        .arg(&src)
        .arg("-o")
        .arg(&image)
        .args(["-l", "1"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null()),
    )
    .unwrap();
    assert_eq!(code, 0, "mkdwarfs must produce the fixture image");

    let mountpoint = dir.0.join("mnt");
    std::fs::create_dir_all(&mountpoint).unwrap();
    (image, mountpoint, dir.0.join("dwarfs.log"))
  }

  #[test]
  fn is_fuse_is_false_on_a_plain_directory() {
    let dir = TempDir::new("plain");
    assert!(!Mountpoint::new(&dir.0).is_fuse().unwrap());
  }

  #[test]
  fn is_fuse_errors_on_a_missing_path() {
    let missing = std::env::temp_dir().join("fim-mount-test-definitely-missing");
    assert!(Mountpoint::new(&missing).is_fuse().is_err());
  }

  #[test]
  fn wait_mounted_fails_fast_when_the_mount_process_dies() {
    let dir = TempDir::new("dead-child");
    let mut child = Command::new("false").spawn().unwrap();
    let err = Mountpoint::new(&dir.0).wait_mounted(&mut child).unwrap_err();
    assert!(err.to_string().contains("before mount appeared"), "unexpected error: {err}");
  }

  #[test]
  fn unmount_on_a_non_fuse_directory_reports_the_fusermount_failure() {
    let dir = TempDir::new("not-mounted");
    assert_ne!(Mountpoint::new(&dir.0).unmount().unwrap(), 0);
  }

  #[test]
  fn dwarfs_mount_is_detected_preserves_content_and_unmounts() {
    let dir = TempDir::new("roundtrip");
    let (image, mountpoint, log) = dwarfs_fixture(&dir);
    let size = std::fs::metadata(&image).unwrap().len();

    assert!(Dwarfs::is_image(&image, 0));
    let mounted = Mount::new(
      Backend::Dwarfs {
        path_file_image: &image,
        offset: 0,
        size_image: size,
      },
      &mountpoint,
      &log,
    )
    .unwrap();
    assert!(Mountpoint::new(&mountpoint).is_fuse().unwrap());
    assert_eq!(std::fs::read(mountpoint.join("hello.txt")).unwrap(), b"hello");
    assert_eq!(std::fs::read(mountpoint.join("nested/deep/file.txt")).unwrap(), b"nested-content");

    Mountpoint::new(&mountpoint).unmount().unwrap();
    assert!(!Mountpoint::new(&mountpoint).is_fuse().unwrap());
    drop(mounted);
  }

  #[test]
  fn is_image_rejects_a_non_dwarfs_file_and_a_missing_file() {
    let dir = TempDir::new("magic");
    let plain = dir.0.join("plain.bin");
    std::fs::write(&plain, b"NOTDWARFS").unwrap();
    assert!(!Dwarfs::is_image(&plain, 0));
    assert!(!Dwarfs::is_image(&dir.0.join("absent"), 0));
  }
}
