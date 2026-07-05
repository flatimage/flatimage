//! Logging backend behind the `log` crate facade, controlled through the
//! [`Log`] type.
//!
//! Call sites use the standard `log::{error,warn,info,debug,trace}!` macros.
//! By default only `error!` reaches stderr (quiet success paths); `FIM_DEBUG=1`
//! (or [`Log::set_verbose`]) lets everything through. An optional file sink,
//! when set, always receives every record regardless of the stderr threshold
//! (used by the portal daemon/dispatcher/janitor for per-process log files).

use log::{Level, LevelFilter, Metadata, Record};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static SINK: Mutex<Option<File>> = Mutex::new(None);
static VERBOSE: AtomicBool = AtomicBool::new(false);

struct Backend;
static BACKEND: Backend = Backend;

impl log::Log for Backend {
  fn enabled(&self, _: &Metadata) -> bool {
    true
  }

  fn log(&self, record: &Record) {
    let line = format!("{}: {}\n", record.level(), record.args());

    if let Ok(mut guard) = SINK.lock() {
      if let Some(file) = guard.as_mut() {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
      }
    }

    if record.level() <= Level::Error || VERBOSE.load(Ordering::Relaxed) {
      let _ = std::io::stderr().write_all(line.as_bytes());
    }
  }

  fn flush(&self) {
    let _ = std::io::stderr().flush();
  }
}

/// The process-global logging backend.
pub struct Log;

impl Log {
  /// Install the logger and apply `FIM_DEBUG`. Idempotent across a process.
  pub fn init() {
    let _ = log::set_logger(&BACKEND);
    log::set_max_level(LevelFilter::Trace); // the backend decides what is emitted
    if std::env::var("FIM_DEBUG").as_deref() == Ok("1") {
      Log::set_verbose(true);
      // anyhow captures std::backtrace::Backtrace at error-construction time
      // when this is set; its {:?} rendering then appends `Stack backtrace:`.
      std::env::set_var("RUST_BACKTRACE", "1");
    }
  }

  /// Raise/lower the stderr threshold (true = emit all levels).
  pub fn set_verbose(verbose: bool) {
    VERBOSE.store(verbose, Ordering::Relaxed);
  }

  /// Direct the file sink at `path` (truncating). Every record is mirrored there.
  pub fn set_sink_file(path: &Path) -> std::io::Result<()> {
    let file = File::create(path)?;
    *SINK.lock().unwrap() = Some(file);
    Ok(())
  }

  /// Silence the file sink (e.g. in a forked child that should not write the parent's log).
  pub fn clear_sink() {
    *SINK.lock().unwrap() = None;
  }

  /// Append a raw block to the file sink without a level prefix, so a
  /// preformatted multi-line error lands in the log verbatim.
  pub fn write_raw(text: &str) {
    if let Ok(mut guard) = SINK.lock() {
      if let Some(file) = guard.as_mut() {
        let _ = file.write_all(text.as_bytes());
        let _ = file.write_all(b"\n");
        let _ = file.flush();
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::PathBuf;

  // The sink, the verbose flag, and fd 2 are process-global: every test in
  // this module serializes on one lock and leaves the state it found
  // (sink cleared, verbose off).
  static LOCK: Mutex<()> = Mutex::new(());

  struct Sink(PathBuf);

  impl Sink {
    fn new(name: &str) -> Sink {
      let path = std::env::temp_dir().join(format!("fim-log-test-{}-{name}", std::process::id()));
      let _ = std::fs::remove_file(&path);
      Sink(path)
    }

    fn contents(&self) -> String {
      std::fs::read_to_string(&self.0).unwrap()
    }
  }

  impl Drop for Sink {
    fn drop(&mut self) {
      Log::clear_sink();
      let _ = std::fs::remove_file(&self.0);
    }
  }

  /// Run `f` with fd 2 pointed at a pipe and return what it wrote — the real
  /// stderr stream the backend gates on, not a captured abstraction.
  fn capture_stderr<F: FnOnce()>(f: F) -> String {
    let mut fds = [0i32; 2];
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    let saved = unsafe { libc::dup(2) };
    assert!(saved >= 0);
    assert!(unsafe { libc::dup2(fds[1], 2) } >= 0);
    f();
    unsafe {
      libc::dup2(saved, 2);
      libc::close(saved);
      libc::close(fds[1]);
    }
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
      let n = unsafe { libc::read(fds[0], buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
      if n <= 0 {
        break;
      }
      out.extend_from_slice(&buf[..n as usize]);
    }
    unsafe { libc::close(fds[0]) };
    String::from_utf8_lossy(&out).into_owned()
  }

  /// True iff `haystack` carries `line` as one full line — pins the exact
  /// `LEVEL: message` record shape without claiming the whole stream (other
  /// test threads share the global sink/stderr and may interleave records).
  fn has_line(haystack: &str, line: &str) -> bool {
    haystack.lines().any(|l| l == line)
  }

  #[test]
  fn sink_receives_every_level_regardless_of_threshold() {
    let _guard = LOCK.lock().unwrap();
    Log::init();
    Log::set_verbose(false);
    let sink = Sink::new("all-levels");
    Log::set_sink_file(&sink.0).unwrap();
    log::error!("sink-e-msg");
    log::warn!("sink-w-msg");
    log::info!("sink-i-msg");
    log::debug!("sink-d-msg");
    let contents = sink.contents();
    assert!(has_line(&contents, "ERROR: sink-e-msg"));
    assert!(has_line(&contents, "WARN: sink-w-msg"));
    assert!(has_line(&contents, "INFO: sink-i-msg"));
    assert!(has_line(&contents, "DEBUG: sink-d-msg"));
  }

  #[test]
  fn stderr_carries_error_only_by_default() {
    let _guard = LOCK.lock().unwrap();
    Log::init();
    Log::set_verbose(false);
    let err = capture_stderr(|| {
      log::error!("gate-e");
      log::warn!("gate-w");
      log::info!("gate-i");
      log::debug!("gate-d");
    });
    assert!(has_line(&err, "ERROR: gate-e"));
    assert!(!err.contains("gate-w"));
    assert!(!err.contains("gate-i"));
    assert!(!err.contains("gate-d"));
  }

  #[test]
  fn verbose_lets_every_level_through_to_stderr() {
    let _guard = LOCK.lock().unwrap();
    Log::init();
    Log::set_verbose(true);
    let err = capture_stderr(|| {
      log::warn!("verbose-w");
      log::info!("verbose-i");
      log::debug!("verbose-d");
    });
    Log::set_verbose(false);
    assert!(has_line(&err, "WARN: verbose-w"));
    assert!(has_line(&err, "INFO: verbose-i"));
    assert!(has_line(&err, "DEBUG: verbose-d"));
  }

  #[test]
  fn set_sink_file_truncates_the_previous_contents() {
    let _guard = LOCK.lock().unwrap();
    Log::init();
    Log::set_verbose(false);
    let sink = Sink::new("truncate");
    std::fs::write(&sink.0, "stale contents\n").unwrap();
    Log::set_sink_file(&sink.0).unwrap();
    log::error!("truncate-fresh");
    let contents = sink.contents();
    assert!(!contents.contains("stale contents"));
    assert!(has_line(&contents, "ERROR: truncate-fresh"));
  }

  #[test]
  fn clear_sink_stops_the_mirror() {
    let _guard = LOCK.lock().unwrap();
    Log::init();
    Log::set_verbose(false);
    let sink = Sink::new("cleared");
    Log::set_sink_file(&sink.0).unwrap();
    log::error!("mirror-kept");
    Log::clear_sink();
    capture_stderr(|| log::error!("mirror-dropped"));
    let contents = sink.contents();
    assert!(has_line(&contents, "ERROR: mirror-kept"));
    assert!(!contents.contains("mirror-dropped"));
  }

  #[test]
  fn write_raw_appends_a_raw_block_with_a_trailing_newline() {
    let _guard = LOCK.lock().unwrap();
    Log::init();
    Log::set_verbose(false);
    let sink = Sink::new("raw-block");
    Log::set_sink_file(&sink.0).unwrap();
    Log::write_raw("Error: fatal\n\nCaused by:\n    origin");
    assert!(sink.contents().contains("Error: fatal\n\nCaused by:\n    origin\n"));
  }
}
