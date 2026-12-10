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
