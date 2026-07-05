//! Portal daemon payload, passed to a spawned daemon via the
//! `FIM_DAEMON_CFG` environment variable (JSON). Built by
//! [`Portal::daemon`](crate::config::Portal::daemon) — the FIFO topology
//! lives in config.

use crate::config::logs;
use crate::internal::payload::Payload;
use crate::internal::process::Subprocess;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use strum::{Display, EnumString};

/// Which side of the PID-namespace boundary a portal endpoint runs on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Display, EnumString, Serialize, Deserialize)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Mode {
  Host,
  Guest,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Daemon {
  pub mode: Mode,
  pub pid_reference: i32,
  pub path_bin_daemon: PathBuf,
  pub path_fifo_listen: PathBuf,
  pub path_fifo_heartbeat: PathBuf,
}

impl Payload for Daemon {}

impl Daemon {
  /// Spawn the daemon binary detached (double-forked onto init), passing
  /// this payload and the log config via the environment.
  pub fn spawn(&self, logs: &logs::Daemon) -> Result<()> {
    ensure!(self.path_bin_daemon.exists(), "Daemon not found in {}", self.path_bin_daemon.display());
    let mut cmd = std::process::Command::new(&self.path_bin_daemon);
    cmd
      .env("FIM_DAEMON_CFG", self.to_json()?)
      .env("FIM_DAEMON_LOG", logs.to_json()?);
    Subprocess::spawn_detached(&cmd).context("spawn portal daemon")?;
    Ok(())
  }
}
