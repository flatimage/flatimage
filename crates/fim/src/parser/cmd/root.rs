//! `fim-root <builder|system>` — the flatroot builder passthrough (with the
//! merged-view mount and root auto-selection) and multi-root management.

use crate::config::FlatImage;
use crate::filesystems::controller::Controller;
use crate::filesystems::registry::{Registration, Registry};
use crate::filesystems::roots::Roots;
use crate::internal::env::Env;
use crate::internal::process::Subprocess;
use crate::internal::report::Report;
use crate::parser::flags::Flags;
use crate::parser::interface::CmdRoot;
use crate::parser::tokens::Tokens;
use crate::reserved::Store;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command as ProcCommand;

impl CmdRoot {
  /// Grammar: `builder <args…>` (verbatim passthrough) or
  /// `system <list|use|show>`.
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdRoot> {
    let op = tokens
      .pop("Missing subcommand for fim-root (builder,system). See fim-help root")?
      .to_lowercase();
    match op.as_str() {
      "builder" => Ok(CmdRoot::Builder(tokens.drain())),
      "system" => {
        let sys = tokens
          .pop("Missing op for 'fim-root system' (list,use,show)")?
          .to_lowercase();
        match sys.as_str() {
          "list" => {
            let (format, pos) = tokens.format()?;
            ensure!(pos.is_empty(), "Trailing arguments for fim-root system list: {}", Tokens::fmt(&pos));
            tokens.clear();
            Ok(CmdRoot::SystemList { format })
          }
          "use" => {
            ensure!(tokens.len() == 1, "'fim-root system use' takes exactly one argument: <name>");
            Ok(CmdRoot::SystemUse {
              name: tokens.get(0).cloned().unwrap_or_default(),
            })
          }
          "show" => {
            let (format, pos) = tokens.format()?;
            ensure!(pos.is_empty(), "Trailing arguments for fim-root system show: {}", Tokens::fmt(&pos));
            tokens.clear();
            Ok(CmdRoot::SystemShow { format })
          }
          "none" => bail!("Invalid system operation"),
          other => Err(Tokens::enum_miss("Invalid system operation", other)),
        }
      }
      "none" => bail!("Invalid root subcommand"),
      other => Err(Tokens::enum_miss("Invalid root subcommand", other)),
    }
  }

  /// `builder`: run flatroot as a host subprocess against the managed
  /// roots directory (or the merged view when layers exist), then
  /// auto-select the installed root if none is active. `system`:
  /// list/use/show the active root.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    let path_dir_roots = fim.paths.dir.path_dir_host_data_roots.clone();
    ensure!(
      fim.paths.bin.path_bin_flatroot.exists(),
      "Package resolver binary not found at {}",
      fim.paths.bin.path_bin_flatroot.display()
    );

    match self {
      CmdRoot::Builder(args) => {
        // --output/-o would bypass FlatImage's multi-root management; detected
        // before spawn so no network / disk is wasted on a mis-typed command.
        ensure!(
                    !Flags::contains(&args, "--output", Some("-o")),
                    "--output/-o is not supported on fim-root builder. Install targets land under the FlatImage data directory only. Use the package resolver directly if you need a custom output path."
                );
        let name = name_derive(&args);
        // Set FLATROOT_ARG_INSTALL_OUTPUT only when the verb is `install` —
        // other verbs don't write to the roots dir.
        let mut install_output: Option<PathBuf> = None;
        // Holds this process's work/<pid> registry entry for the lifetime of
        // the flatroot subprocess. Declared before `merge` so the explicit
        // drop order at the end tears the controller down (unmount) before
        // the guard removes the work directory.
        let mut registration: Option<Registration> = None;
        // Holds the builder's merged view (layer mounts + writable overlay) for
        // the lifetime of the flatroot subprocess; disengaged when the verb is
        // not `install` or the image carries no layers. Dropped explicitly after
        // flatroot has exited so the RAII unmount runs no earlier.
        let mut merge: Option<Controller> = None;
        if args.iter().any(|a| a == "install") {
          // An install requires the root name
          ensure!(!name.is_empty(), "install requires --from (or FLATROOT_ARG_FROM) to name the target root");
          install_output = Some(fim.paths.dir.path_dir_root(&name));
          if !fim.config.fuse.layers.as_slice().is_empty() {
            // The merge shares the upper directory with sandbox sessions, and an
            // overlay's upper must never be modified out-of-band — take the same
            // single-instance guard a launch takes: register first (mutual
            // exclusion), wait for other live instances, sweep stale entries.
            let registry = Registry::new(&fim.paths.dir);
            registration = Some(registry.register()?);
            registry.wait_idle_env()?;
            registry.sweep();
            // Mount the committed layers plus a writable host-side merge so the
            // resolver sees the roots the image already carries: the install
            // record that makes a repeated install incremental, the origin
            // record that lets it refuse a foreign source, and the base files
            // its post-install phases (ldconfig, maintainer scripts) execute.
            let fuse_builder = fim.config.fuse.for_builder();
            fim.logs.materialize()?;
            merge = Some(
              Controller::new(&fim.logs.filesystems, &fuse_builder, &name)
                .context("Could not assemble the merged view for the install")?,
            );
            // A layer that fails the dwarfs probe mounts nothing; with zero
            // layers in the merge the controller leaves the upper as the only
            // truth, and the install targets it directly, exactly like a
            // layerless image.
            if !fuse_builder.paths_overlay_lower(&name).is_empty() {
              install_output = Some(fuse_builder.path_dir_root_in_mount(&name));
            }
          }
        }
        let env_path = format!(
          "{}:{}",
          fim.paths.dir.path_dir_app_bin.display(),
          Env::get("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into())
        );
        let mut command = ProcCommand::new(&fim.paths.bin.path_bin_flatroot);
        command.args(&args).env("PATH", env_path);
        // A cache directory the caller names wins; the image's own cache
        // applies when the caller names none.
        if Env::get_opt("FLATROOT_CACHE_HOME")?.is_none() {
          command.env("FLATROOT_CACHE_HOME", &fim.paths.dir.path_dir_host_data_flatroot_cache);
        }
        if let Some(out) = &install_output {
          command.env("FLATROOT_ARG_INSTALL_OUTPUT", out);
        }
        // The builder is a passthrough: flatroot's exit code is
        // forwarded unchanged, and its own stderr already carries the
        // failure report.
        let code = Subprocess::run(&mut command)?;
        // Auto-select: if no root is active and an install just succeeded, set
        // it (install_output implies a derived name — refused above otherwise).
        if code == 0
          && install_output.is_some()
          && store.root().read().context("Failed to set default root")?.is_empty()
        {
          store.root().write(&name).context("Failed to set default root")?;
          log::debug!("Set default root to '{}'", name);
        }
        drop(merge);
        drop(registration);
        Ok(code)
      }
      CmdRoot::SystemList { format } => {
        let active = store.root().read().context("Failed to list root systems")?;
        let names = Roots::list(&path_dir_roots, &fim.config.fuse.layers, &fim.paths.bin.path_bin_dwarfsck)
          .context("Failed to list root systems")?;
        let records: Vec<Value> = names
          .iter()
          .map(|n| json!({ "name": n, "active": *n == active }))
          .collect();
        Report::show("root.system.list", &json!(records), format)?;
        Ok(0)
      }
      CmdRoot::SystemUse { name } => {
        let names = Roots::list(&path_dir_roots, &fim.config.fuse.layers, &fim.paths.bin.path_bin_dwarfsck)
          .context("Failed to use root system")?;
        ensure!(names.contains(&name), "Root '{name}' does not exist");
        store.root().write(&name).context("Failed to use root system")?;
        Ok(0)
      }
      CmdRoot::SystemShow { format } => {
        let name = store.root().read().context("Failed to read root system")?;
        // No active root is an absent value: zero Shout lines, JSON null.
        let value = if name.is_empty() { Value::Null } else { json!(name) };
        Report::show("root.system.show", &value, format)?;
        Ok(0)
      }
    }
  }
}

/// Derive the managed-root name (`debian:bookworm@2024-06-15` → `debian-bookworm-2024-06-15`).
/// Empty when no `--from` is given — legitimate for non-install verbs
/// (search/query/remote/release); `run` refuses an install without a
/// derivable name.
fn name_derive(args: &[String]) -> String {
  let from = Flags::find_value(args, "--from", None)
    .or_else(|| std::env::var("FLATROOT_ARG_FROM").ok())
    .unwrap_or_default();
  from.replace([':', '@'], "-")
}
