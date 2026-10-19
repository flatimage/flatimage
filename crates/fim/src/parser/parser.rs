//! Turns argv into a [`Command`]: command-name resolution and the dispatch
//! into each command's own `parse` (living beside its `run` in `cmd/`). Four
//! grammar families: collection (add/del/set/list/clear), item
//! (set/show/clear), sub-command (noun + verb), and ad-hoc. Op/noun/verb
//! tokens are case-insensitive; `all`/`none` parse as flag-enum sentinels and
//! are validated by the reserved-space `Field` — except for options,
//! capsules, and integrations, where the parser pre-rejects `none` itself.
//! Unknown verbs and flags are rejected; leftover positionals are rejected in
//! two tiers: a per-verb check on the read verbs and a final catch-all per
//! command, both formatting the tokens as `['tok',]`.

use super::cmd::help::Help;
use super::interface::*;
use super::tokens::Tokens;
use anyhow::{bail, Context, Result};
use std::str::FromStr;
use strum::{Display, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Display, EnumString)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
enum FimCommand {
  Exec,
  Root,
  Perms,
  Env,
  Desktop,
  Layer,
  Bind,
  Options,
  Capsule,
  Boot,
  Instance,
  Overlay,
  Sandbox,
  Unshare,
  Version,
  Help,
}

impl Command {
  /// Parse the full process argv into a command.
  pub fn parse(argv: &[String]) -> Result<Command> {
    Self::parse_argv(argv).context("Could not parse arguments")
  }

  fn parse_argv(argv: &[String]) -> Result<Command> {
    if argv.len() < 2 || !argv[1].starts_with("fim-") {
      return Ok(Command::Run(CmdRun {
        args: argv[1..].to_vec(),
      }));
    }
    let raw_cmd = &argv[1][4..];
    // The literal `none` is a reserved sentinel, not a command: `fim-none`
    // reports `Unknown command`, while other unknown names fail with
    // `Invalid fim command` at enum parse.
    if raw_cmd.eq_ignore_ascii_case("none") {
      bail!("Unknown command");
    }
    let cmd = FimCommand::from_str(raw_cmd).map_err(|_| Tokens::enum_miss("Invalid fim command", raw_cmd))?;
    let mut tokens = Tokens::new(&argv[2..]);

    match cmd {
      FimCommand::Exec => Ok(Command::Exec(CmdExec::parse(&mut tokens)?)),
      FimCommand::Root => Ok(Command::Root(CmdRoot::parse(&mut tokens)?)),
      FimCommand::Perms => Ok(Command::Perms(CmdPerms::parse(&mut tokens)?)),
      FimCommand::Env => Ok(Command::Env(CmdEnv::parse(&mut tokens)?)),
      FimCommand::Desktop => Ok(Command::Desktop(CmdDesktop::parse(&mut tokens)?)),
      FimCommand::Layer => Ok(Command::Layer(CmdLayer::parse(&mut tokens)?)),
      FimCommand::Bind => Ok(Command::Bind(CmdBind::parse(&mut tokens)?)),
      FimCommand::Options => Ok(Command::Options(CmdOptions::parse(&mut tokens)?)),
      FimCommand::Capsule => Ok(Command::Capsule(CmdCapsule::parse(&mut tokens)?)),
      FimCommand::Boot => Ok(Command::Boot(CmdBoot::parse(&mut tokens)?)),
      FimCommand::Instance => Ok(Command::Instance(CmdInstance::parse(&mut tokens)?)),
      FimCommand::Overlay => Ok(Command::Overlay(CmdOverlay::parse(&mut tokens)?)),
      FimCommand::Sandbox => Ok(Command::Sandbox(CmdSandbox::parse(&mut tokens)?)),
      FimCommand::Unshare => Ok(Command::Unshare(CmdUnshare::parse(&mut tokens)?)),
      FimCommand::Version => Ok(Command::Version(CmdVersion::parse(&mut tokens)?)),
      FimCommand::Help => {
        let topic = match tokens.pop("") {
          Ok(t) => t,
          Err(_) => {
            eprintln!("{}", Help::usage());
            bail!("Missing topic for fim-help");
          }
        };
        match Help::topic(&topic) {
          Some(text) => {
            print!("{text}");
            Ok(Command::Exit)
          }
          None => bail!("Invalid argument for help command: {topic}"),
        }
      }
    }
  }
}
