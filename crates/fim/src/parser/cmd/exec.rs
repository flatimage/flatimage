//! `fim-exec [--uid N] [--gid N] [--] <program> [args…]` — sandbox launch
//! of an explicit program.

use crate::config::FlatImage;
use crate::parser::flags::{Flags, Spec};
use crate::parser::interface::CmdExec;
use crate::parser::tokens::Tokens;
use crate::sandbox::Launch;
use anyhow::{anyhow, ensure, Result};
use std::path::PathBuf;

impl CmdExec {
  /// Grammar: optional `--uid`/`--gid` flags, then the program and its
  /// args as positionals.
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdExec> {
    let rest = tokens.slice();
    let flags = Flags::parse(&rest, &[Spec::string("--uid"), Spec::string("--gid")])?;
    let positionals = flags.positionals();
    ensure!(!positionals.is_empty(), "Incorrect number of arguments for fim-exec");
    let program = positionals[0].clone();
    let exec_args = positionals[1..].to_vec();
    let uid = match flags.has("--uid") {
      true => Some(
        flags
          .value("--uid")?
          .parse::<u32>()
          .map_err(|_| anyhow!("Invalid UID value"))?,
      ),
      false => None,
    };
    let gid = match flags.has("--gid") {
      true => Some(
        flags
          .value("--gid")?
          .parse::<u32>()
          .map_err(|_| anyhow!("Invalid GID value"))?,
      ),
      false => None,
    };
    tokens.clear();
    Ok(CmdExec {
      uid,
      gid,
      program,
      args: exec_args,
    })
  }

  /// Launch the sandbox on the requested program. Takes `&mut FlatImage`:
  /// the launch lifecycle may mutate the fuse configuration (casefold and
  /// bwrap SYS_mount fallbacks switch the overlay backend).
  pub fn run(self, fim: &mut FlatImage) -> Result<i32> {
    let program = PathBuf::from(&self.program);
    Launch::new(fim, self.uid, self.gid).start(&program, &self.args)
  }
}
