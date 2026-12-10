//! The fundamental path topology: every path family the runtime uses is
//! defined here and nowhere else.

use crate::common::{FIM_COMMIT, FIM_TIMESTAMP};
use crate::internal::env::Env;
use crate::reserved::environment::EnvironmentSlot;
use crate::reserved::Store;
use anyhow::{ensure, Context, Result};
use fim_derive::Materialize;
use std::path::{Path, PathBuf};

/// `FIM_BIN_SELF`, validated: absolute, with a file name. Set by the boot
/// process (relocate) before anything derives paths from it.
fn bin_self() -> Result<PathBuf> {
  let path_bin_self = PathBuf::from(Env::get("FIM_BIN_SELF")?);
  ensure!(path_bin_self.is_absolute(), "FIM_BIN_SELF must be an absolute path, got {}", path_bin_self.display());
  Ok(path_bin_self)
}

/// Resolves the `FIM_DIR_DATA` override for the data directory: the
/// process environment's value takes precedence over the `fim-env` entry,
/// and `None` selects the default `.{BINARY_NAME}.data`. An empty value is
/// an error from either source; an unreadable store counts as no entry.
fn data_override(path_bin_self: &Path) -> Result<Option<PathBuf>> {
  if let Some(value) = Env::get_opt("FIM_DIR_DATA")? {
    ensure!(!value.is_empty(), "FIM_DIR_DATA is set but empty");
    return Ok(Some(PathBuf::from(value)));
  }
  let store = Store::new(path_bin_self);
  let variables = match store.environment().entries() {
    Ok(entries) => EnvironmentSlot::to_map(&entries),
    Err(error) => {
      log::debug!("Could not read the fim-env store for FIM_DIR_DATA: {error:#}");
      return Ok(None);
    }
  };
  match variables.get("FIM_DIR_DATA") {
    Some(value) => {
      ensure!(!value.is_empty(), "Stored FIM_DIR_DATA is set but empty");
      Ok(Some(PathBuf::from(value)))
    }
    None => Ok(None),
  }
}

/// Directory paths, all computed from the binary location and the build
/// stamps:
///
/// ```text
/// /tmp/fim/                                   (path_dir_global)
/// ├── app/
/// │   └── {COMMIT}_{TIMESTAMP}/               (path_dir_app)
/// │       ├── bin/                            (path_dir_app_bin)
/// │       ├── sbin/                           (path_dir_app_sbin)
/// │       └── instance/
/// │           └── <PID>/                      (path_dir_instance)
/// │               ├── bashrc / passwd
/// │               ├── portal/                 (path_dir_portal)
/// │               ├── logs/
/// │               ├── mount/                  (merged root)
/// │               └── layers/                 (layer mounts)
/// └── run/                                    (path_dir_runtime)
///     └── host/                               (path_dir_runtime_host)
///
/// {BINARY_DIR}/                               (path_dir_self)
/// └── .{BINARY_NAME}.data/                    (path_dir_host_data)
///     ├── tmp/                                (path_dir_host_data_tmp)
///     ├── work/<PID>/                         (fuse work)
///     ├── layers/                             (path_dir_host_data_layers)
///     ├── roots/                              (path_dir_host_data_roots)
///     └── casefold/
/// ```
#[derive(Debug, Materialize)]
#[materialize(exclude(
  path_dir_self,
  path_dir_portal,
  path_dir_runtime,
  path_dir_runtime_host,
  path_dir_host_data_flatroot_cache,
  path_dir_host_data_flatcapsule,
))]
pub struct Dir {
  /// Parent directory of the FlatImage binary.
  pub path_dir_self: PathBuf,
  /// Global temporary directory (`/tmp/fim`).
  pub path_dir_global: PathBuf,
  /// Application directory, versioned by commit/timestamp.
  pub path_dir_app: PathBuf,
  /// Application binaries directory.
  pub path_dir_app_bin: PathBuf,
  /// Application system binaries directory.
  pub path_dir_app_sbin: PathBuf,
  /// Instance-specific directory (per-PID).
  pub path_dir_instance: PathBuf,
  /// Portal FIFO directory for host<->guest IPC
  pub path_dir_portal: PathBuf,
  /// Runtime directory (`/tmp/fim/run`)
  pub path_dir_runtime: PathBuf,
  /// Host-side runtime directory: the host `/` is bound read-only here
  /// inside the sandbox.
  pub path_dir_runtime_host: PathBuf,
  /// Data directory next to the binary (or `FIM_DIR_DATA`).
  pub path_dir_host_data: PathBuf,
  /// Temporary files inside the data directory.
  pub path_dir_host_data_tmp: PathBuf,
  /// Committed-layer files inside the data directory.
  pub path_dir_host_data_layers: PathBuf,
  /// Root systems (the multi-root upper) inside the data directory.
  pub path_dir_host_data_roots: PathBuf,
  /// Flatroot download cache.
  pub path_dir_host_data_flatroot_cache: PathBuf,
  /// Flatcapsule resolved-libs cache.
  pub path_dir_host_data_flatcapsule: PathBuf,
}

impl Dir {
  /// Computes the full topology from `FIM_BIN_SELF` (+ the `FIM_DIR_DATA`
  /// override) and the build stamps. The runtime's directory variables are
  /// published during construction, before the override is resolved, so a
  /// stored `FIM_DIR_DATA` expands against them.
  pub fn new() -> Result<Dir> {
    let path_bin_self = bin_self()?;
    let dir = Dir::from_parts(&path_bin_self, None)?;
    Env::set("FIM_DIR_SELF", dir.path_dir_self.to_string_lossy());
    Env::set("FIM_DIR_GLOBAL", dir.path_dir_global.to_string_lossy());
    Env::set("FIM_DIR_APP", dir.path_dir_app.to_string_lossy());
    Env::set("FIM_DIR_APP_BIN", dir.path_dir_app_bin.to_string_lossy());
    Env::set("FIM_DIR_APP_SBIN", dir.path_dir_app_sbin.to_string_lossy());
    Env::set("FIM_DIR_INSTANCE", dir.path_dir_instance.to_string_lossy());
    Env::set("FIM_PID", std::process::id().to_string());
    Env::set("FIM_DIR_RUNTIME", dir.path_dir_runtime.to_string_lossy());
    Env::set("FIM_DIR_RUNTIME_HOST", dir.path_dir_runtime_host.to_string_lossy());
    Dir::from_parts(&path_bin_self, data_override(&path_bin_self)?)
  }

  /// Pure derivation from explicit inputs (the testable core of
  /// [`new`](Self::new)).
  pub fn from_parts(path_bin_self: &Path, data_override: Option<PathBuf>) -> Result<Dir> {
    let name_bin_self = path_bin_self
      .file_name()
      .with_context(|| format!("FIM_BIN_SELF has no file name: {}", path_bin_self.display()))?
      .to_str()
      .with_context(|| format!("FIM_BIN_SELF file name is not valid unicode: {}", path_bin_self.display()))?
      .to_owned();
    let self_dir = path_bin_self
      .parent()
      .with_context(|| format!("FIM_BIN_SELF has no parent directory: {}", path_bin_self.display()))?
      .to_path_buf();
    let global = PathBuf::from("/tmp/fim");
    let app = global.join("app").join(format!("{FIM_COMMIT}_{FIM_TIMESTAMP}"));
    let runtime = PathBuf::from("/tmp/fim/run");
    let host_data = match data_override {
      Some(value) => value,
      None => self_dir.join(format!(".{name_bin_self}.data")),
    };
    let pid = std::process::id() as i32;
    let mut dir = Dir {
      path_dir_self: self_dir,
      path_dir_global: global,
      path_dir_app_bin: app.join("bin"),
      path_dir_app_sbin: app.join("sbin"),
      path_dir_instance: PathBuf::new(),
      path_dir_portal: PathBuf::new(),
      path_dir_runtime_host: runtime.join("host"),
      path_dir_runtime: runtime,
      path_dir_host_data_tmp: host_data.join("tmp"),
      path_dir_host_data_layers: host_data.join("layers"),
      path_dir_host_data_roots: host_data.join("roots"),
      path_dir_host_data_flatroot_cache: host_data.join("flatroot").join("cache"),
      path_dir_host_data_flatcapsule: host_data.join("flatcapsule"),
      path_dir_host_data: host_data,
      path_dir_app: app,
    };
    // The instance directory dependent fields require the current pid
    dir.path_dir_instance = dir.path_dir_instance_of(pid);
    dir.path_dir_portal = dir.path_dir_instance.join("portal");
    Ok(dir)
  }

  /// `{app}/instance` — the registry every live instance registers under.
  pub fn path_dir_instances(&self) -> PathBuf {
    self.path_dir_app.join("instance")
  }

  /// `{app}/instance/{pid}`
  pub fn path_dir_instance_of(&self, pid: i32) -> PathBuf {
    self.path_dir_instances().join(pid.to_string())
  }

  /// `{app}/bin/{name}` — where an embedded tool is extracted.
  pub fn path_bin(&self, name: &str) -> PathBuf {
    self.path_dir_app_bin.join(name)
  }

  /// `{app}/sbin/{name}` — where a busybox applet symlink is installed.
  pub fn path_sbin(&self, name: &str) -> PathBuf {
    self.path_dir_app_sbin.join(name)
  }

  /// `{data}/work` — the busy-check registry, one subdirectory per live
  /// instance pid.
  pub fn path_dir_work(&self) -> PathBuf {
    self.path_dir_host_data.join("work")
  }

  /// `{data}/work/{pid}`
  pub fn path_dir_work_of(&self, pid: i32) -> PathBuf {
    self.path_dir_work().join(pid.to_string())
  }

  /// `{data}/roots/{name}` — the one spelling of the root-per-name family.
  pub fn path_dir_root(&self, name: &str) -> PathBuf {
    self.path_dir_host_data_roots.join(name)
  }

  /// `{data}/flatcapsule/{root}` — the capsule scan output per root.
  pub fn path_dir_capsule_out(&self, root: &str) -> PathBuf {
    self.path_dir_host_data_flatcapsule.join(root)
  }
}

/// Instance-specific configuration files.
pub struct File {
  pub path_file_bashrc: PathBuf,
  pub path_file_passwd: PathBuf,
}

/// Paths to embedded and extracted binaries.
pub struct Bin {
  /// Path to the FlatImage binary itself.
  pub path_bin_self: PathBuf,
  /// Embedded bash shell.
  pub path_bin_bash: PathBuf,
  /// DwarFS filesystem checker.
  pub path_bin_dwarfsck: PathBuf,
  /// Flatcapsule binary for host GPU userspace resolution.
  pub path_bin_flatcapsule: PathBuf,
  /// Flatroot binary for root system management.
  pub path_bin_flatroot: PathBuf,
  /// Janitor cleanup process.
  pub path_bin_janitor: PathBuf,
  /// Portal daemon for host-container IPC.
  pub path_bin_portal_daemon: PathBuf,
  /// Portal dispatcher for command routing.
  pub path_bin_portal_dispatcher: PathBuf,
}

/// Transient files, pid-scoped, under `{data}/tmp`.
pub struct Scratch {
  path_dir_tmp: PathBuf,
  pid: i32,
}

impl Scratch {
  pub fn new(path_dir_tmp: &Path, pid: i32) -> Scratch {
    Scratch {
      path_dir_tmp: path_dir_tmp.to_path_buf(),
      pid,
    }
  }

  /// `layer.tmp` — the DwarFS image being built by a layer save.
  pub fn path_file_layer(&self) -> PathBuf {
    self.path_dir_tmp.join("layer.tmp")
  }

  /// `compression.list` — the file list for compression and subsequent
  /// removal
  pub fn path_file_compression_list(&self) -> PathBuf {
    self.path_dir_tmp.join("compression.list")
  }

  /// `icon-resized-{pid}.png` — the oversized-icon downscale target.
  pub fn path_file_icon_resized(&self) -> PathBuf {
    self.path_dir_tmp.join(format!("icon-resized-{}.png", self.pid))
  }

  /// `icon-{pid}.{ext}` — the icon image copied out of the binary so the
  /// install pass has a file to read; removed when the pass ends.
  pub fn path_file_icon(&self, ext: &str) -> PathBuf {
    self.path_dir_tmp.join(format!("icon-{}.{ext}", self.pid))
  }

  /// `icon-download-{pid}{extension}` — an icon fetched from the URL in the
  /// manifest (the extension carries its dot).
  pub fn path_file_icon_download(&self, extension: &str) -> PathBuf {
    self.path_dir_tmp.join(format!("icon-download-{}{extension}", self.pid))
  }

  /// `work-{pid}`: the overlayfs work directory of a launch
  pub fn path_dir_work(&self) -> PathBuf {
    self.path_dir_tmp.join(format!("work-{}", self.pid))
  }
}

/// Artifact names over caller-supplied directories.
pub struct Naming;

impl Naming {
  /// `{dir}/layer-{num:03}.layer` — a committed layer file.
  pub fn path_file_layer_numbered(path_dir: &Path, num: u32) -> PathBuf {
    path_dir.join(format!("layer-{num:03}.layer"))
  }

  /// The layer number of a `layer-{num:03}.layer` file name; `None` for
  /// any other name.
  pub fn layer_number(path_file: &Path) -> Option<u32> {
    let name = path_file.file_name()?.to_str()?;
    name.strip_prefix("layer-")?.strip_suffix(".layer")?.parse().ok()
  }

  /// `{dir}/manifest.json` — the flatcapsule scan output contract.
  pub fn path_file_capsule_manifest(path_dir: &Path) -> PathBuf {
    path_dir.join("manifest.json")
  }
}

/// All fundamental FlatImage paths: directories, instance files, binaries,
/// and the scratch vocabulary.
pub struct Paths {
  pub dir: Dir,
  pub file: File,
  pub bin: Bin,
  pub scratch: Scratch,
}

impl Paths {
  /// Compute every path from `FIM_BIN_SELF` and the process ID.
  pub(super) fn new() -> Result<Paths> {
    let path_bin_self = bin_self()?;
    let dir = Dir::new()?;
    let file = File {
      path_file_bashrc: dir.path_dir_instance.join("bashrc"),
      path_file_passwd: dir.path_dir_instance.join("passwd"),
    };
    let bin = Bin {
      path_bin_self,
      path_bin_bash: dir.path_bin("bash"),
      path_bin_dwarfsck: dir.path_bin("dwarfsck"),
      path_bin_flatcapsule: dir.path_bin("flatcapsule"),
      path_bin_flatroot: dir.path_bin("flatroot"),
      path_bin_janitor: dir.path_bin("fim_janitor"),
      path_bin_portal_daemon: dir.path_bin("fim_portal_daemon"),
      path_bin_portal_dispatcher: dir.path_bin("fim_portal"),
    };
    let scratch = Scratch::new(&dir.path_dir_host_data_tmp, std::process::id() as i32);
    Ok(Paths {
      dir,
      file,
      bin,
      scratch,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn dir() -> Dir {
    Dir::from_parts(Path::new("/apps/tool.flatimage"), None).unwrap()
  }

  #[test]
  fn app_tree_is_rooted_at_tmp_fim_with_the_build_stamps() {
    let d = dir();
    let app = format!("/tmp/fim/app/{FIM_COMMIT}_{FIM_TIMESTAMP}");
    assert_eq!(d.path_dir_global, PathBuf::from("/tmp/fim"));
    assert_eq!(d.path_dir_app, PathBuf::from(&app));
    assert_eq!(d.path_dir_app_bin, PathBuf::from(format!("{app}/bin")));
    assert_eq!(d.path_dir_app_sbin, PathBuf::from(format!("{app}/sbin")));
    assert_eq!(d.path_dir_runtime, PathBuf::from("/tmp/fim/run"));
    assert_eq!(d.path_dir_runtime_host, PathBuf::from("/tmp/fim/run/host"));
  }

  #[test]
  fn data_tree_sits_next_to_the_binary_as_a_dotted_dir() {
    let d = dir();
    assert_eq!(d.path_dir_host_data, PathBuf::from("/apps/.tool.flatimage.data"));
    assert_eq!(d.path_dir_host_data_tmp, PathBuf::from("/apps/.tool.flatimage.data/tmp"));
    assert_eq!(d.path_dir_host_data_layers, PathBuf::from("/apps/.tool.flatimage.data/layers"));
    assert_eq!(d.path_dir_host_data_roots, PathBuf::from("/apps/.tool.flatimage.data/roots"));
    assert_eq!(d.path_dir_host_data_flatroot_cache, PathBuf::from("/apps/.tool.flatimage.data/flatroot/cache"));
  }

  #[test]
  fn data_override_replaces_the_dotted_dir() {
    let d = Dir::from_parts(Path::new("/apps/tool"), Some(PathBuf::from("/data"))).unwrap();
    assert_eq!(d.path_dir_host_data, PathBuf::from("/data"));
    assert_eq!(d.path_dir_host_data_roots, PathBuf::from("/data/roots"));
  }

  #[test]
  fn instance_family_and_current_instance_agree() {
    let d = dir();
    let app = format!("/tmp/fim/app/{FIM_COMMIT}_{FIM_TIMESTAMP}");
    assert_eq!(d.path_dir_instances(), PathBuf::from(format!("{app}/instance")));
    assert_eq!(d.path_dir_instance_of(7), PathBuf::from(format!("{app}/instance/7")));
    let pid = std::process::id() as i32;
    assert_eq!(d.path_dir_instance, d.path_dir_instance_of(pid));
    assert_eq!(d.path_dir_portal, d.path_dir_instance_of(pid).join("portal"));
  }

  #[test]
  fn tool_and_applet_locations_live_under_the_app_tree() {
    let d = dir();
    let app = format!("/tmp/fim/app/{FIM_COMMIT}_{FIM_TIMESTAMP}");
    assert_eq!(d.path_bin("bwrap"), PathBuf::from(format!("{app}/bin/bwrap")));
    assert_eq!(d.path_sbin("ls"), PathBuf::from(format!("{app}/sbin/ls")));
  }

  #[test]
  fn work_root_and_capsule_families_live_under_the_data_dir() {
    let d = dir();
    assert_eq!(d.path_dir_work(), PathBuf::from("/apps/.tool.flatimage.data/work"));
    assert_eq!(d.path_dir_work_of(42), PathBuf::from("/apps/.tool.flatimage.data/work/42"));
    assert_eq!(d.path_dir_root("debian-bookworm"), PathBuf::from("/apps/.tool.flatimage.data/roots/debian-bookworm"));
    assert_eq!(
      d.path_dir_capsule_out("debian-bookworm"),
      PathBuf::from("/apps/.tool.flatimage.data/flatcapsule/debian-bookworm")
    );
  }

  #[test]
  fn scratch_names_are_pid_scoped() {
    let s = Scratch::new(Path::new("/data/tmp"), 9);
    assert_eq!(s.path_file_layer(), PathBuf::from("/data/tmp/layer.tmp"));
    assert_eq!(s.path_file_compression_list(), PathBuf::from("/data/tmp/compression.list"));
    assert_eq!(s.path_file_icon_resized(), PathBuf::from("/data/tmp/icon-resized-9.png"));
    assert_eq!(s.path_file_icon("svg"), PathBuf::from("/data/tmp/icon-9.svg"));
    assert_eq!(s.path_file_icon_download(".png"), PathBuf::from("/data/tmp/icon-download-9.png"));
    assert_eq!(s.path_dir_work(), PathBuf::from("/data/tmp/work-9"));
  }

  #[test]
  fn layer_naming_round_trips() {
    assert_eq!(Naming::path_file_layer_numbered(Path::new("/layers"), 7), PathBuf::from("/layers/layer-007.layer"));
    assert_eq!(Naming::layer_number(Path::new("/layers/layer-042.layer")), Some(42));
    assert_eq!(Naming::layer_number(Path::new("/layers/unrelated.txt")), None);
  }

  #[test]
  fn capsule_manifest_name_is_the_flatcapsule_contract() {
    assert_eq!(Naming::path_file_capsule_manifest(Path::new("/out")), PathBuf::from("/out/manifest.json"));
  }

  #[test]
  fn relative_binary_paths_are_usable_only_via_from_parts_validation_upstream() {
    // from_parts itself only requires a parent and a file name.
    let err = Dir::from_parts(Path::new("/"), None).unwrap_err();
    assert!(err.to_string().contains("no file name"));
  }
}
