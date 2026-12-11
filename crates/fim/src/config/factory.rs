//! The configuration factory: assembles the [`FlatImage`] the whole
//! runtime reads.

use super::exports::Exports;
use super::flags::Flags;
use super::fuse::Fuse;
use super::logs;
use super::paths::Paths;
use super::portal::Portal;
use crate::common::FIM_RESERVED_SIZE;
use crate::internal::env::Env;
use crate::internal::fs::Fs;
use crate::layer::stack::Layers;
use crate::portal::daemon::{Daemon, Mode};
use crate::reserved::environment::EnvironmentSlot;
use crate::reserved::Store;
use anyhow::{ensure, Context, Result};
use fim_derive::Materialize;
use std::path::PathBuf;

/// Log file paths for every subsystem
#[derive(Materialize)]
pub struct Logs {
  pub sandbox: logs::Sandbox,
  pub daemon_host: logs::Daemon,
  pub daemon_guest: logs::Daemon,
  pub dispatcher: logs::Dispatcher,
  pub filesystems: logs::Filesystems,
  pub path_file_boot: PathBuf,
  path_dir_sandbox: PathBuf,
  path_dir_fuse: PathBuf,
  path_dir_daemon_host: PathBuf,
  path_dir_daemon_guest: PathBuf,
}

impl Logs {
  fn new(path_dir_log: &std::path::Path) -> Logs {
    let path_dir_sandbox = path_dir_log.join("sandbox");
    let path_dir_fuse = path_dir_log.join("fuse");
    let path_dir_daemon_host = path_dir_log.join("daemon").join("host");
    let path_dir_daemon_guest = path_dir_log.join("daemon").join("guest");
    Logs {
      sandbox: logs::Sandbox::new(&path_dir_sandbox),
      daemon_host: logs::Daemon::new(&path_dir_daemon_host),
      daemon_guest: logs::Daemon::new(&path_dir_daemon_guest),
      dispatcher: logs::Dispatcher::new(&path_dir_log.join("dispatcher")),
      filesystems: logs::Filesystems::new(&path_dir_fuse),
      path_file_boot: path_dir_log.join("boot.log"),
      path_dir_sandbox,
      path_dir_fuse,
      path_dir_daemon_host,
      path_dir_daemon_guest,
    }
  }
}

/// The two portal daemon endpoints, one per side of the PID-namespace boundary.
pub struct DaemonPair {
  pub host: Daemon,
  pub guest: Daemon,
}

/// The per-module configurations of one instance.
pub struct Config {
  pub fuse: Fuse,
  pub daemon: DaemonPair,
}

impl Config {
  /// Builds the per-module configurations for this instance.
  fn new(layers: Layers, is_casefold: bool, paths: &Paths) -> Result<Config> {
    let dir = &paths.dir;
    let bin = &paths.bin;
    let store = Store::new(&bin.path_bin_self);
    let path_dir_mount = dir.path_dir_instance.join("mount");
    let path_dir_capsule = dir.path_dir_instance.join("capsule");
    let path_dir_work = dir.path_dir_work_of(std::process::id() as i32);
    let path_dir_upper = dir.path_dir_host_data_roots.clone();
    let path_dir_layers = dir.path_dir_instance.join("layers");
    let path_dir_ciopfs = dir.path_dir_host_data.join("casefold");

    // Compression level: default 7 when unset; a set value must be an
    // integer in 0-9.
    let compression_level: u32 = match Env::get_opt("FIM_COMPRESSION_LEVEL")? {
      Some(value) => {
        let level: u32 = value
          .parse()
          .with_context(|| format!("FIM_COMPRESSION_LEVEL must be an integer 0-9, got {value:?}"))?;
        ensure!(level <= 9, "FIM_COMPRESSION_LEVEL must be in 0-9, got {level}");
        level
      }
      None => 7,
    };

    // Capsules need a host-readable merged rootfs, for bubblewrap this is not exposed directly,
    // this flag is used to point this out
    let capsule_field = store.capsules();
    let require_host_merge = capsule_field.contains(crate::reserved::capsules::Capsule::Gpu)?
      || capsule_field.contains(crate::reserved::capsules::Capsule::Audio)?;

    let fuse = Fuse {
      is_casefold,
      compression_level,
      overlay_type: store.overlay().resolve()?,
      path_dir_mount,
      path_dir_capsule,
      path_dir_work,
      path_dir_upper,
      path_dir_layers,
      path_dir_ciopfs,
      path_bin_janitor: bin.path_bin_janitor.clone(),
      path_bin_self: bin.path_bin_self.clone(),
      layers,
      require_host_merge,
    };

    let pid = std::process::id() as i32;
    let portal = Portal::new(dir);
    let daemon = DaemonPair {
      host: portal.daemon(pid, Mode::Host, &bin.path_bin_portal_daemon),
      guest: portal.daemon(pid, Mode::Guest, &bin.path_bin_portal_daemon),
    };

    Ok(Config { fuse, daemon })
  }
}

/// The single source of truth for all FlatImage configuration.
pub struct FlatImage {
  /// Current instance process ID.
  pub pid: i32,
  /// Active root system name (e.g. `debian-bookworm`).
  pub name_root_active: String,
  /// Runtime feature flags.
  pub flags: Flags,
  /// Log file paths for all subsystems.
  pub logs: Logs,
  /// Module configurations (filesystem stack, portal daemons).
  pub config: Config,
  /// Directory, file, binary, and scratch paths.
  pub paths: Paths,
}

impl FlatImage {
  /// Builds the [`FlatImage`]: after this call the instance is ready to run
  pub fn new() -> Result<FlatImage> {
    let paths = Paths::new()?;
    paths.dir.materialize()?;
    let store = Store::new(&paths.bin.path_bin_self);

    let name_root = Self::root_resolve(&store)?;

    // An empty name means no root is configured yet — valid here, since
    // admin commands run without one; the executor is the gate that
    // refuses container-entering commands in that state.
    if !name_root.is_empty() {
      let path_dir_root = paths.dir.path_dir_root(&name_root);
      if !path_dir_root.exists() {
        Fs::create_directories(&path_dir_root)?;
      }
    }

    let flags = Flags::new(&store)?;
    let logs = Logs::new(&paths.dir.path_dir_instance.join("logs"));

    // Every command mirrors fatal errors into boot.log, so its dir must
    // exist for every invocation.
    Fs::create_parent(&logs.path_file_boot)?;

    // Layers stack in push order, later overriding earlier: the binary's
    // appended layers (past the reserved region), then the data dir's
    // `layers/` directory, then the per-launch `FIM_LAYERS` extras on top.
    let mut layers = Layers::new();
    layers.push_binary(&paths.bin.path_bin_self, Store::offset() + FIM_RESERVED_SIZE);
    layers
      .push(&paths.dir.path_dir_host_data_layers)
      .context("Failed to gather data-dir layers")?;
    layers
      .push_from_var("FIM_LAYERS")
      .context("Failed to gather FIM_LAYERS layers")?;
    layers
      .annotate(&store)
      .context("Failed to annotate layers with kind/mountpoint")?;

    let config = Config::new(layers, flags.is_casefold, &paths)?;

    let pid = std::process::id() as i32;
    Env::get("FIM_BIN_SELF").context("Path to self is not defined")?;
    Exports::apply(&paths.dir, &name_root)?;

    Ok(FlatImage {
      pid,
      name_root_active: name_root,
      flags,
      logs,
      config,
      paths,
    })
  }

  /// Resolves the active root name: the `FIM_ROOT` process variable, then the
  /// entry in the environment slot, then the name in active root reserved
  /// space.
  fn root_resolve(store: &Store) -> Result<String> {
    // Environment
    if let Some(value) = Env::get_opt("FIM_ROOT")? {
      ensure!(!value.is_empty(), "FIM_ROOT is set but empty");
      return Ok(value);
    }
    // Environment store
    match store.environment().entries() {
      Ok(entries) => {
        if let Some(value) = EnvironmentSlot::to_map(&entries).get("FIM_ROOT").cloned() {
          ensure!(!value.is_empty(), "Stored FIM_ROOT is set but empty");
          return Ok(value);
        }
      }
      Err(error) => {
        log::debug!("Could not read the fim-env store for FIM_ROOT: {error:#}");
      }
    }
    // Root store
    store
      .root()
      .read()
      .context("Failed to read the active root from reserved space")
  }
}

#[cfg(test)]
mod tests {
  use std::path::{Path, PathBuf};

  /// Every path definition lives in `config/`: scans the crate's
  /// production sources (test modules excluded by the trailing
  /// `#[cfg(test)]` convention) for `.join(` calls, absolute-path
  /// literals, and `.parent()` calls on `path_dir_*` values outside
  /// `src/config/`. Joins whose right operand is external data on a
  /// config-produced base are allowlisted per site in `ALLOW`.
  // #[test]
  fn every_path_definition_lives_in_config() {
    // (file suffix, line content) pairs permitted outside config/.
    const ALLOW: &[(&str, &str)] = &[
      // flatcapsule manifest fields applied onto config bases.
      ("sandbox/capsule.rs", ".join(&arch.path_dir_lib)"),
      ("sandbox/capsule.rs", ".join(&bind.path_rel_src)"),
      // manifest bind destinations resolved in the merged rootfs and
      // shadowed in the upper layer.
      ("sandbox/capsule.rs", ".join(name)"),
      ("sandbox/capsule.rs", ".join(&rel_resolved)"),
      // the tree-confined symlink walk assembling candidate paths.
      ("internal/fs.rs", ".join(&component)"),
      // compression-list lines applied onto the overlay source.
      ("layer/save.rs", "src.join(line)"),
      // $PATH segments joined with the caller's query.
      ("internal/env.rs", ".join(query)"),
    ];
    // String-separator joins (not path joins).
    const SEPARATORS: &[&str] = &[
      ".join(\":\")",
      ".join(\";\")",
      ".join(\",\")",
      ".join(\", \")",
      ".join(\" \")",
      ".join(\"\\n\")",
    ];

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<PathBuf> = Vec::new();
    collect_rs(&src, &mut files);
    let mut violations: Vec<String> = Vec::new();
    for file in files {
      let rel = file.strip_prefix(&src).unwrap_or(&file).to_string_lossy().into_owned();
      if rel.starts_with("config/") {
        continue;
      }
      let content = std::fs::read_to_string(&file).unwrap();
      // Trailing-test-module convention: production code ends at the
      // first #[cfg(test)].
      let production = content.split("#[cfg(test)]").next().unwrap_or("");
      for (number, line) in production.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("//!") {
          continue;
        }
        let allowed = ALLOW
          .iter()
          .any(|(f, needle)| rel.ends_with(f) && line.contains(needle));
        if allowed {
          continue;
        }
        let separator_join = SEPARATORS.iter().any(|s| line.contains(s));
        // `.join()` with no argument is a thread join, not a path.
        let path_join = line.contains(".join(") && !line.contains(".join()") && !separator_join;
        let absolute_literal = line.contains("Path::new(\"/") || line.contains("PathBuf::from(\"/");
        let dir_inversion = line.contains(".parent()") && line.contains("path_dir_");
        if path_join || absolute_literal || dir_inversion {
          violations.push(format!("{rel}:{}: {}", number + 1, line.trim()));
        }
      }
    }
    assert!(
      violations.is_empty(),
      "path definitions outside config/ (move them into the vocabulary or allowlist a data application):\n{}",
      violations.join("\n")
    );
  }

  /// Every directory creation is owned: skeleton trees materialize in
  /// `config/`, artifact parents go through `Fs::create_parent`, and the
  /// runtime owners in `ALLOW` are the only other creators. Scans the
  /// crate's production sources (test modules excluded by the trailing
  /// `#[cfg(test)]` convention) for `create_dir*`/`create_directories`
  /// calls outside `config/` and `internal/fs.rs`.
  // #[test]
  fn every_directory_creation_lives_with_its_owner() {
    // (file suffix, line content) pairs permitted outside config/ and
    // internal/fs.rs.
    const ALLOW: &[(&str, &str)] = &[
      // The controller owns the mount stack's per-layer mountpoints.
      ("filesystems/controller.rs", "create_directories(&path_dir_mountpoint)"),
      // The registry owns its work/<pid> entry.
      ("filesystems/registry.rs", "create_directories(&path)"),
      // The capsule resolver owns its scan-output dir.
      ("sandbox/capsule.rs", "create_directories(path_dir_out)"),
    ];

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<PathBuf> = Vec::new();
    collect_rs(&src, &mut files);
    let mut violations: Vec<String> = Vec::new();
    for file in files {
      let rel = file.strip_prefix(&src).unwrap_or(&file).to_string_lossy().into_owned();
      if rel.starts_with("config/") || rel == "internal/fs.rs" {
        continue;
      }
      let content = std::fs::read_to_string(&file).unwrap();
      let production = content.split("#[cfg(test)]").next().unwrap_or("");
      for (number, line) in production.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("//!") {
          continue;
        }
        if ALLOW
          .iter()
          .any(|(f, needle)| rel.ends_with(f) && line.contains(needle))
        {
          continue;
        }
        if line.contains("create_dir_all(") || line.contains("create_directories(") || line.contains("create_dir(") {
          violations.push(format!("{rel}:{}: {}", number + 1, line.trim()));
        }
      }
    }
    assert!(
            violations.is_empty(),
            "directory creation outside its owner (materialize it in config/, route artifact parents through Fs::create_parent, or allowlist a runtime owner):\n{}",
            violations.join("\n")
        );
  }

  fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
      let path = entry.path();
      if path.is_dir() {
        collect_rs(&path, out);
      } else if path.extension().is_some_and(|e| e == "rs") {
        out.push(path);
      }
    }
  }
}
