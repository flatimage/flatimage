//! The sandbox user's identity, resolved and materialized for the
//! container to read.

use crate::config::Paths;
use crate::internal::env::Env;
use crate::reserved::Store;
use anyhow::{ensure, Context, Result};
use std::ffi::CStr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A uid/gid pair.
#[derive(Clone, Copy, Debug)]
pub struct Id {
  pub uid: u32,
  pub gid: u32,
}

/// A user identity materialised into the sandbox (passwd + bashrc).
#[derive(Clone, Debug)]
pub struct User {
  pub id: Id,
  pub name: String,
  pub path_dir_home: PathBuf,
  pub path_file_shell: PathBuf,
  pub path_file_bashrc: PathBuf,
  pub path_file_passwd: PathBuf,
}

impl User {
  /// Build the sandbox `User` and write its bashrc and passwd files.
  /// UID/GID resolve highest priority first:
  /// - the command-line override
  /// - `UID`/`GID` stored in the binary's environment
  /// - the host user
  ///
  /// Name and home resolve the stored value, then the host value,
  /// then the passwd entry; uid 0 is always `root` with home `/root`.
  /// The shell is the stored `SHELL`, else the embedded bash.
  pub fn resolve(store: &Store, paths: &Paths, uid_override: Option<u32>, gid_override: Option<u32>) -> Result<User> {
    let variables = crate::reserved::environment::EnvironmentSlot::to_map(&store.environment().entries()?);

    // SAFETY: getpwuid returns a pointer into a static buffer; copy out immediately.
    let (pw_uid, pw_gid, pw_name, pw_dir) = unsafe {
      let pw = libc::getpwuid(libc::getuid());
      ensure!(!pw.is_null(), "Failed to get current user info");
      let pw = &*pw;
      (
        pw.pw_uid,
        pw.pw_gid,
        CStr::from_ptr(pw.pw_name)
          .to_str()
          .context("passwd user name is not valid unicode")?
          .to_owned(),
        CStr::from_ptr(pw.pw_dir)
          .to_str()
          .context("passwd home directory is not valid unicode")?
          .to_owned(),
      )
    };

    // A stored UID/GID must parse as a number; an unparseable value
    // is an error.
    let env_uid = variables
      .get("UID")
      .map(|v| {
        v.parse::<u32>()
          .with_context(|| format!("stored UID is not a valid uid: {v:?}"))
      })
      .transpose()?;
    let env_gid = variables
      .get("GID")
      .map(|v| {
        v.parse::<u32>()
          .with_context(|| format!("stored GID is not a valid gid: {v:?}"))
      })
      .transpose()?;
    let id = Id {
      uid: uid_override.or(env_uid).unwrap_or(pw_uid),
      gid: gid_override.or(env_gid).unwrap_or(pw_gid),
    };

    let name = if id.uid == 0 {
      "root".to_string()
    } else {
      variables
        .get("USER")
        .cloned()
        .or_else(|| Env::get("USER").ok())
        .unwrap_or(pw_name)
    };
    let path_dir_home = if id.uid == 0 {
      PathBuf::from(crate::config::Guest::PATH_DIR_HOME_ROOT)
    } else {
      variables
        .get("HOME")
        .map(PathBuf::from)
        .or_else(|| Env::get("HOME").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(pw_dir))
    };
    let path_file_shell = variables
      .get("SHELL")
      .map(PathBuf::from)
      .unwrap_or_else(|| paths.bin.path_bin_bash.clone());

    let user = User {
      id,
      name,
      path_dir_home,
      path_file_shell,
      path_file_bashrc: paths.file.path_file_bashrc.clone(),
      path_file_passwd: paths.file.path_file_passwd.clone(),
    };

    let ps1 = variables.get("PS1").cloned().unwrap_or_default();
    user.write_bashrc(&paths.file.path_file_bashrc, &ps1)?;
    user.write_passwd(&paths.file.path_file_passwd)?;
    Ok(user)
  }

  /// The `/etc/passwd` line for this user.
  pub fn passwd_line(&self) -> String {
    format!(
      "{name}:x:{uid}:{gid}:{name}:{home}:{shell}",
      name = self.name,
      uid = self.id.uid,
      gid = self.id.gid,
      home = self.path_dir_home.display(),
      shell = self.path_file_shell.display(),
    )
  }

  pub fn write_passwd(&self, path: &Path) -> Result<()> {
    let mut file = fs::File::create(path).with_context(|| format!("open passwd '{}'", path.display()))?;
    writeln!(file, "{}", self.passwd_line())?;
    Ok(())
  }

  pub fn write_bashrc(&self, path: &Path, ps1: &str) -> Result<()> {
    let mut file = fs::File::create(path).with_context(|| format!("open bashrc '{}'", path.display()))?;
    if ps1.is_empty() {
      write!(file, r#"export PS1="[${{FIM_ROOT_ACTIVE:-flatimage}}] \W > ""#)?;
    } else {
      write!(file, "export PS1=\"{ps1}\"")?;
    }
    Ok(())
  }
}
