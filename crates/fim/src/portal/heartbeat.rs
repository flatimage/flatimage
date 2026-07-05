//! Heartbeat writer: one byte every 100ms into a FIFO until dropped. The
//! reading side treats a missing tick (the daemon's 500ms poll timeout) or
//! EOF (the dispatcher's sentinel) as "the writer is gone".

use crate::internal::ffi::Cstr;
use crate::internal::fifo::Fifo;
use anyhow::{ensure, Result};
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// RAII heartbeat: holds the tick thread (and, for [`Heartbeat::start`], the
/// write end of the FIFO). On drop the thread stops and the fd closes — the
/// reader detects the missing heartbeat / EOF and shuts down.
pub struct Heartbeat {
  stop: Arc<AtomicBool>,
  handle: Option<JoinHandle<()>>,
  _fd: Option<OwnedFd>,
}

impl Heartbeat {
  /// Start ticking into a freshly created FIFO. The open is
  /// `O_RDWR|O_NONBLOCK` so it never blocks and writes never fail for
  /// "no reader" — ticks are dropped until a reader appears.
  pub fn start(path_fifo: &Path) -> Result<Heartbeat> {
    Fifo::create(path_fifo)?;
    let c = Cstr::path(path_fifo)?;
    let raw = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_NONBLOCK) };
    ensure!(raw >= 0, "open heartbeat fifo '{}': {}", path_fifo.display(), std::io::Error::last_os_error());
    // SAFETY: raw is a freshly-opened fd we now own.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };

    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let handle = std::thread::spawn(move || {
      while !stop_thread.load(Ordering::Relaxed) {
        let byte = [1u8];
        // Best-effort: a missing reader on a nonblocking FIFO just drops the tick.
        unsafe { libc::write(raw, byte.as_ptr() as *const libc::c_void, 1) };
        std::thread::sleep(Duration::from_millis(100));
      }
    });

    Ok(Heartbeat {
      stop,
      handle: Some(handle),
      _fd: Some(fd),
    })
  }

  /// Start ticking into an existing FIFO. The tick thread does a blocking
  /// `O_WRONLY` open, so beats begin only once a reader connects; the
  /// constructor itself never blocks or fails.
  pub fn start_blocking(path_fifo: &Path) -> Heartbeat {
    let path = path_fifo.to_path_buf();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let handle = std::thread::spawn(move || {
      let Ok(c) = Cstr::path(&path) else { return };
      let fd = unsafe { libc::open(c.as_ptr(), libc::O_WRONLY) };
      if fd < 0 {
        return;
      }
      while !stop_thread.load(Ordering::Relaxed) {
        let beat = [0u8; 1];
        unsafe { libc::write(fd, beat.as_ptr() as *const libc::c_void, 1) };
        std::thread::sleep(Duration::from_millis(100));
      }
      unsafe { libc::close(fd) };
    });
    Heartbeat {
      stop,
      handle: Some(handle),
      _fd: None,
    }
  }
}

impl Drop for Heartbeat {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
    if let Some(handle) = self.handle.take() {
      let _ = handle.join();
    }
  }
}
