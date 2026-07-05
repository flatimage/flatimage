//! Portal dispatcher (in-container side): runs one command in the host's
//! namespace as if it were local — stdio, signals, and exit code cross the
//! PID-namespace boundary over FIFOs. The [`Dispatcher`] payload reaches
//! `fim_portal` through `FIM_DISPATCHER_CFG` (JSON).

use crate::config::CommandFifos;
use crate::internal::ffi::Cstr;
use crate::internal::fifo::Fifo;
use crate::internal::payload::Payload;
use crate::internal::pump::Pump;
use crate::portal::message::Message;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dispatcher {
  pub path_dir_fifo: PathBuf,
  pub path_fifo_daemon: PathBuf,
  pub path_file_log: PathBuf,
}

impl Payload for Dispatcher {}

impl Dispatcher {
  /// Run one command through the portal and return the grandchild's exit
  /// code.
  pub fn dispatch(&self, args: &[String]) -> Result<i32> {
    SignalBridge::install();
    let request = Request::new(&self.path_dir_fifo, args)?;
    request.send(&self.path_fifo_daemon)?;
    request.wait()
  }
}

/// One in-container command request: the message carrying the command, the
/// environment snapshot, and the per-command FIFO septet.
struct Request {
  message: Message,
}

impl Request {
  /// Prepare one request, creating its FIFOs on disk.
  fn new(path_dir_fifo: &Path, args: &[String]) -> Result<Request> {
    let environment: Vec<String> = std::env::vars().map(|(k, v)| format!("{k}={v}")).collect();
    let fifos = CommandFifos::new(path_dir_fifo, std::process::id() as i32);
    let message = Message::new(args.to_vec(), fifos, environment);
    for fifo in [
      &message.fifos.stdin,
      &message.fifos.stdout,
      &message.fifos.stderr,
      &message.fifos.exit,
      &message.fifos.pid,
      &message.fifos.heartbeat,
      &message.fifos.signal,
    ] {
      Fifo::create(fifo)?;
    }
    Ok(Request { message })
  }

  /// Serialize the message into the daemon's listen FIFO.
  fn send(&self, path_fifo_daemon: &Path) -> Result<()> {
    let serialized = self.message.to_json()?;
    log::debug!("Sending message through pipe: {}", path_fifo_daemon.display());
    log::debug!("{serialized}");
    Fifo::write_bytes(path_fifo_daemon, serialized.as_bytes())?;
    Ok(())
  }

  /// Wait out the grandchild, mirroring its stdio, and return its exit
  /// code.
  fn wait(&self) -> Result<i32> {
    // Grandchild PID, for logging only — it lives in the host PID
    // namespace, so it cannot be used for kill() from here.
    let pid_child = Fifo::read_i32(&self.message.fifos.pid)?;
    ensure!(pid_child >= 0, "Could not start PID, program not found?");
    log::debug!("Child pid: {pid_child}");

    let bridge = SignalBridge::connect(&self.message.fifos.signal);
    let sentinel = Sentinel::spawn(&self.message.fifos.heartbeat)?;
    self.mirror_stdio(&sentinel);
    drop(bridge);
    Fifo::read_i32(&self.message.fifos.exit)
  }

  /// Redirect the grandchild's stdio while the sentinel is alive. The reaper
  /// runs concurrently: without it the sentinel becomes a zombie after exit,
  /// and kill(zombie, 0) still returns 0 — the redirect loops would think it
  /// is alive and never stop. Reaping removes it from the process table so
  /// kill() returns -1 and the pumps exit.
  fn mirror_stdio(&self, sentinel: &Sentinel) {
    let pid = sentinel.pid();
    let (stdin, stdout, stderr) =
      (self.message.fifos.stdin.clone(), self.message.fifos.stdout.clone(), self.message.fifos.stderr.clone());
    let reaper = std::thread::spawn(move || {
      let _ = nix::sys::wait::waitpid(nix::unistd::Pid::from_raw(pid), None);
    });
    let t_stdin = std::thread::spawn(move || {
      let _ = Pump::new(pid).fd_to_file(0, &stdin);
    });
    let t_stdout = std::thread::spawn(move || {
      let _ = Pump::new(pid).file_to_fd(&stdout, 1);
    });
    let t_stderr = std::thread::spawn(move || {
      let _ = Pump::new(pid).file_to_fd(&stderr, 2);
    });
    log::debug!("Connected to stdin/stdout/stderr fifos");
    let _ = reaper.join();
    let _ = t_stdin.join();
    let _ = t_stdout.join();
    let _ = t_stderr.join();
  }
}

/// The grandchild's liveness proxy: a fork in our PID namespace that blocks
/// reading the heartbeat FIFO and exits on EOF (writer closed = grandchild
/// exited), so it is alive exactly while the grandchild is alive and
/// kill(sentinel, 0) works from the redirect threads.
struct Sentinel {
  pid: i32,
}

impl Sentinel {
  fn spawn(path_heartbeat: &Path) -> Result<Sentinel> {
    let heartbeat = Cstr::path(path_heartbeat)?;
    // SAFETY: the child branch only reads the FIFO to EOF, then _exit.
    let pid = match unsafe { nix::unistd::fork() } {
      Ok(nix::unistd::ForkResult::Child) => {
        let fd = unsafe { libc::open(heartbeat.as_ptr(), libc::O_RDONLY) };
        if fd < 0 {
          unsafe { libc::_exit(1) };
        }
        let mut buf = [0u8; 64];
        while unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, 64) } > 0 {}
        unsafe {
          libc::close(fd);
          libc::_exit(0);
        }
      }
      Ok(nix::unistd::ForkResult::Parent { child }) => child.as_raw(),
      Err(e) => anyhow::bail!("Could not fork sentinel: {e}"),
    };
    log::debug!("Sentinel pid: {pid}");
    Ok(Sentinel { pid })
  }

  fn pid(&self) -> i32 {
    self.pid
  }
}

// Signal FIFO fd for forwarding signals to the grandchild across PID
// namespaces: the handler writes the signal number here, and the host-side
// child reads it and calls kill(grandchild_pid, sig) in its own namespace.
static G_SIGNAL_FD: AtomicI32 = AtomicI32::new(-1);

extern "C" fn signal_handler(sig: i32) {
  let fd = G_SIGNAL_FD.load(Ordering::SeqCst);
  if fd >= 0 {
    unsafe { libc::write(fd, &sig as *const i32 as *const libc::c_void, 4) };
  }
}

/// RAII owner of the signal-forwarding fd behind [`G_SIGNAL_FD`]: while
/// connected, the installed handlers write received signal numbers into the
/// signal FIFO; on drop forwarding disconnects and the fd closes.
struct SignalBridge {
  fd: i32,
}

impl SignalBridge {
  /// Route the forwardable signals to [`signal_handler`].
  fn install() {
    for sig in [
      libc::SIGABRT,
      libc::SIGTERM,
      libc::SIGINT,
      libc::SIGCONT,
      libc::SIGHUP,
      libc::SIGIO,
      libc::SIGPIPE,
      libc::SIGQUIT,
      libc::SIGURG,
      libc::SIGUSR1,
      libc::SIGUSR2,
      libc::SIGVTALRM,
    ] {
      unsafe { libc::signal(sig, signal_handler as extern "C" fn(i32) as libc::sighandler_t) };
    }
  }

  /// Open the signal FIFO's writer end and point the handler at it. The
  /// host child's signal reader may not have opened yet (a raw O_WRONLY
  /// open gets ENXIO and silently disables forwarding), so retry with the
  /// shared FIFO timeout; forwarding stays best-effort on failure (fd -1).
  fn connect(path_signal: &Path) -> SignalBridge {
    let fd = Fifo::open_timed(path_signal, Duration::from_secs(5), libc::O_WRONLY | libc::O_NONBLOCK).unwrap_or(-1);
    G_SIGNAL_FD.store(fd, Ordering::SeqCst);
    SignalBridge { fd }
  }
}

impl Drop for SignalBridge {
  fn drop(&mut self) {
    G_SIGNAL_FD.store(-1, Ordering::SeqCst);
    if self.fd >= 0 {
      unsafe { libc::close(self.fd) };
    }
  }
}
