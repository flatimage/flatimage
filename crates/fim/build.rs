//! Emits the build-stamp constants. Every input is required from the
//! environment — deploy/flatimage.py resolves them on the host (git tags,
//! wall clock, its RESERVED_SIZE constant, the fetched tools/meta JSON) and
//! passes them through docker build args. There are no fallbacks: a missing,
//! empty, or invalid value aborts the build so a bad stamp can never fall
//! through silently.
//!
//! `env!("FIM_FILE_TOOLS"|"FIM_FILE_META")` give paths to JSON embedded with
//! `include_str!`. `consts.rs` (generated, `include!`d by common.rs) holds the
//! real `FIM_VERSION`/`FIM_COMMIT`/`FIM_TIMESTAMP`/`FIM_RESERVED_SIZE` literals.

use anyhow::{ensure, Context, Result};
use std::path::{Path, PathBuf};

/// Accumulates the required-variable reads so one failed run reports every
/// missing name at once instead of one per rerun.
#[derive(Default)]
struct Env {
  missing: Vec<&'static str>,
}

impl Env {
  /// Reads a required variable and registers its invalidation rule; an
  /// unset or empty variable is recorded as missing and yields "".
  ///
  /// `cargo:rerun-if-env-changed` makes Cargo record the variable's value
  /// (unset is a recorded state too) in the fingerprint metadata under
  /// target/ when this script runs; on the next build the script re-runs
  /// only when the current value differs, otherwise its saved output is
  /// replayed. Emitting any rerun-if-* directive replaces Cargo's default
  /// "re-run when any package file changes" rule, so a variable read
  /// without this registration would silently stop invalidating the
  /// cache — pairing read and registration here makes that impossible.
  fn required(&mut self, name: &'static str) -> String {
    println!("cargo:rerun-if-env-changed={name}");
    match std::env::var(name) {
      Ok(value) if !value.is_empty() => value,
      _ => {
        self.missing.push(name);
        String::new()
      }
    }
  }

  /// Ok when every read succeeded, else one error listing all missing names.
  fn finish(self) -> Result<()> {
    ensure!(
            self.missing.is_empty(),
            "missing build environment: {} — deploy/flatimage.py provides these; a direct cargo invocation must set them explicitly",
            self.missing.join(", ")
        );
    Ok(())
  }
}

fn main() -> Result<()> {
  // Scout environment variables
  let mut env = Env::default();
  let version = env.required("FIM_VERSION");
  let commit = env.required("FIM_COMMIT");
  let timestamp = env.required("FIM_TIMESTAMP");
  let reserved_size_raw = env.required("FIM_RESERVED_SIZE");
  let tools = env.required("FIM_FILE_TOOLS");
  let meta = env.required("FIM_FILE_META");
  env.finish()?;

  // Make sure the size is an unsigned integer value
  let reserved_size: u64 = reserved_size_raw
    .parse()
    .with_context(|| format!("FIM_RESERVED_SIZE must be a byte count, got {reserved_size_raw:?}"))?;

  // Make sure tools and meta info json files exist
  for (name, path) in [("FIM_FILE_TOOLS", &tools), ("FIM_FILE_META", &meta)] {
    ensure!(Path::new(path).is_file(), "{name} does not point to a file: {path:?}");
  }

  // rustc-env sets the variable for the rustc process that compiles this
  // crate (only this crate — the bin crates receive the data through the
  // compiled library). rustc reads it back through the compile-time `env!`
  // macro: relocate.rs and parser/cmd/version.rs embed the files' contents
  // with `include_str!(env!(...))`, so the shipped binary carries the
  // resolved JSON text.
  println!("cargo:rustc-env=FIM_FILE_TOOLS={tools}");
  println!("cargo:rustc-env=FIM_FILE_META={meta}");

  let out_dir = PathBuf::from(std::env::var("OUT_DIR").context("OUT_DIR is not set")?);
  let consts = format!(
    "pub const FIM_VERSION: &str = {version:?};\n\
         pub const FIM_COMMIT: &str = {commit:?};\n\
         pub const FIM_TIMESTAMP: &str = {timestamp:?};\n\
         pub const FIM_RESERVED_SIZE: u64 = {reserved_size};\n"
  );
  std::fs::write(out_dir.join("consts.rs"), consts).context("failed to write consts.rs")?;
  Ok(())
}
