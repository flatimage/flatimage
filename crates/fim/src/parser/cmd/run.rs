//! Bare invocation (no `fim-*` subcommand) — run the configured boot
//! program (default `bash`, shell-expanded) with its stored args plus the
//! invocation's argv tail.

use crate::config::FlatImage;
use crate::internal::env::Env;
use crate::parser::interface::CmdRun;
use crate::reserved::Store;
use crate::sandbox::Launch;
use anyhow::{Context, Result};
use std::path::PathBuf;

impl CmdRun {
  /// Launch the sandbox on the boot program. Takes `&mut FlatImage`: the
  /// launch lifecycle may mutate the fuse configuration (casefold and
  /// bwrap SYS_mount fallbacks switch the overlay backend).
  pub fn run(self, fim: &mut FlatImage) -> Result<i32> {
    let boot = Store::new(&fim.paths.bin.path_bin_self)
      .boot()
      .read()
      .context("Failed to read boot configuration")?;
    let program = if boot.program.is_empty() {
      PathBuf::from("bash")
    } else {
      PathBuf::from(Env::expand(&boot.program).unwrap_or(boot.program))
    };
    let mut args = boot.args;
    args.extend_from_slice(&self.args);
    Launch::new(fim, None, None).start(&program, &args)
  }
}
