//! Subprocess spawning over `std::process::Command`.
//!
//! Most call sites build a `Command` directly; this module ties a child's
//! lifetime to the process that needs it — a long-lived helper (a FUSE
//! mount) dies with its watcher, a daemon outlives its launcher.

use crate::internal::ffi::Cstr;
use anyhow::{bail, ensure, Context, Result};
use std::ffi::{CString, OsString};
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

/// Make the spawned child receive `SIGKILL` when `watch_pid` dies
/// (`PR_SET_PDEATHSIG`), exiting immediately if `watch_pid` is already gone —
/// PDEATHSIG cannot fire retroactively, so a child forked after the watched
/// process died would otherwise linger forever.
pub trait DieWithParent {
  fn die_with_parent(&mut self, watch_pid: i32) -> &mut Self;
}

impl DieWithParent for Command {
  fn die_with_parent(&mut self, watch_pid: i32) -> &mut Self {
    // SAFETY: pre_exec runs in the forked child before exec; only async-signal-safe calls.
    unsafe {
      self.pre_exec(move || {
        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong, 0, 0, 0) != 0 {
          return Err(std::io::Error::last_os_error());
        }
        if libc::kill(watch_pid, 0) != 0 {
          libc::_exit(1);
        }
        Ok(())
      });
    }
    self
  }
}

/// Spawn, detach, and exit-code conveniences over `Command`.
pub struct Subprocess;

impl Subprocess {
  /// Run `cmd` as a detached daemon: double fork (`fork` → `setsid` → `fork`),
  /// the grandchild is adopted by init (no zombie, survives this process),
  /// changes to `/`, resets the umask, points stdio at `/dev/null`, and execs.
  /// Returns once the intermediate child has been reaped.
  ///
  /// Everything the grandchild needs (program path, argv, envp, the null fd) is
  /// prepared before the first fork — the post-fork branches allocate nothing,
  /// so forking from a threaded process stays safe.
  pub fn spawn_detached(cmd: &Command) -> Result<()> {
    // Resolve the program like Command would: bare names go through PATH.
    let program = Path::new(cmd.get_program());
    let path_program = if program.components().count() > 1 || program.is_absolute() {
      program.to_path_buf()
    } else {
      crate::internal::env::Env::search_path(&program.to_string_lossy())?
    };
    let c_prog = Cstr::bytes(path_program.as_os_str().as_bytes().to_vec())?;

    let mut argv: Vec<CString> = vec![c_prog.clone()];
    for arg in cmd.get_args() {
      argv.push(Cstr::bytes(arg.as_bytes().to_vec())?);
    }

    // The Command env is a delta over ours: None means "remove".
    let mut env: std::collections::BTreeMap<OsString, OsString> = std::env::vars_os().collect();
    for (key, value) in cmd.get_envs() {
      match value {
        Some(v) => {
          env.insert(key.to_os_string(), v.to_os_string());
        }
        None => {
          env.remove(key);
        }
      }
    }
    let mut envp: Vec<CString> = Vec::with_capacity(env.len());
    for (key, value) in env {
      let mut entry = key.into_vec();
      entry.push(b'=');
      entry.extend_from_slice(value.as_bytes());
      envp.push(Cstr::bytes(entry)?);
    }

    let argv_ptrs = Cstr::ptr_vec(&argv);
    let envp_ptrs = Cstr::ptr_vec(&envp);

    let c_devnull = Cstr::bytes(b"/dev/null".to_vec())?;
    let c_root = Cstr::bytes(b"/".to_vec())?;
    let fd_null = unsafe { libc::open(c_devnull.as_ptr(), libc::O_RDWR) };
    ensure!(fd_null >= 0, "could not open /dev/null: {}", std::io::Error::last_os_error());

    // SAFETY: the child branches below run only async-signal-safe calls
    // (setsid/fork/chdir/umask/dup2/execve/_exit) on pre-built data.
    let intermediate = unsafe { libc::fork() };
    if intermediate < 0 {
      unsafe { libc::close(fd_null) };
      bail!("fork failed: {}", std::io::Error::last_os_error());
    }
    if intermediate > 0 {
      unsafe { libc::close(fd_null) };
      let mut status: libc::c_int = 0;
      ensure!(
        unsafe { libc::waitpid(intermediate, &mut status, 0) } == intermediate,
        "waitpid on detach intermediate failed: {}",
        std::io::Error::last_os_error()
      );
      ensure!(
        libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0,
        "could not detach '{}'",
        path_program.display()
      );
      return Ok(());
    }

    // Intermediate child: new session, then fork the daemon and exit so the
    // daemon is orphaned onto init.
    unsafe {
      if libc::setsid() < 0 {
        libc::_exit(1);
      }
      let daemon = libc::fork();
      if daemon < 0 {
        libc::_exit(1);
      }
      if daemon > 0 {
        libc::_exit(0);
      }
      // Daemon: leave the launcher's cwd (would keep it busy), reset the
      // umask, and detach stdio — a daemon must not inherit the parent's IO;
      // it reports only through its own log sink.
      let _ = libc::chdir(c_root.as_ptr());
      libc::umask(0);
      libc::dup2(fd_null, 0);
      libc::dup2(fd_null, 1);
      libc::dup2(fd_null, 2);
      if fd_null > 2 {
        libc::close(fd_null);
      }
      libc::execve(c_prog.as_ptr(), argv_ptrs.as_ptr(), envp_ptrs.as_ptr());
      libc::_exit(127);
    }
  }

  /// Map an `ExitStatus` to its code, or an error if killed by a signal.
  pub fn exit_code(status: ExitStatus) -> Result<i32> {
    match status.code() {
      Some(code) => Ok(code),
      None => bail!("process terminated by signal {:?}", status.signal()),
    }
  }

  /// Spawn `cmd`, wait, and return its exit code.
  pub fn run(cmd: &mut Command) -> Result<i32> {
    let status = cmd.status().context("failed to spawn process")?;
    Subprocess::exit_code(status)
  }

  /// Spawn `cmd` capturing stdout/stderr (optionally feeding `stdin`), and return
  /// `(exit_code, stdout, stderr)`.
  pub fn output(cmd: &mut Command, stdin: Option<&[u8]>) -> Result<(i32, Vec<u8>, Vec<u8>)> {
    cmd
      .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
      .stdout(Stdio::piped())
      .stderr(Stdio::piped());
    let mut child = cmd.spawn().context("failed to spawn process")?;
    if let Some(data) = stdin {
      child
        .stdin
        .take()
        .context("child stdin missing")?
        .write_all(data)
        .context("failed to write child stdin")?;
    }
    let out = child.wait_with_output().context("failed to wait for process")?;
    Ok((out.status.code().unwrap_or(-1), out.stdout, out.stderr))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  struct TempDir(std::path::PathBuf);

  impl TempDir {
    fn new(name: &str) -> TempDir {
      let path = std::env::temp_dir().join(format!("fim-process-test-{}-{name}", std::process::id()));
      std::fs::create_dir_all(&path).unwrap();
      TempDir(path)
    }
  }

  impl Drop for TempDir {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.0);
    }
  }

  fn wait_for<F: Fn() -> bool>(cond: F) -> bool {
    for _ in 0..500 {
      if cond() {
        return true;
      }
      std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
  }

  #[test]
  fn spawn_detached_runs_the_daemon_outside_our_process_tree() {
    let dir = TempDir::new("detach");
    let pidfile = dir.0.join("pid");
    let mut cmd = Command::new("sh");
    // The sleep keeps /proc/<pid> alive long enough to read its PPid.
    cmd.arg("-c").arg(format!("echo $$ > '{}'; sleep 1", pidfile.display()));
    Subprocess::spawn_detached(&cmd).unwrap();
    assert!(wait_for(|| std::fs::read_to_string(&pidfile)
      .map(|s| !s.trim().is_empty())
      .unwrap_or(false)));
    let daemon_pid: i32 = std::fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
    let status = std::fs::read_to_string(format!("/proc/{daemon_pid}/status")).unwrap();
    let ppid: i32 = status
      .lines()
      .find(|l| l.starts_with("PPid:"))
      .and_then(|l| l.trim_start_matches("PPid:").trim().parse().ok())
      .unwrap();
    assert_ne!(ppid, std::process::id() as i32, "daemon must be reparented away from us");
  }

  #[test]
  fn spawn_detached_env_delta_reaches_the_daemon() {
    let dir = TempDir::new("detach-env");
    let out = dir.0.join("out");
    let mut cmd = Command::new("sh");
    cmd
      .arg("-c")
      .arg(format!("echo \"$FIM_DETACH_TEST\" > '{}'", out.display()));
    cmd.env("FIM_DETACH_TEST", "carried");
    Subprocess::spawn_detached(&cmd).unwrap();
    assert!(wait_for(|| std::fs::read_to_string(&out)
      .map(|s| s.trim() == "carried")
      .unwrap_or(false)));
  }

  #[test]
  fn die_with_parent_exits_when_the_watched_pid_is_already_gone() {
    // A pid above the kernel's pid_max never exists, so kill(pid, 0) fails
    // and the pre-exec stage exits 1 before the program runs.
    let code = Subprocess::run(Command::new("true").die_with_parent(i32::MAX)).unwrap();
    assert_eq!(code, 1);
  }

  #[test]
  fn die_with_parent_passes_through_with_a_live_watched_pid() {
    let code = Subprocess::run(Command::new("true").die_with_parent(std::process::id() as i32)).unwrap();
    assert_eq!(code, 0);
  }

  #[test]
  fn run_returns_the_failing_exit_code() {
    let code = Subprocess::run(Command::new("sh").args(["-c", "exit 7"])).unwrap();
    assert_eq!(code, 7);
  }

  #[test]
  fn exit_code_reports_signal_termination_as_an_error() {
    let mut child = Command::new("sleep").arg("5").spawn().unwrap();
    unsafe { libc::kill(child.id() as i32, libc::SIGKILL) };
    let status = child.wait().unwrap();
    let err = Subprocess::exit_code(status).unwrap_err();
    assert!(err.to_string().contains("terminated by signal"), "unexpected error: {err}");
  }

  #[test]
  fn output_captures_stdout_stderr_and_feeds_stdin() {
    let (code, stdout, stderr) = Subprocess::output(
      Command::new("sh").args(["-c", "read line; echo \"out-$line\"; echo err-line >&2; exit 3"]),
      Some(b"ping\n"),
    )
    .unwrap();
    assert_eq!(code, 3);
    assert_eq!(stdout, b"out-ping\n");
    assert_eq!(stderr, b"err-line\n");
  }
}
