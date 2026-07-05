//! Parent-PID watchdog. Detaches, waits on the parent; if the parent vanishes
//! abnormally (no SIGTERM telling us it shut down normally), unmounts the
//! given paths as a fallback. On BOTH paths it then removes the instance's
//! work directory with a bounded backoff — the parent's own removal attempt
//! can lose the race against guest processes that still pin the sandbox's
//! mount namespace (and with it the overlay's grip on the workdir).
//! Args: `<parent_pid> <log> <path_dir_work> [mountpoints...]`.

use fim::filesystems::mount::Mountpoint;
use fim::internal::fs::Fs;
use fim::internal::log::Log;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

// Set by SIGTERM: the parent shut down normally, so skip the fallback unmount.
static PARENT_OK: AtomicBool = AtomicBool::new(false);

extern "C" fn on_term(_sig: i32) {
  PARENT_OK.store(true, Ordering::SeqCst);
}

// Backoff between removal attempts: the workdir stays pinned while any guest
// process keeps the sandbox's mount namespace alive; each pause gives the
// heartbeat-driven daemon shutdown time to finish. Bounded: a foreign-owned
// non-empty leftover never becomes removable, and the next launch's sweep is
// the final backstop.
const BACKOFF: [Duration; 6] = [
  Duration::from_millis(100),
  Duration::from_millis(250),
  Duration::from_millis(500),
  Duration::from_secs(1),
  Duration::from_secs(2),
  Duration::from_secs(4),
];

fn main() {
  Log::init();
  let args: Vec<String> = std::env::args().collect();
  if args.len() < 4 {
    eprintln!("Incorrect usage: fim_janitor <parent_pid> <log_path> <path_dir_work> [mountpoints...]");
    log::error!("Failure to start janitor");
    std::process::exit(1);
  }
  let parent_pid: i32 = match args[1].parse() {
    Ok(p) => p,
    Err(_) => {
      log::error!("Failure to start janitor");
      std::process::exit(1);
    }
  };

  // SAFETY: installing a trivial async-signal-safe handler. SIGPIPE is
  // ignored so cleanup can proceed after the parent dies and the pipe
  // readers close. setsid() detaches into a new session so the janitor
  // outlives the parent's process group.
  let session_id = unsafe {
    libc::signal(libc::SIGTERM, on_term as extern "C" fn(i32) as libc::sighandler_t);
    libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    libc::setsid()
  };

  // Log straight to a file: the pipe back to the parent may already be gone.
  let _ = Log::set_sink_file(Path::new(&args[2]));
  log::info!("Session id is '{session_id}'");

  // Wait until the parent shuts us down or dies.
  while !PARENT_OK.load(Ordering::SeqCst) && unsafe { libc::kill(parent_pid, 0) } == 0 {
    std::thread::sleep(Duration::from_millis(100));
  }

  if PARENT_OK.load(Ordering::SeqCst) {
    log::info!("Parent process with pid '{parent_pid}' finished");
  } else {
    log::error!("Parent process with pid '{parent_pid}' failed to send skip signal");
    // Parent vanished — unmount the fallback paths; unmounting a
    // non-mountpoint fails harmlessly and is only logged.
    for path in &args[4..] {
      log::info!("Un-mount '{path}'");
      if let Err(e) = Mountpoint::new(Path::new(path)).unmount() {
        log::error!("Could not un-mount '{path}': {e:#}");
      }
    }
  }

  remove_workdir(Path::new(&args[3]));
}

/// Remove the work directory, retrying on the `BACKOFF` schedule and
/// stopping at the first success. Success includes the already-gone case,
/// so racing the parent's own removal is harmless.
fn remove_workdir(path_dir_work: &Path) {
  let mut result = Fs::remove_directories(path_dir_work);
  for pause in BACKOFF {
    if result.is_ok() {
      break;
    }
    std::thread::sleep(pause);
    result = Fs::remove_directories(path_dir_work);
  }
  match result {
    Ok(()) => log::info!("Removed work dir '{}'", path_dir_work.display()),
    Err(e) => log::error!("Could not remove work dir '{}': {e:#}", path_dir_work.display()),
  }
}

#[cfg(test)]
mod tests {
  use std::os::unix::fs::PermissionsExt;
  use std::path::PathBuf;
  use std::process::{Child, Command, Stdio};
  use std::time::Duration;

  // A real on-disk tree for one test, removed on drop.
  struct Tree {
    root: PathBuf,
  }

  impl Tree {
    fn new(tag: &str) -> Tree {
      let root = std::env::temp_dir().join(format!("fim-janitor-{tag}-{}", std::process::id()));
      std::fs::create_dir_all(&root).unwrap();
      Tree { root }
    }

    // The work directory as a run leaves it: the pid dir with the
    // kernel's mode-0 `work` subdir inside.
    fn workdir(&self) -> PathBuf {
      let work = self.root.join("work-pid");
      let inner = work.join("work");
      std::fs::create_dir_all(&inner).unwrap();
      std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o000)).unwrap();
      work
    }
  }

  impl Drop for Tree {
    fn drop(&mut self) {
      let _ = fim::internal::fs::Fs::remove_directories(&self.root);
    }
  }

  fn spawn_janitor(tree: &Tree, parent_pid: u32, workdir: &PathBuf) -> Child {
    Command::new(env!("CARGO_BIN_EXE_fim_janitor"))
      .arg(parent_pid.to_string())
      .arg(tree.root.join("janitor.log"))
      .arg(workdir)
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .unwrap()
  }

  // Abnormal path: the parent dies without SIGTERM (crash, kill); the
  // janitor detects the death and removes the work directory.
  #[test]
  fn removes_the_workdir_after_the_parent_dies() {
    let tree = Tree::new("parent-death");
    let workdir = tree.workdir();
    let mut parent = Command::new("sleep").arg("1").spawn().unwrap();
    let mut janitor = spawn_janitor(&tree, parent.id(), &workdir);
    parent.wait().unwrap();
    let status = janitor.wait().unwrap();
    assert!(status.success());
    assert!(!workdir.exists());
  }

  // Normal path: the launcher SIGTERMs the janitor at shutdown; the
  // removal duty runs on this path too (the launcher's own attempt can
  // lose the pinned-namespace race).
  #[test]
  fn removes_the_workdir_on_normal_shutdown() {
    let tree = Tree::new("sigterm");
    let workdir = tree.workdir();
    let mut parent = Command::new("sleep").arg("30").spawn().unwrap();
    let mut janitor = spawn_janitor(&tree, parent.id(), &workdir);
    // Give the janitor time to install its SIGTERM handler.
    std::thread::sleep(Duration::from_millis(300));
    unsafe { libc::kill(janitor.id() as i32, libc::SIGTERM) };
    let status = janitor.wait().unwrap();
    unsafe { libc::kill(parent.id() as i32, libc::SIGKILL) };
    parent.wait().unwrap();
    assert!(status.success());
    assert!(!workdir.exists());
  }
}
