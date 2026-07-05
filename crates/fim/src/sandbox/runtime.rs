//! The container-runtime probe: can bwrap create a user namespace here?
//! When it cannot, the cause is diagnosed first, so the pkexec repair
//! prompt appears only for a confirmed or suspected AppArmor restriction.

use crate::config::Host;
use crate::internal::env::Env;
use crate::internal::process::Subprocess;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The bwrap capability probe and its escalated repair.
pub struct BwrapRuntime;

impl BwrapRuntime {
  /// Resolve a working bwrap binary, installing the AppArmor-exempted
  /// copy via pkexec when that is the diagnosed cause.
  pub fn resolve(path_bin_bwrap: &Path, path_file_log_apparmor: &Path) -> Result<PathBuf> {
    // Try the embedded bwrap.
    if Self::probe(path_bin_bwrap) {
      return Ok(path_bin_bwrap.to_path_buf());
    }
    // Try a previously installed AppArmor-exempted bwrap.
    let opt = PathBuf::from(Host::PATH_BIN_BWRAP_APPARMOR);
    if Self::probe(&opt) {
      return Ok(opt);
    }

    // Bwrap failed — diagnose why before attempting the AppArmor fix.
    // User namespaces disabled by sysctl (Debian/Ubuntu).
    if Self::sysctl(Host::PATH_FILE_SYSCTL_USERNS_CLONE) == Some(0) {
      bail!("User namespaces are disabled (kernel.unprivileged_userns_clone=0)");
    }
    // Max user namespaces forced to zero (hardened kernels).
    if Self::sysctl(Host::PATH_FILE_SYSCTL_MAX_USERNS) == Some(0) {
      bail!("User namespaces are disabled (user.max_user_namespaces=0)");
    }
    // AppArmor restricting unprivileged user namespaces (Ubuntu 24.04+),
    // or AppArmor loaded at all (might restrict through other policy).
    let apparmor_suspected =
      Self::sysctl(Host::PATH_FILE_SYSCTL_APPARMOR_USERNS) == Some(1) || Path::new(Host::PATH_DIR_APPARMOR).exists();
    if apparmor_suspected {
      // Install an exempted bwrap copy under /opt/flatimage via pkexec.
      let pkexec = Env::search_path("pkexec")?;
      let helper = Env::search_path("fim_bwrap_apparmor")?;
      Subprocess::run(
        Command::new(pkexec)
          .arg(helper)
          .arg(path_file_log_apparmor)
          .arg(path_bin_bwrap),
      )?;
      return Ok(opt);
    }
    bail!("Bubblewrap failed to create a user namespace (no userns privileges, missing CONFIG_USER_NS, or a security module is blocking it)")
  }

  /// Whether `bin` can assemble a trivial sandbox.
  fn probe(bin: &Path) -> bool {
    Command::new(bin)
      .args(["--bind", "/", "/", "bash", "-c", "echo"])
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null())
      .status()
      .map(|s| s.success())
      .unwrap_or(false)
  }

  /// A sysctl file's integer value, `None` when unreadable or non-numeric.
  fn sysctl(path: &str) -> Option<i32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
  }
}
