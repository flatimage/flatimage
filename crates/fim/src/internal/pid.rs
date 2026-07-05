//! Process-liveness probing.

/// Process-liveness queries against the host PID namespace.
pub struct Pid;

impl Pid {
  /// True iff a process with `pid` exists (signal-0 probe).
  pub fn alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
  }
}
