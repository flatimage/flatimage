//! The portal daemon's listen-and-fork loop: read serialized requests from
//! the listen FIFO, fork a [`Runner`](super::child::Runner) per request, and
//! shut down when the parent heartbeat stops or SIGTERM arrives.

use crate::config::logs;
use crate::internal::ffi::Cstr;
use crate::internal::fifo::Fifo;
use crate::internal::log::Log;
use crate::internal::payload::Payload;
use crate::portal::daemon::Daemon;
use crate::portal::{child, message::Message};
use anyhow::{ensure, Context, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static CONTINUE: AtomicBool = AtomicBool::new(true);

extern "C" fn stop(_sig: i32) {
  CONTINUE.store(false, Ordering::SeqCst);
}

/// One daemon endpoint's request loop.
pub struct Listener {
  daemon: Daemon,
  logs: logs::Daemon,
}

impl Listener {
  /// Build the listener from the daemon's environment payloads
  /// (`FIM_DAEMON_CFG`, `FIM_DAEMON_LOG`).
  pub fn from_env() -> Result<Listener> {
    log::debug!("Started host daemon");
    let daemon = Daemon::from_json(&std::env::var("FIM_DAEMON_CFG").context("FIM_DAEMON_CFG")?)?;
    let logs = logs::Daemon::from_json(&std::env::var("FIM_DAEMON_LOG").context("FIM_DAEMON_LOG")?)?;
    let _ = Log::set_sink_file(&logs.path_file_parent());
    log::debug!("Initialized portal daemon in {} mode", daemon.mode);
    Ok(Listener { daemon, logs })
  }

  /// Listen for requests until the parent heartbeat stops or SIGTERM
  /// arrives, forking a runner per request.
  pub fn listen(&self) -> Result<()> {
    // SAFETY: trivial async-signal-safe handlers. SIGPIPE is ignored so
    // a request whose FIFOs vanish cannot kill the daemon.
    unsafe {
      libc::signal(libc::SIGTERM, stop as extern "C" fn(i32) as libc::sighandler_t);
      libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }

    Fifo::create(&self.daemon.path_fifo_listen)?;
    let listen = Cstr::path(&self.daemon.path_fifo_listen)?;
    let fd_fifo = unsafe { libc::open(listen.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
    ensure!(fd_fifo >= 0, "open listen fifo: {}", std::io::Error::last_os_error());
    log::debug!("Listening fifo {}", self.daemon.path_fifo_listen.display());
    // A held write end keeps the FIFO open across requests; without
    // one, an idle read returns EOF and would end the loop.
    let fd_dummy = unsafe { libc::open(listen.as_ptr(), libc::O_WRONLY) };
    ensure!(fd_dummy >= 0, "open dummy writer: {}", std::io::Error::last_os_error());

    self.monitor_parent_heartbeat();

    // Request loop: n == 0 is EOF, n < 0 is an error (retry on EAGAIN since
    // the fd is non-blocking), n > 0 is a serialized message to parse.
    let mut buffer = [0u8; 16384];
    while CONTINUE.load(Ordering::SeqCst) {
      let n = unsafe { libc::read(fd_fifo, buffer.as_mut_ptr() as *mut libc::c_void, buffer.len()) };
      if n == 0 {
        break;
      }
      if n < 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::EAGAIN) {
          std::thread::sleep(Duration::from_millis(100));
          continue;
        }
        break;
      }
      let msg = String::from_utf8_lossy(&buffer[..n as usize]).into_owned();
      log::debug!("Recovered message: {msg}");
      let message = match Message::from_json(&msg) {
        Ok(m) => m,
        Err(e) => {
          log::error!("Could not parse message: {e}");
          continue;
        }
      };
      // SAFETY: fork; the child branch only runs the runner then _exit.
      match unsafe { nix::unistd::fork() } {
        Ok(nix::unistd::ForkResult::Child) => {
          let _ = child::Runner::new(&message).run_logged(&self.logs);
          unsafe { libc::_exit(0) };
        }
        Ok(_) => {}
        Err(e) => log::error!("Could not fork child: {e}"),
      }
    }

    log::debug!("Portal daemon shutdown, CONTINUE={}", CONTINUE.load(Ordering::SeqCst));

    unsafe {
      libc::close(fd_dummy);
      libc::close(fd_fifo);
    }
    Ok(())
  }

  /// Parent-liveness monitor: the parent writes a heartbeat byte every
  /// 100ms; if no data arrives within 500ms the parent is dead or hung, so
  /// SIGTERM ourselves to unwind the main loop.
  fn monitor_parent_heartbeat(&self) {
    let heartbeat = self.daemon.path_fifo_heartbeat.clone();
    let self_pid = std::process::id() as i32;
    std::thread::spawn(move || {
      let fd = match Cstr::path(&heartbeat) {
        Ok(c) => unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) },
        Err(_) => -1,
      };
      if fd < 0 {
        unsafe { libc::kill(self_pid, libc::SIGTERM) };
        return;
      }
      let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
      };
      loop {
        // ret == 0: 500ms with no heartbeat — parent dead or hung.
        let ret = unsafe { libc::poll(&mut pfd, 1, 500) };
        if ret <= 0 {
          break;
        }
        // Drain the heartbeat byte(s); <= 0 is EOF — parent closed its end.
        let mut buf = [0u8; 64];
        if unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, 64) } <= 0 {
          break;
        }
      }
      unsafe {
        libc::close(fd);
        libc::kill(self_pid, libc::SIGTERM);
      }
    });
  }
}
