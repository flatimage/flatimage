//! Stream pumps: mirror bytes between descriptors and files while a watched
//! process is alive, then drain what it left buffered.

use crate::internal::fifo::{poll_ready, Fifo};
use crate::internal::pid::Pid;
use anyhow::Result;
use std::path::Path;
use std::time::Duration;

const SECONDS_TIMEOUT: u64 = 5;
const SIZE_BUFFER: usize = 16384;

// 16-byte aligned read buffer (avoids a SIGILL on some targets with unaligned access).
#[repr(align(16))]
struct AlignedBuf([u8; SIZE_BUFFER]);

/// A stream pump bound to the liveness of one watched process.
pub struct Pump {
  watch_pid: i32,
}

impl Pump {
  pub fn new(watch_pid: i32) -> Pump {
    Pump { watch_pid }
  }

  /// Pump bytes from `fd_src` to `fd_dst` while the watched process is
  /// alive, then drain.
  pub fn fd_to_fd(&self, fd_src: i32, fd_dst: i32) {
    let mut buf = AlignedBuf([0u8; SIZE_BUFFER]);
    while Pid::alive(self.watch_pid) {
      if !poll_ready(fd_src, libc::POLLIN, 100) {
        continue;
      }
      let n = unsafe { libc::read(fd_src, buf.0.as_mut_ptr() as *mut libc::c_void, SIZE_BUFFER) };
      if n == 0 {
        break;
      }
      if n < 0 {
        continue;
      }
      write_all_fd(fd_dst, &buf.0[..n as usize]);
    }
    // The watched process exited — flush whatever it left buffered. Poll with
    // a zero timeout so this never blocks: the FIFO pumps read to EOF, while a
    // source with no writer to close it (the stdin pump reads fd 0, an open
    // terminal) stops the moment nothing more is ready.
    while poll_ready(fd_src, libc::POLLIN, 0) {
      let n = unsafe { libc::read(fd_src, buf.0.as_mut_ptr() as *mut libc::c_void, SIZE_BUFFER) };
      if n <= 0 {
        break;
      }
      write_all_fd(fd_dst, &buf.0[..n as usize]);
    }
  }

  /// Open `path` for reading and pump it to `fd_dst` while the watched
  /// process is alive.
  pub fn file_to_fd(&self, path: &Path, fd_dst: i32) -> Result<()> {
    let fd = Fifo::open_timed(path, Duration::from_secs(SECONDS_TIMEOUT), libc::O_RDONLY)?;
    self.fd_to_fd(fd, fd_dst);
    unsafe { libc::close(fd) };
    Ok(())
  }

  /// Open `path` for writing and pump `fd_src` into it while the watched
  /// process is alive.
  pub fn fd_to_file(&self, fd_src: i32, path: &Path) -> Result<()> {
    let fd = Fifo::open_timed(path, Duration::from_secs(SECONDS_TIMEOUT), libc::O_WRONLY)?;
    self.fd_to_fd(fd_src, fd);
    unsafe { libc::close(fd) };
    Ok(())
  }
}

fn write_all_fd(fd: i32, data: &[u8]) {
  let mut off = 0;
  while off < data.len() {
    let n = unsafe { libc::write(fd, data[off..].as_ptr() as *const libc::c_void, data.len() - off) };
    if n <= 0 {
      break;
    }
    off += n as usize;
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn payload(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
  }

  #[test]
  fn fd_to_fd_pumps_a_multi_buffer_payload_to_eof() {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    // 200000 bytes forces multiple SIZE_BUFFER reads and a blocking writer.
    let data = payload(200_000);
    let (read_end, write_end) = nix::unistd::pipe().unwrap();
    let to_send = data.clone();
    let writer = std::thread::spawn(move || {
      let mut sink = std::fs::File::from(write_end);
      sink.write_all(&to_send).unwrap();
    });
    let dst_path = std::env::temp_dir().join(format!("fim-pump-test-{}-pump-dst", std::process::id()));
    let dst = std::fs::File::create(&dst_path).unwrap();
    Pump::new(std::process::id() as i32).fd_to_fd(read_end.as_raw_fd(), dst.as_raw_fd());
    writer.join().unwrap();
    assert_eq!(std::fs::read(&dst_path).unwrap(), data);
    let _ = std::fs::remove_file(&dst_path);
  }

  #[test]
  fn file_to_fd_drains_a_regular_file_into_the_fd() {
    use std::os::fd::AsRawFd;
    let data = payload(50_000);
    let src_path = std::env::temp_dir().join(format!("fim-pump-test-{}-file-src", std::process::id()));
    std::fs::write(&src_path, &data).unwrap();
    let dst_path = std::env::temp_dir().join(format!("fim-pump-test-{}-file-dst", std::process::id()));
    let dst = std::fs::File::create(&dst_path).unwrap();
    Pump::new(std::process::id() as i32)
      .file_to_fd(&src_path, dst.as_raw_fd())
      .unwrap();
    assert_eq!(std::fs::read(&dst_path).unwrap(), data);
    let _ = std::fs::remove_file(&src_path);
    let _ = std::fs::remove_file(&dst_path);
  }

  #[test]
  fn fd_to_file_writes_the_stream_into_a_regular_file() {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let data = payload(50_000);
    let (read_end, write_end) = nix::unistd::pipe().unwrap();
    let to_send = data.clone();
    let writer = std::thread::spawn(move || {
      let mut sink = std::fs::File::from(write_end);
      sink.write_all(&to_send).unwrap();
    });
    let dst_path = std::env::temp_dir().join(format!("fim-pump-test-{}-stream-dst", std::process::id()));
    std::fs::write(&dst_path, b"").unwrap();
    Pump::new(std::process::id() as i32)
      .fd_to_file(read_end.as_raw_fd(), &dst_path)
      .unwrap();
    writer.join().unwrap();
    assert_eq!(std::fs::read(&dst_path).unwrap(), data);
    let _ = std::fs::remove_file(&dst_path);
  }

  /// After the watched process is gone, draining a source with no writer to
  /// close it (an fd 0 wired to a live terminal) must return, not block.
  #[test]
  fn fd_to_fd_drain_does_not_block_on_an_open_sourceless_fd() {
    use std::os::fd::AsRawFd;
    // Write end kept open: read_end never EOFs, like fd 0 on a live terminal.
    let (read_end, _write_end) = nix::unistd::pipe().unwrap();

    // A dead, reaped pid so Pid::alive() is false: the main loop is skipped
    // and the drain runs immediately. Relies on the pid not being reused
    // within the window, as the production reaped-sentinel does.
    let dead = match unsafe { nix::unistd::fork() }.unwrap() {
      nix::unistd::ForkResult::Child => unsafe { libc::_exit(0) },
      nix::unistd::ForkResult::Parent { child } => child,
    };
    nix::sys::wait::waitpid(dead, None).unwrap();

    let dst_path = std::env::temp_dir().join(format!("fim-pump-test-{}-drain-dst", std::process::id()));
    let dst = std::fs::File::create(&dst_path).unwrap();
    let (read_raw, dst_raw) = (read_end.as_raw_fd(), dst.as_raw_fd());

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
      Pump::new(dead.as_raw()).fd_to_fd(read_raw, dst_raw);
      let _ = tx.send(());
    });
    assert!(
      rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok(),
      "Pump::fd_to_fd blocked draining an open, data-less source"
    );
    let _ = std::fs::remove_file(&dst_path);
  }
}
