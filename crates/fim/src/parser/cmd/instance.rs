//! `fim-instance exec <cmd…>` — run a command inside the running instance
//! through the portal.

use crate::config::{FlatImage, Portal};
use crate::filesystems::registry::Instance;
use crate::internal::payload::Payload;
use crate::internal::process::Subprocess;
use crate::parser::interface::CmdInstance;
use crate::parser::tokens::Tokens;
use crate::portal;
use anyhow::{bail, ensure, Context, Result};
use std::process::Command as ProcCommand;

impl CmdInstance {
  /// Grammar: the `exec` op followed by the command tokens to run.
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdInstance> {
    let op = tokens.pop("Missing op for 'fim-instance' (<exec>)")?.to_lowercase();
    let sub = match op.as_str() {
      "exec" => {
        ensure!(!tokens.is_empty(), "Missing 'cmd' argument for 'fim-instance'");
        CmdInstance::Exec(tokens.drain())
      }
      "none" => bail!("Invalid instance operation"),
      other => return Err(Tokens::enum_miss("Invalid instance operation", other)),
    };
    tokens.ensure_empty("fim-instance")?;
    Ok(sub)
  }

  /// Run the command inside the instance bound to this data dir, through
  /// its portal.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let CmdInstance::Exec(args) = self;
    let instance = Instance::current(&fim.paths.dir).context("No instance is running")?;
    let dispatcher = Portal::new(&fim.paths.dir)
      .dispatcher(instance.pid, portal::daemon::Mode::Guest, &fim.logs.dispatcher)
      .context("Failed to prepare portal dispatcher")?;
    let mut command = ProcCommand::new(&fim.paths.bin.path_bin_portal_dispatcher);
    command
      .env("FIM_DISPATCHER_CFG", dispatcher.to_json().context("Failed to prepare portal dispatcher")?)
      .args(&args);
    Subprocess::run(&mut command)
  }
}
