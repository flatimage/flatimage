//! Command execution: cross-command policy (a configured root is required to
//! enter the container) and the dispatch of each parsed command to its own
//! `run` in `cmd/`.

use super::interface::Command;
use crate::config::FlatImage;
use crate::reserved::Store;
use anyhow::Result;

/// Printed when a container-entering command runs with no configured root.
const MSG_NO_ROOT: &str = "No root system configured.
Initialize one with:
  fim-root builder --from debian:bookworm install bash
  fim-root builder --from alpine:v3.21 install busybox
  fim-root builder --from fedora:42 install bash

List all supported distributions with: fim-root builder remote list

Then manage roots with:
  fim-root system list
  fim-root system use <name>";

impl Command {
  /// Apply the cross-command policy and run the command; returns the exit
  /// code.
  pub fn run(self, fim: &mut FlatImage) -> Result<i32> {
    // Commands that enter the container require a configured root.
    if matches!(self, Command::Exec(_) | Command::Run(_) | Command::Instance(_))
      && Store::new(&fim.paths.bin.path_bin_self).root().read()?.is_empty()
    {
      eprintln!("{MSG_NO_ROOT}");
      return Ok(1);
    }

    match self {
      Command::Root(cmd) => cmd.run(fim),
      Command::Exec(cmd) => cmd.run(fim),
      Command::Perms(cmd) => cmd.run(fim),
      Command::Env(cmd) => cmd.run(fim),
      Command::Desktop(cmd) => cmd.run(fim),
      Command::Layer(cmd) => cmd.run(fim),
      Command::Bind(cmd) => cmd.run(fim),
      Command::Options(cmd) => cmd.run(fim),
      Command::Capsule(cmd) => cmd.run(fim),
      Command::Boot(cmd) => cmd.run(fim),
      Command::Instance(cmd) => cmd.run(fim),
      Command::Overlay(cmd) => cmd.run(fim),
      Command::Sandbox(cmd) => cmd.run(fim),
      Command::Unshare(cmd) => cmd.run(fim),
      Command::Version(cmd) => cmd.run(),
      Command::Run(cmd) => cmd.run(fim),
      Command::Exit => Ok(0),
    }
  }
}
