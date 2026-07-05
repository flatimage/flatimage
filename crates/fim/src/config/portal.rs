//! Where any instance's portal FIFOs live on disk — the topology the
//! daemon and dispatcher payloads are built from.

use super::logs;
use super::paths::Dir;
use crate::portal::daemon::{Daemon, Mode};
use crate::portal::dispatcher::Dispatcher;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The portal paths of any instance, derived from the app tree.
pub struct Portal<'a> {
  dir: &'a Dir,
}

impl<'a> Portal<'a> {
  pub fn new(dir: &'a Dir) -> Portal<'a> {
    Portal { dir }
  }

  /// `{instance(pid)}/portal`
  pub fn path_dir_portal(&self, pid: i32) -> PathBuf {
    self.dir.path_dir_instance_of(pid).join("portal")
  }

  /// `{portal(pid)}/dispatcher/fifo` — where the dispatcher creates the
  /// per-command FIFOs.
  pub fn path_dir_fifo_dispatcher(&self, pid: i32) -> PathBuf {
    self.path_dir_portal(pid).join("dispatcher").join("fifo")
  }

  /// `{portal(pid)}/daemon/{mode}.fifo` — the daemon's listen FIFO.
  pub fn path_fifo_daemon(&self, pid: i32, mode: Mode) -> PathBuf {
    self.path_dir_portal(pid).join("daemon").join(format!("{mode}.fifo"))
  }

  /// `{portal(pid)}/daemon/{mode}.heartbeat.fifo`
  pub fn path_fifo_heartbeat(&self, pid: i32, mode: Mode) -> PathBuf {
    self
      .path_dir_portal(pid)
      .join("daemon")
      .join(format!("{mode}.heartbeat.fifo"))
  }

  /// Build the daemon payload for instance `pid`.
  pub fn daemon(&self, pid: i32, mode: Mode, path_bin_daemon: &Path) -> Daemon {
    Daemon {
      mode,
      pid_reference: std::process::id() as i32,
      path_bin_daemon: path_bin_daemon.to_path_buf(),
      path_fifo_listen: self.path_fifo_daemon(pid, mode),
      path_fifo_heartbeat: self.path_fifo_heartbeat(pid, mode),
    }
  }

  /// Build the dispatcher payload targeting instance `pid`.
  pub fn dispatcher(&self, pid: i32, mode: Mode, logs: &logs::Dispatcher) -> Result<Dispatcher> {
    let path_file_log = logs.path_file(mode, pid);
    crate::internal::fs::Fs::create_parent(&path_file_log)?;
    Ok(Dispatcher {
      path_dir_fifo: self.path_dir_fifo_dispatcher(pid),
      path_fifo_daemon: self.path_fifo_daemon(pid, mode),
      path_file_log,
    })
  }
}

/// The channels of one portal-executed command. The caller and the process it
/// runs sit on opposite sides of the PID namespace, so every stream and signal
/// between them crosses as a named pipe under `{fifo_dir}/{pid}/`. Serialized
/// flat into the portal request message, so the field names are the wire keys.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandFifos {
  pub stdin: PathBuf,
  pub stdout: PathBuf,
  pub stderr: PathBuf,
  pub exit: PathBuf,
  pub pid: PathBuf,
  pub heartbeat: PathBuf,
  pub signal: PathBuf,
}

impl CommandFifos {
  pub fn new(path_dir_fifo: &Path, pid: i32) -> CommandFifos {
    let dir = path_dir_fifo.join(pid.to_string());
    CommandFifos {
      stdin: dir.join("stdin.fifo"),
      stdout: dir.join("stdout.fifo"),
      stderr: dir.join("stderr.fifo"),
      exit: dir.join("exit.fifo"),
      pid: dir.join("pid.fifo"),
      heartbeat: dir.join("heartbeat.fifo"),
      signal: dir.join("signal.fifo"),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::common::{FIM_COMMIT, FIM_TIMESTAMP};

  fn dir() -> Dir {
    Dir::from_parts(Path::new("/apps/tool"), None).unwrap()
  }

  #[test]
  fn fifo_topology_is_per_instance_and_per_mode() {
    let d = dir();
    let portal = Portal::new(&d);
    let base = format!("/tmp/fim/app/{FIM_COMMIT}_{FIM_TIMESTAMP}/instance/7/portal");
    assert_eq!(portal.path_dir_portal(7), PathBuf::from(&base));
    assert_eq!(portal.path_dir_fifo_dispatcher(7), PathBuf::from(format!("{base}/dispatcher/fifo")));
    assert_eq!(portal.path_fifo_daemon(7, Mode::Guest), PathBuf::from(format!("{base}/daemon/guest.fifo")));
    assert_eq!(portal.path_fifo_heartbeat(7, Mode::Host), PathBuf::from(format!("{base}/daemon/host.heartbeat.fifo")));
  }

  #[test]
  fn daemon_payload_carries_the_instance_fifos() {
    let d = dir();
    let daemon = Portal::new(&d).daemon(7, Mode::Guest, Path::new("/a/bin/fim_portal_daemon"));
    assert_eq!(daemon.mode, Mode::Guest);
    assert_eq!(daemon.path_bin_daemon, PathBuf::from("/a/bin/fim_portal_daemon"));
    assert_eq!(daemon.path_fifo_listen, Portal::new(&d).path_fifo_daemon(7, Mode::Guest));
    assert_eq!(daemon.pid_reference, std::process::id() as i32);
  }

  #[test]
  fn command_fifos_scope_by_pid_under_the_fifo_dir() {
    let fifos = CommandFifos::new(Path::new("/p/dispatcher/fifo"), 42);
    assert_eq!(fifos.stdin, PathBuf::from("/p/dispatcher/fifo/42/stdin.fifo"));
    assert_eq!(fifos.exit, PathBuf::from("/p/dispatcher/fifo/42/exit.fifo"));
    assert_eq!(fifos.signal, PathBuf::from("/p/dispatcher/fifo/42/signal.fifo"));
  }
}
