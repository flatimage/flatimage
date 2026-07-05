//! Per-data-dir instance registry: `{data}/work` holds one `<pid>` subdir
//! per instance. The subdir doubles as the overlayfs workdir for that
//! instance, so registration, busy-detection, and stale-entry sweeping all
//! operate on the same tree. Instance enumeration ([`Instance`]) lives here
//! too — knowing which instances exist is the same coordination concern.

use crate::config::{Dir, Host};
use crate::internal::env::Env;
use crate::internal::fs::Fs;
use crate::internal::pid::Pid;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// `/proc/<pid>/comm` (the process name), or empty if unreadable.
fn proc_comm(pid: i32) -> String {
  std::fs::read_to_string(Host::path_file_proc_comm(pid))
    .map(|s| s.trim_end().to_string())
    .unwrap_or_default()
}

/// A `<pid>` entry counts as a live instance only when that pid is alive
/// AND its `/proc/<pid>/comm` matches ours — a dead instance or a pid
/// recycled by an unrelated process neither blocks the wait nor survives
/// the sweep.
fn instance_live(pid: i32, our_comm: &str) -> bool {
  pid > 0 && Pid::alive(pid) && proc_comm(pid) == our_comm
}

/// The registry directory (`{data}/work`), spoken through the [`Dir`]
/// vocabulary.
pub struct Registry<'a> {
  dir: &'a Dir,
}

/// This process's entry (`work/<own-pid>`): created by
/// [`Registry::register`], removed with the whole subtree (registry entry +
/// kernel workdir) on drop. Best-effort — the janitor's backoff and the
/// next launch's sweep back it up.
pub struct Registration {
  path: PathBuf,
}

impl<'a> Registry<'a> {
  pub fn new(dir: &'a Dir) -> Registry<'a> {
    Registry { dir }
  }

  /// Register this process. Must run BEFORE [`Registry::wait_idle`]: a
  /// checker that registers after the check lets two racers both see an
  /// empty registry and both proceed.
  pub fn register(&self) -> Result<Registration> {
    let path = self.dir.path_dir_work_of(std::process::id() as i32);
    Fs::create_directories(&path)?;
    Ok(Registration { path })
  }

  /// The `(pid, path)` pairs parsed from the registry's subdirectories.
  fn entries(&self) -> Vec<(i32, PathBuf)> {
    std::fs::read_dir(self.dir.path_dir_work())
      .into_iter()
      .flatten()
      .flatten()
      .filter(|e| e.path().is_dir())
      .filter_map(|e| Some((e.file_name().to_string_lossy().parse::<i32>().ok()?, e.path())))
      .collect()
  }

  /// Block until no *other* live instance is registered, or fail after
  /// `timeout`.
  ///
  /// Only one instance may run per data directory, regardless of overlay
  /// backend: concurrent writers to the shared writable root corrupt it
  /// (the kernel/fuse overlay cannot share an upper). The check fails
  /// only when a genuine instance does not stop within the timeout
  /// window — a stale entry never blocks (see [`instance_live`]).
  pub fn wait_idle(&self, timeout: Duration) -> Result<()> {
    let our_pid = std::process::id() as i32;
    let our_comm = proc_comm(our_pid);
    let busy = || {
      self
        .entries()
        .into_iter()
        .any(|(pid, _)| pid != our_pid && instance_live(pid, &our_comm))
    };
    let start = Instant::now();
    loop {
      if !busy() {
        return Ok(());
      }
      if start.elapsed() >= timeout {
        bail!(
          "Another instance is running on {} (timeout after {}ms)",
          self.dir.path_dir_work().display(),
          timeout.as_millis()
        );
      }
      std::thread::sleep(Duration::from_millis(100));
    }
  }

  /// [`Registry::wait_idle`] bounded by `FIM_INSTANCE_TIMEOUT` (seconds,
  /// default 60, `0` = fail immediately). Shared by the sandbox launch
  /// and the builder's merged view — both mount an overlay whose upper
  /// directory must not be modified out-of-band by a concurrent process.
  /// An unset, undecodable, or non-numeric value falls back to the default.
  pub fn wait_idle_env(&self) -> Result<()> {
    let timeout = Env::get_opt("FIM_INSTANCE_TIMEOUT")
      .ok()
      .flatten()
      .and_then(|s| s.parse().ok())
      .unwrap_or(60);
    self.wait_idle(Duration::from_secs(timeout))
  }

  /// Remove every stale entry (dead pid or foreign comm); our own pid and
  /// live entries are skipped. Best-effort per entry: an unremovable
  /// leftover (foreign-owned, non-empty) is logged with its owner uid and
  /// never blocks the launch — [`Registry::wait_idle`] already ignores
  /// non-live entries, so leaving it behind is safe.
  pub fn sweep(&self) {
    let our_pid = std::process::id() as i32;
    let our_comm = proc_comm(our_pid);
    for (pid, path) in self.entries() {
      if pid == our_pid || instance_live(pid, &our_comm) {
        continue;
      }
      if let Err(e) = Fs::remove_directories(&path) {
        log::warn!("Could not sweep stale work dir '{}': {e:#}", path.display());
      }
    }
  }
}

impl Drop for Registration {
  /// Remove the whole `work/<pid>` subtree — registry entry and kernel
  /// workdir together. Failure is logged, not fatal: a guest process may
  /// still pin the overlay mount for a moment (the janitor retries), and
  /// a crash skips this entirely (the next launch's sweep converges).
  fn drop(&mut self) {
    if let Err(e) = Fs::remove_directories(&self.path) {
      log::warn!("Could not remove work dir '{}': {e:#}", self.path.display());
    }
  }
}

/// A running instance: its pid and `FIM_DIR_INSTANCE`.
#[derive(Clone, Debug)]
pub struct Instance {
  pub pid: i32,
  pub path: PathBuf,
}

impl Instance {
  /// All live instances of this image (across data dirs), sorted by pid.
  pub fn list(path_dir_instances: &Path) -> Vec<Instance> {
    let our_pid = std::process::id() as i32;
    let mut instances: Vec<Instance> = std::fs::read_dir(path_dir_instances)
      .into_iter()
      .flatten()
      .flatten()
      .filter_map(|e| {
        let pid = e.file_name().to_string_lossy().parse::<i32>().ok()?;
        (pid > 0 && pid != our_pid && Host::path_dir_proc(pid).exists()).then(|| Instance { pid, path: e.path() })
      })
      .collect();
    instances.sort_by_key(|i| i.pid);
    instances
  }

  /// The instance bound to this data dir, if any. [`Instance::list`] is
  /// per-binary — it lists every live instance of this image across all data
  /// dirs — so an instance belongs to *this* data dir iff its pid also appears
  /// in the work registry; the busy-check guarantees at most one such live
  /// instance per data dir.
  pub fn current(dir: &Dir) -> Option<Instance> {
    Instance::list(&dir.path_dir_instances())
      .into_iter()
      .find(|i| dir.path_dir_work_of(i.pid).exists())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::internal::env::Env;
  use nix::sys::signal::{kill, Signal};
  use nix::unistd::Pid as NixPid;
  use std::os::unix::fs::PermissionsExt;
  use std::path::Path;
  use std::process::{Child, Command};

  // A real data-dir tree for one test: a Dir whose FIM_DIR_DATA override
  // points into the OS temp dir, removed on drop.
  struct Tree {
    root: PathBuf,
    dir: Dir,
  }

  impl Tree {
    fn new(tag: &str) -> Tree {
      let root = std::env::temp_dir().join(format!("fim-registry-{tag}-{}", std::process::id()));
      std::fs::create_dir_all(&root).unwrap();
      let dir = Dir::from_parts(Path::new("/apps/tool.flatimage"), Some(root.clone())).unwrap();
      Tree { root, dir }
    }

    fn registry(&self) -> Registry<'_> {
      Registry::new(&self.dir)
    }

    // A registry entry for an arbitrary pid, as a crashed instance
    // would leave it: the pid dir with the kernel's mode-0 `work`
    // subdir inside.
    fn plant_entry(&self, pid: i32) -> PathBuf {
      let path = self.dir.path_dir_work_of(pid);
      let inner = path.join("work");
      std::fs::create_dir_all(&inner).unwrap();
      std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o000)).unwrap();
      path
    }
  }

  impl Drop for Tree {
    fn drop(&mut self) {
      let _ = Fs::remove_directories(&self.root);
    }
  }

  // A real reaped child: its pid is dead by the time the test uses it.
  fn dead_pid() -> i32 {
    let mut child = Command::new("sleep").arg("0").spawn().unwrap();
    let pid = child.id() as i32;
    child.wait().unwrap();
    pid
  }

  // A live process whose comm differs from ours (`sleep`).
  fn spawn_foreign_comm() -> Child {
    Command::new("sleep").arg("30").spawn().unwrap()
  }

  // A live process whose /proc/<pid>/comm equals ours: a symlink to the
  // sleep binary named after our own comm, executed through the link.
  fn spawn_same_comm(tree: &Tree) -> Child {
    let comm = proc_comm(std::process::id() as i32);
    let sleep = Env::search_path("sleep").unwrap();
    let link = tree.root.join(&comm);
    std::os::unix::fs::symlink(&sleep, &link).unwrap();
    Command::new(&link).arg("30").spawn().unwrap()
  }

  fn kill_and_reap(mut child: Child) {
    let _ = kill(NixPid::from_raw(child.id() as i32), Signal::SIGKILL);
    let _ = child.wait();
  }

  #[test]
  fn register_creates_the_pid_entry_and_drop_removes_it() {
    let tree = Tree::new("register");
    let registration = tree.registry().register().unwrap();
    let path = tree.dir.path_dir_work_of(std::process::id() as i32);
    assert!(path.is_dir());
    // The kernel plants a mode-0 `work` dir inside during the run;
    // drop must remove the entry regardless.
    let inner = path.join("work");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o000)).unwrap();
    drop(registration);
    assert!(!path.exists());
  }

  #[test]
  fn wait_idle_ignores_our_own_stale_and_foreign_comm_entries() {
    let tree = Tree::new("idle");
    let registry = tree.registry();
    let _registration = registry.register().unwrap();
    tree.plant_entry(dead_pid());
    let foreign = spawn_foreign_comm();
    tree.plant_entry(foreign.id() as i32);
    let result = registry.wait_idle(Duration::from_millis(100));
    kill_and_reap(foreign);
    result.unwrap();
  }

  #[test]
  fn wait_idle_times_out_against_a_live_same_comm_instance() {
    let tree = Tree::new("busy");
    let registry = tree.registry();
    let twin = spawn_same_comm(&tree);
    tree.plant_entry(twin.id() as i32);
    let result = registry.wait_idle(Duration::from_millis(300));
    kill_and_reap(twin);
    let err = result.unwrap_err();
    assert!(err.to_string().contains("Another instance is running"), "unexpected error: {err:#}");
  }

  #[test]
  fn sweep_removes_stale_entries_and_keeps_our_own_and_live_ones() {
    let tree = Tree::new("sweep");
    let registry = tree.registry();
    let _registration = registry.register().unwrap();
    let stale = tree.plant_entry(dead_pid());
    let twin = spawn_same_comm(&tree);
    let live = tree.plant_entry(twin.id() as i32);
    registry.sweep();
    kill_and_reap(twin);
    assert!(!stale.exists());
    assert!(live.exists());
    assert!(tree.dir.path_dir_work_of(std::process::id() as i32).exists());
  }
}
