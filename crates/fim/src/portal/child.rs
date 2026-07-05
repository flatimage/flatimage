//! Host-side child runner: executes one portal request, speaking the
//! per-command FIFO protocol back to the in-container dispatcher.
//!
//! The fork/exec is hand-rolled instead of `std::process::Command`: `spawn()`
//! there blocks on its internal error pipe until the child's pre-exec stage and
//! `execve` complete, but the grandchild's stdio setup can only finish after
//! the dispatcher opens its pump ends — which the dispatcher does only after
//! reading the pid this parent writes. With `Command` that is a circular wait
//! (the dispatcher's 5s poll on `pid.fifo` expires: "short read"); with a plain
//! `fork` the pid is written while the grandchild is still opening its FIFOs.

use crate::config::logs;
use crate::internal::env::Env;
use crate::internal::ffi::Cstr;
use crate::internal::fifo::Fifo;
use crate::internal::log::Log;
use crate::portal::heartbeat::Heartbeat;
use crate::portal::message::Message;
use anyhow::{bail, ensure, Context, Result};
use std::ffi::CString;
use std::path::{Path, PathBuf};

/// FIFO open timeout inside the grandchild — the shared portal-IPC timeout.
const FIFO_TIMEOUT_MS: u32 = 5_000;

/// Everything the grandchild touches between `fork` and `execve`, allocated up
/// front — the post-fork branch must not allocate (the daemon forks with its
/// heartbeat-monitor thread running).
struct ExecPlan {
  prog: CString,
  argv: Vec<CString>,
  envp: Vec<CString>,
  fifo_stdin: CString,
  fifo_stdout: CString,
  fifo_stderr: CString,
}

impl ExecPlan {
  fn new(message: &Message, command_path: &Path) -> Result<ExecPlan> {
    // Argv is the program path on index 0 + args on 1...
    let prog = Cstr::path(command_path)?;
    let mut argv = vec![prog.clone()];
    for arg in &message.command[1..] {
      argv.push(CString::new(arg.as_bytes()).context("argument contains NUL")?);
    }
    // The dispatcher ships its full environment
    let mut envp = Vec::with_capacity(message.environment.len());
    for entry in &message.environment {
      envp.push(CString::new(entry.as_bytes()).context("environment entry contains NUL")?);
    }
    Ok(ExecPlan {
      prog,
      argv,
      envp,
      fifo_stdin: Cstr::path(&message.fifos.stdin)?,
      fifo_stdout: Cstr::path(&message.fifos.stdout)?,
      fifo_stderr: Cstr::path(&message.fifos.stderr)?,
    })
  }

  /// Build the exec image before the fork, so the post-fork branch only
  /// reads pre-allocated data.
  fn vectors(&self) -> Vectors<'_> {
    Vectors {
      plan: self,
      argv: Cstr::ptr_vec(&self.argv),
      envp: Cstr::ptr_vec(&self.envp),
    }
  }
}

/// The allocation-free post-fork exec image: the NULL-terminated argv/envp
/// pointer arrays `execve` takes, referencing the plan's buffers, which the
/// borrow keeps alive.
struct Vectors<'a> {
  plan: &'a ExecPlan,
  argv: Vec<*const libc::c_char>,
  envp: Vec<*const libc::c_char>,
}

impl Vectors<'_> {
  /// Grandchild continuation after `fork`: async-signal-safe calls only, on
  /// the pre-built [`ExecPlan`]. Never returns.
  fn exec(&self, watch_pid: i32) -> ! {
    unsafe {
      // Die with the daemon-request child; if it is already gone PDEATHSIG
      // can no longer fire, so bail out instead of lingering.
      if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong, 0, 0, 0) != 0
        || libc::kill(watch_pid, 0) != 0
      {
        libc::_exit(1);
      }
      if !self.stdio_install() {
        libc::_exit(1);
      }
      libc::execve(self.plan.prog.as_ptr(), self.argv.as_ptr(), self.envp.as_ptr());
      libc::_exit(127);
    }
  }

  /// Install the three FIFOs on fds 0/1/2. stdin (`O_RDONLY`) succeeds
  /// instantly; stdout/stderr (`O_WRONLY`) retry until the dispatcher's
  /// pump opens the read end — the pumps start once the parent's pid write
  /// arrives, so both sides converge within the timeout.
  fn stdio_install(&self) -> bool {
    Self::dup_fifo(&self.plan.fifo_stdin, libc::O_RDONLY, 0)
      && Self::dup_fifo(&self.plan.fifo_stdout, libc::O_WRONLY, 1)
      && Self::dup_fifo(&self.plan.fifo_stderr, libc::O_WRONLY, 2)
  }

  /// Open a FIFO and install it on `target`.
  fn dup_fifo(path: &std::ffi::CStr, oflag: i32, target: i32) -> bool {
    let fd = Fifo::open_raw(path, oflag, FIFO_TIMEOUT_MS);
    if fd < 0 || unsafe { libc::dup2(fd, target) } < 0 {
      return false;
    }
    if fd != target {
      unsafe { libc::close(fd) };
    }
    true
  }
}

/// The host-side session of one portal request.
pub struct Runner<'a> {
  message: &'a Message,
}

impl<'a> Runner<'a> {
  pub fn new(message: &'a Message) -> Runner<'a> {
    Runner { message }
  }

  /// [`run`](Runner::run), logging into this connection's own file.
  pub fn run_logged(&self, logs: &logs::Daemon) -> Result<()> {
    let pid = std::process::id() as i32;
    let log = logs.path_file_child(pid);
    let _ = crate::internal::fs::Fs::create_parent(&log);
    let _ = Log::set_sink_file(&log);
    if self.message.command.is_empty() {
      bail!("Empty command");
    }
    self.run()
  }

  /// Fork/exec the message command, wiring stdio to the FIFOs and reporting
  /// pid + exit code. Heartbeat + signal forwarding run for the child's
  /// lifetime.
  pub fn run(&self) -> Result<()> {
    let command_path = self.resolve_program()?;
    let plan = ExecPlan::new(self.message, &command_path)?;
    let vectors = plan.vectors();
    let watch_pid = std::process::id() as i32;

    // SAFETY: the child branch runs only Vectors::exec (async-signal-safe
    // calls on pre-built data) and never returns.
    let pid_child = unsafe { libc::fork() };
    ensure!(pid_child >= 0, "could not fork grandchild: {}", std::io::Error::last_os_error());
    if pid_child == 0 {
      vectors.exec(watch_pid);
    }

    // The pid goes out immediately, while the grandchild is still opening
    // its FIFOs: the dispatcher needs it to start the stdio pumps the
    // grandchild's O_WRONLY opens are waiting on.
    let _ = Fifo::write_i32(&self.message.fifos.pid, pid_child);
    log::debug!("Child pid: {pid_child}");

    // Heartbeat writer — the dispatcher's sentinel process reads this
    // FIFO. While it ticks, the sentinel stays alive; on drop the sentinel
    // gets EOF and exits, which stops the dispatcher's redirect loops.
    let heartbeat = Heartbeat::start_blocking(&self.message.fifos.heartbeat);
    self.forward_signals(pid_child);

    let mut status: libc::c_int = 0;
    let waited = unsafe { libc::waitpid(pid_child, &mut status, 0) };
    // Stop the heartbeat first in every outcome: the sentinel gets EOF,
    // the dispatcher's pumps drain and stop.
    if waited != pid_child {
      drop(heartbeat);
      bail!("waitpid on grandchild failed: {}", std::io::Error::last_os_error());
    }
    if !libc::WIFEXITED(status) {
      // Signal-killed grandchild: no exit code exists — the exit FIFO
      // stays unwritten and the dispatcher reports its read timeout
      // instead.
      drop(heartbeat);
      bail!("Child exited abnormally");
    }
    let code = libc::WEXITSTATUS(status);
    log::debug!("Exit code: {code}");
    drop(heartbeat);
    let _ = Fifo::write_i32(&self.message.fifos.exit, code);
    Ok(())
  }

  /// Locate the requested program on PATH. When it is missing no grandchild
  /// exists: `-1` goes out on the pid FIFO and `1` on the exit FIFO so the
  /// dispatcher fails fast instead of timing out.
  fn resolve_program(&self) -> Result<PathBuf> {
    let program = self.message.command.first().context("Empty command")?;
    match Env::search_path(program) {
      Ok(path) => Ok(path),
      Err(e) => {
        let _ = Fifo::write_i32(&self.message.fifos.pid, -1);
        let _ = Fifo::write_i32(&self.message.fifos.exit, 1);
        bail!("Could not find program '{program}': {e}")
      }
    }
  }

  /// Detached signal forwarder: reads signal numbers the dispatcher writes
  /// on the signal FIFO and re-delivers them to the grandchild via kill(),
  /// which works because both live on the host in the same PID namespace.
  /// The thread ends when the FIFO's write ends close.
  fn forward_signals(&self, pid_child: i32) {
    let path = self.message.fifos.signal.clone();
    std::thread::spawn(move || {
      let Ok(c) = Cstr::path(&path) else { return };
      let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY) };
      if fd < 0 {
        return;
      }
      let mut sig: i32 = 0;
      while unsafe { libc::read(fd, &mut sig as *mut i32 as *mut libc::c_void, 4) } == 4 {
        if pid_child > 0 {
          unsafe { libc::kill(pid_child, sig) };
        }
      }
      unsafe { libc::close(fd) };
    });
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::Read;

  fn test_message(dir: &Path, command: Vec<String>) -> Message {
    let fifos = crate::config::CommandFifos::new(dir, std::process::id() as i32);
    let message = Message::new(command, fifos, vec!["PATH=/usr/bin:/bin".into()]);
    for fifo in [
      &message.fifos.stdin,
      &message.fifos.stdout,
      &message.fifos.stderr,
      &message.fifos.exit,
      &message.fifos.pid,
      &message.fifos.heartbeat,
      &message.fifos.signal,
    ] {
      Fifo::create(fifo).expect("fifo_create");
    }
    message
  }

  /// A real miniature handshake: this thread plays the dispatcher (read pid,
  /// pump stdout, read exit) while `Runner::run` drives the runner side.
  /// Guards the fork-first pid write: a runner that blocks on the
  /// grandchild's FIFO setup before writing the pid (as `Command::spawn`
  /// would) deadlocks this handshake.
  #[test]
  fn handshake_echo_roundtrip() {
    let dir = std::env::temp_dir().join(format!("fim-child-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create test dir");
    let message = test_message(&dir, vec!["echo".into(), "hello".into()]);

    let runner_message = message.clone();
    let runner = std::thread::spawn(move || Runner::new(&runner_message).run());

    let pid = Fifo::read_i32(&message.fifos.pid).expect("read grandchild pid");
    assert!(pid > 0, "grandchild pid should be positive, got {pid}");

    // Play the dispatcher's sentinel: drain the heartbeat to EOF so the
    // runner's heartbeat writer gets past its blocking open and can be
    // joined when the grandchild exits.
    let hb_path = message.fifos.heartbeat.clone();
    let sentinel = std::thread::spawn(move || {
      let mut buf = [0u8; 64];
      if let Ok(mut hb) = std::fs::File::open(&hb_path) {
        while hb.read(&mut buf).map(|n| n > 0).unwrap_or(false) {}
      }
    });

    // Dispatcher pumps: stdin writer (bounded open — echo may have already
    // exited and closed its read end), stdout/stderr readers to EOF.
    let fd_stdin =
      Fifo::open_raw(&Cstr::path(&message.fifos.stdin).expect("stdin cpath"), libc::O_WRONLY, FIFO_TIMEOUT_MS);
    if fd_stdin >= 0 {
      unsafe { libc::close(fd_stdin) };
    }
    // Open BOTH read ends before draining either. The grandchild opens
    // stdin, stdout, stderr in that order and execs only once all three
    // have peers (the production dispatcher supplies them via parallel
    // pump threads). Draining stdout to EOF before opening stderr leaves
    // the grandchild's stderr open reader-less until its 5s timeout
    // (_exit(1), empty stdout), and then blocks this thread forever on a
    // writer-less stderr open.
    let mut file_stdout = std::fs::File::open(&message.fifos.stdout).expect("open stdout fifo");
    let mut file_stderr = std::fs::File::open(&message.fifos.stderr).expect("open stderr fifo");
    let mut stdout = String::new();
    file_stdout.read_to_string(&mut stdout).expect("read stdout");
    let mut stderr = String::new();
    file_stderr.read_to_string(&mut stderr).expect("read stderr");

    let code = Fifo::read_i32(&message.fifos.exit).expect("read exit code");
    runner.join().expect("runner thread").expect("run result");
    sentinel.join().expect("sentinel thread");

    assert_eq!(stdout, "hello\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
    let _ = std::fs::remove_dir_all(&dir);
  }

  /// The program-not-found path never forks: `-1` and `1` arrive on the
  /// pid/exit FIFOs and `Runner::run` errors.
  #[test]
  fn missing_program_reports_through_fifos() {
    let dir = std::env::temp_dir().join(format!("fim-child-missing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create test dir");
    let message = test_message(&dir, vec!["no-such-program-fim-test".into()]);

    let runner_message = message.clone();
    let runner = std::thread::spawn(move || Runner::new(&runner_message).run());

    assert_eq!(Fifo::read_i32(&message.fifos.pid).expect("read pid"), -1);
    assert_eq!(Fifo::read_i32(&message.fifos.exit).expect("read exit"), 1);
    assert!(runner.join().expect("runner thread").is_err());
    let _ = std::fs::remove_dir_all(&dir);
  }
}
