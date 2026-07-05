//! Publishes this instance's context into the process environment, so
//! every process spawned from here finds the runtime's tools, libraries,
//! and directories without re-deriving them.

use super::paths::Dir;
use crate::internal::env::Env;
use anyhow::Result;

pub struct Exports;

impl Exports {
  /// Publish the instance's context: any process spawned after this call
  /// resolves the runtime through its inherited environment.
  pub fn apply(dir: &Dir, pid: i32, name_root: &str) -> Result<()> {
    // The standard multiarch dirs are prepended to `LD_LIBRARY_PATH`.
    let multiarch = "/usr/lib/x86_64-linux-gnu:/usr/lib/i386-linux-gnu";
    let ld = match Env::get_opt("LD_LIBRARY_PATH")? {
      Some(existing) if !existing.is_empty() => format!("{multiarch}:{existing}"),
      _ => multiarch.to_string(),
    };
    Env::set("LD_LIBRARY_PATH", ld);

    // `PATH` is composed highest priority first: `path_dir_app_bin`,
    // the inherited `PATH` when present, the standard system dirs, then
    // `path_dir_app_sbin`.
    let mut segments = vec![dir.path_dir_app_bin.display().to_string()];
    if let Some(inherited) = Env::get_opt("PATH")? {
      if !inherited.is_empty() {
        segments.push(inherited);
      }
    }
    segments.extend(
      [
        "/sbin",
        "/usr/sbin",
        "/usr/local/sbin",
        "/bin",
        "/usr/bin",
        "/usr/local/bin",
      ]
      .map(String::from),
    );
    segments.push(dir.path_dir_app_sbin.display().to_string());

    Env::set("PATH", segments.join(":"));
    Env::set("FIM_DIR_SELF", dir.path_dir_self.to_string_lossy());
    Env::set("FIM_DIR_GLOBAL", dir.path_dir_global.to_string_lossy());
    Env::set("FIM_DIR_APP", dir.path_dir_app.to_string_lossy());
    Env::set("FIM_DIR_APP_BIN", dir.path_dir_app_bin.to_string_lossy());
    Env::set("FIM_DIR_APP_SBIN", dir.path_dir_app_sbin.to_string_lossy());
    Env::set("FIM_DIR_INSTANCE", dir.path_dir_instance.to_string_lossy());
    Env::set("FIM_DIR_LAYERS", dir.path_dir_host_data_layers.to_string_lossy());
    Env::set("FIM_PID", pid.to_string());
    Env::set("FIM_ROOT_ACTIVE", name_root);
    Env::set("FIM_DIR_RUNTIME", dir.path_dir_runtime.to_string_lossy());
    Env::set("FIM_DIR_RUNTIME_HOST", dir.path_dir_runtime_host.to_string_lossy());
    Env::set("FIM_DIR_DATA", dir.path_dir_host_data.to_string_lossy());
    Ok(())
  }
}
