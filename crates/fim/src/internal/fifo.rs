//! Named-pipe plumbing for the portal IPC's framed handshakes.

use crate::internal::ffi::Cstr;
use anyhow::{ensure, Context, Result};
use std::ffi::CStr;
use std::path::Path;
use std::time::Duration;

const SECONDS_TIMEOUT: u64 = 5;

/// FIFO creation and framed access over a path.
pub struct Fifo;

impl Fifo {
  /// Create a fresh FIFO at `path` (creating parent dirs, replacing any existing).
  pub fn create(path: &Path) -> Result<()> {
    crate::internal::fs::Fs::create_parent(path)?;
    if path.exists() {
      std::fs::remove_file(path).with_context(|| format!("remove stale fifo '{}'", path.display()))?;
    }
    let mode = nix::sys::stat::Mode::from_bits_truncate(0o666);
    nix::unistd::mkfifo(path, mode).map_err(|e| anyhow::anyhow!("mkfifo '{}': {e}", path.display()))
  }

  /// Async-signal-safe FIFO open with timeout semantics — callable between
  /// `fork` and `execve` (only open/fcntl/nanosleep; no allocation, no locks).
  /// The open is `O_NONBLOCK` (cleared afterwards unless requested), so
  /// `O_RDONLY` succeeds immediately even with no writer, while `O_WRONLY`
  /// retries `ENXIO` every 10ms until a reader connects or `timeout_ms` lapses.
  /// Returns the fd, or -1 on timeout/error (errno left for the caller).
  pub fn open_raw(path: &CStr, oflag: i32, timeout_ms: u32) -> i32 {
    let mut waited_ms: u32 = 0;
    loop {
      let fd = unsafe { libc::open(path.as_ptr(), oflag | libc::O_NONBLOCK) };
      if fd >= 0 {
        if oflag & libc::O_NONBLOCK == 0 {
          let flags = unsafe { libc::fcntl(fd, libc::F_GETFL, 0) };
          if flags >= 0 {
            unsafe { libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK) };
          }
        }
        return fd;
      }
      let errno = unsafe { *libc::__errno_location() };
      if errno == libc::ENXIO && oflag & libc::O_WRONLY != 0 && waited_ms < timeout_ms {
        let ts = libc::timespec {
          tv_sec: 0,
          tv_nsec: 10_000_000,
        };
        unsafe { libc::nanosleep(&ts, std::ptr::null_mut()) };
        waited_ms += 10;
        continue;
      }
      return -1;
    }
  }

  /// Open `path` with `oflag`, honouring a timeout for FIFOs (retries `ENXIO`
  /// on `O_WRONLY` until a reader connects); a regular file opens normally,
  /// without timeout semantics. Returns a raw fd the caller must close.
  pub fn open_timed(path: &Path, timeout: Duration, oflag: i32) -> Result<i32> {
    let c = Cstr::path(path)?;
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    ensure!(unsafe { libc::stat(c.as_ptr(), &mut st) } == 0, "stat '{}'", path.display());

    if st.st_mode & libc::S_IFMT != libc::S_IFIFO {
      let fd = unsafe { libc::open(c.as_ptr(), oflag) };
      ensure!(fd >= 0, "open '{}': {}", path.display(), std::io::Error::last_os_error());
      return Ok(fd);
    }

    let fd = Fifo::open_raw(&c, oflag, timeout.as_millis().min(u128::from(u32::MAX)) as u32);
    ensure!(fd >= 0, "open fifo '{}': {}", path.display(), std::io::Error::last_os_error());
    Ok(fd)
  }

  /// Open `path` for reading and read a single `i32` (pid / exit code FIFOs).
  pub fn read_i32(path: &Path) -> Result<i32> {
    let fd = Fifo::open_timed(path, Duration::from_secs(SECONDS_TIMEOUT), libc::O_RDONLY)?;
    let mut value: i32 = 0;
    let ok = poll_ready(fd, libc::POLLIN, (SECONDS_TIMEOUT * 1000) as i32);
    let n = if ok {
      unsafe { libc::read(fd, &mut value as *mut i32 as *mut libc::c_void, 4) }
    } else {
      -1
    };
    unsafe { libc::close(fd) };
    ensure!(n == 4, "short read on '{}'", path.display());
    Ok(value)
  }

  /// Open `path` for writing and write a single `i32`.
  pub fn write_i32(path: &Path, value: i32) -> Result<()> {
    let fd = Fifo::open_timed(path, Duration::from_secs(SECONDS_TIMEOUT), libc::O_WRONLY)?;
    let ok = poll_ready(fd, libc::POLLOUT, (SECONDS_TIMEOUT * 1000) as i32);
    let n = if ok {
      unsafe { libc::write(fd, &value as *const i32 as *const libc::c_void, 4) }
    } else {
      -1
    };
    unsafe { libc::close(fd) };
    ensure!(n == 4, "short write on '{}'", path.display());
    Ok(())
  }

  /// Open `path` for writing and write `data`; returns bytes written.
  pub fn write_bytes(path: &Path, data: &[u8]) -> Result<usize> {
    let fd = Fifo::open_timed(path, Duration::from_secs(SECONDS_TIMEOUT), libc::O_WRONLY)?;
    let ok = poll_ready(fd, libc::POLLOUT, (SECONDS_TIMEOUT * 1000) as i32);
    let n = if ok {
      unsafe { libc::write(fd, data.as_ptr() as *const libc::c_void, data.len()) }
    } else {
      -1
    };
    unsafe { libc::close(fd) };
    ensure!(n as usize == data.len(), "short write on '{}'", path.display());
    Ok(n as usize)
  }
}

/// Poll `fd` for `events`, true when ready within `ms`. Shared with the
/// stream pumps in [`pump`](crate::internal::pump).
pub(in crate::internal) fn poll_ready(fd: i32, events: i16, ms: i32) -> bool {
  let mut pfd = libc::pollfd { fd, events, revents: 0 };
  unsafe { libc::poll(&mut pfd, 1, ms) > 0 }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::internal::ffi::Cstr;
  use std::ffi::CString;
  use std::io::Read;

  struct TestFifo(std::path::PathBuf);

  impl TestFifo {
    fn new(name: &str) -> TestFifo {
      let path = std::env::temp_dir().join(format!("fim-fifo-test-{}-{name}.fifo", std::process::id()));
      Fifo::create(&path).unwrap();
      TestFifo(path)
    }

    fn c(&self) -> CString {
      Cstr::path(&self.0).unwrap()
    }
  }

  impl Drop for TestFifo {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }

  #[test]
  fn open_raw_read_end_opens_instantly_without_a_writer() {
    let fifo = TestFifo::new("rd");
    let fd = Fifo::open_raw(&fifo.c(), libc::O_RDONLY, 100);
    assert!(fd >= 0);
    unsafe { libc::close(fd) };
  }

  #[test]
  fn open_raw_write_end_times_out_without_a_reader() {
    let fifo = TestFifo::new("wr-timeout");
    let fd = Fifo::open_raw(&fifo.c(), libc::O_WRONLY, 30);
    assert_eq!(fd, -1);
  }

  #[test]
  fn open_raw_write_end_connects_once_a_reader_appears() {
    let fifo = TestFifo::new("wr-late-reader");
    let path = fifo.0.clone();
    let reader = std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(50));
      let mut buf = String::new();
      let _ = std::fs::File::open(&path).and_then(|mut f| f.read_to_string(&mut buf));
      buf
    });
    let fd = Fifo::open_raw(&fifo.c(), libc::O_WRONLY, 5_000);
    assert!(fd >= 0);
    unsafe {
      libc::write(fd, b"x".as_ptr() as *const libc::c_void, 1);
      libc::close(fd);
    }
    assert_eq!(reader.join().unwrap(), "x");
  }

  #[test]
  fn write_i32_and_read_i32_round_trip_over_a_fifo() {
    let fifo = TestFifo::new("i32-roundtrip");
    let path = fifo.0.clone();
    let writer = std::thread::spawn(move || Fifo::write_i32(&path, 4242));
    assert_eq!(Fifo::read_i32(&fifo.0).unwrap(), 4242);
    writer.join().unwrap().unwrap();
  }

  #[test]
  fn read_i32_reports_a_short_read_when_the_writer_sends_nothing() {
    let fifo = TestFifo::new("i32-short");
    let path = fifo.0.clone();
    // The writer connects and closes without writing: the reader's poll
    // wakes on hangup, reads EOF, and must report the short read.
    let writer = std::thread::spawn(move || {
      let fd = Fifo::open_timed(&path, Duration::from_secs(5), libc::O_WRONLY).unwrap();
      unsafe { libc::close(fd) };
    });
    let err = Fifo::read_i32(&fifo.0).unwrap_err();
    assert_eq!(err.to_string(), format!("short read on '{}'", fifo.0.display()));
    writer.join().unwrap();
  }
}
