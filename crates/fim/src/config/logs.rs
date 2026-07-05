//! Each subsystem's log set. The types are used qualified (`logs::Daemon`);
//! the module name supplies the context for their head nouns.

use crate::internal::payload::Payload;
use crate::portal::daemon::Mode;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The sandbox backend's logs.
#[derive(Clone, Debug)]
pub struct Sandbox {
  pub path_file_apparmor: PathBuf,
  pub path_file_capsule: PathBuf,
}

impl Sandbox {
  pub fn new(path_dir_log: &Path) -> Sandbox {
    Sandbox {
      path_file_apparmor: path_dir_log.join("apparmor.log"),
      path_file_capsule: path_dir_log.join("capsule.log"),
    }
  }
}

/// The filesystem stack's logs, one file per FUSE backend + the janitor.
#[derive(Clone, Debug)]
pub struct Filesystems {
  pub path_file_dwarfs: PathBuf,
  pub path_file_ciopfs: PathBuf,
  pub path_file_overlayfs: PathBuf,
  pub path_file_unionfs: PathBuf,
  pub path_file_janitor: PathBuf,
}

impl Filesystems {
  pub fn new(path_dir_log: &Path) -> Filesystems {
    Filesystems {
      path_file_dwarfs: path_dir_log.join("dwarfs.log"),
      path_file_ciopfs: path_dir_log.join("ciopfs.log"),
      path_file_overlayfs: path_dir_log.join("overlayfs.log"),
      path_file_unionfs: path_dir_log.join("unionfs.log"),
      path_file_janitor: path_dir_log.join("janitor.log"),
    }
  }
}

/// The portal daemon's logs (serialized to the daemon binary via
/// `FIM_DAEMON_LOG`); `child`/`grand` are per-connection pid.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Daemon {
  pub path_dir_log: PathBuf,
}

impl Daemon {
  pub fn new(path_dir_log: &Path) -> Daemon {
    Daemon {
      path_dir_log: path_dir_log.to_path_buf(),
    }
  }

  /// `daemon.log`
  pub fn path_file_parent(&self) -> PathBuf {
    self.path_dir_log.join("daemon.log")
  }
  /// `{pid}/child.log`
  pub fn path_file_child(&self, pid: i32) -> PathBuf {
    self.path_dir_log.join(pid.to_string()).join("child.log")
  }
  /// `{pid}/grand.log`
  pub fn path_file_grand(&self, pid: i32) -> PathBuf {
    self.path_dir_log.join(pid.to_string()).join("grand.log")
  }
}

impl Payload for Daemon {}

/// The portal dispatcher's logs, one file per (mode, pid).
#[derive(Clone, Debug)]
pub struct Dispatcher {
  pub path_dir_log: PathBuf,
}

impl Dispatcher {
  pub fn new(path_dir_log: &Path) -> Dispatcher {
    Dispatcher {
      path_dir_log: path_dir_log.to_path_buf(),
    }
  }

  /// `{mode}/{pid}.log`
  pub fn path_file(&self, mode: Mode, pid: i32) -> PathBuf {
    self.path_dir_log.join(mode.to_string()).join(format!("{pid}.log"))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn sandbox_and_filesystem_logs_are_fixed_files_under_their_dir() {
    let s = Sandbox::new(Path::new("/l/sandbox"));
    assert_eq!(s.path_file_apparmor, PathBuf::from("/l/sandbox/apparmor.log"));
    assert_eq!(s.path_file_capsule, PathBuf::from("/l/sandbox/capsule.log"));
    let f = Filesystems::new(Path::new("/l/fuse"));
    assert_eq!(f.path_file_dwarfs, PathBuf::from("/l/fuse/dwarfs.log"));
    assert_eq!(f.path_file_janitor, PathBuf::from("/l/fuse/janitor.log"));
  }

  #[test]
  fn daemon_logs_scope_child_and_grand_by_connection_pid() {
    let d = Daemon::new(Path::new("/l/daemon/host"));
    assert_eq!(d.path_file_parent(), PathBuf::from("/l/daemon/host/daemon.log"));
    assert_eq!(d.path_file_child(7), PathBuf::from("/l/daemon/host/7/child.log"));
    assert_eq!(d.path_file_grand(7), PathBuf::from("/l/daemon/host/7/grand.log"));
  }

  #[test]
  fn dispatcher_logs_scope_by_mode_and_pid() {
    let d = Dispatcher::new(Path::new("/l/dispatcher"));
    assert_eq!(d.path_file(Mode::Host, 9), PathBuf::from("/l/dispatcher/host/9.log"));
    assert_eq!(d.path_file(Mode::Guest, 9), PathBuf::from("/l/dispatcher/guest/9.log"));
  }
}
