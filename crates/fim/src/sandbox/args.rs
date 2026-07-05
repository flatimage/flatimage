//! The accumulated bwrap invocation: every launch decision lands here as
//! CLI arguments, in the order it was pushed.

use super::types::Overlay;
use std::path::Path;

/// One launch attempt's bwrap argument vector plus the launcher-side
/// environment for the spawned process.
pub struct BwrapArgs {
  args: Vec<String>,
  env: Vec<String>,
  is_root: bool,
}

impl BwrapArgs {
  pub fn new() -> BwrapArgs {
    BwrapArgs {
      args: Vec::new(),
      env: Vec::new(),
      is_root: false,
    }
  }

  fn push_path(&mut self, flag: &str, src: &Path, dst: &Path) {
    self.args.push(flag.into());
    self.args.push(src.to_string_lossy().into_owned());
    self.args.push(dst.to_string_lossy().into_owned());
  }

  /// `--ro-bind-try src dst`.
  pub fn bind_ro(&mut self, src: &Path, dst: &Path) {
    self.push_path("--ro-bind-try", src, dst);
  }

  /// `--bind-try src dst`.
  pub fn bind_rw(&mut self, src: &Path, dst: &Path) {
    self.push_path("--bind-try", src, dst);
  }

  /// `--dev-bind-try src dst`.
  pub fn bind_dev(&mut self, src: &Path, dst: &Path) {
    self.push_path("--dev-bind-try", src, dst);
  }

  /// `--setenv key value`.
  pub fn set_env(&mut self, key: &str, value: &str) {
    self.args.push("--setenv".into());
    self.args.push(key.into());
    self.args.push(value.into());
  }

  /// `--uid N --gid N`; records whether the sandbox runs as root.
  pub fn set_uid_gid(&mut self, uid: u32, gid: u32) {
    self
      .args
      .extend(["--uid".into(), uid.to_string(), "--gid".into(), gid.to_string()]);
    self.is_root = uid == 0;
  }

  /// Raw flags (`--dev`, `--proc`, `--unshare-*`, plain `--bind` triples).
  pub fn push(&mut self, args: &[&str]) {
    self.args.extend(args.iter().map(|a| a.to_string()));
  }

  /// A `KEY=VALUE` entry for the launcher-side process environment (set on
  /// the bwrap process itself, not via `--setenv`).
  pub fn host_env(&mut self, entry: impl Into<String>) {
    self.env.push(entry.into());
  }

  /// Whether the sandbox user is UID 0.
  pub fn is_root(&self) -> bool {
    self.is_root
  }

  /// Prepend the bwrap native-overlay arguments: one `--overlay-src` per
  /// layer root (bottom-up), then `--overlay <upper> <work> /`.
  pub fn prepend_overlay(&mut self, overlay: &Overlay) {
    let mut prefix: Vec<String> = Vec::new();
    for layer in &overlay.vec_path_dir_layer {
      log::info!("Overlay layer '{}'", layer.display());
      prefix.push("--overlay-src".into());
      prefix.push(layer.to_string_lossy().into_owned());
    }
    prefix.push("--overlay".into());
    prefix.push(overlay.path_dir_upper.to_string_lossy().into_owned());
    prefix.push(overlay.path_dir_work.to_string_lossy().into_owned());
    prefix.push("/".into());
    prefix.extend(std::mem::take(&mut self.args));
    self.args = prefix;
  }

  /// Prepend the plain root bind (`--bind <root> /`) — the launch shape
  /// when no native overlay is engaged.
  pub fn prepend_root_bind(&mut self, path_dir_root: &Path) {
    let mut prefix = vec![
      "--bind".to_string(),
      path_dir_root.to_string_lossy().into_owned(),
      "/".to_string(),
    ];
    prefix.extend(std::mem::take(&mut self.args));
    self.args = prefix;
  }

  /// The final `(bwrap args, launcher env)` pair.
  pub fn into_parts(self) -> (Vec<String>, Vec<String>) {
    (self.args, self.env)
  }
}

impl Default for BwrapArgs {
  fn default() -> BwrapArgs {
    BwrapArgs::new()
  }
}
