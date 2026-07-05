//! `fim-boot <set|show|clear>` — the boot slot (program + args run on bare
//! invocation).

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdBoot;
use crate::parser::tokens::Tokens;
use crate::reserved::boot::Boot;
use crate::reserved::Store;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Map, Value};

impl CmdBoot {
  /// Grammar: one op token, then a program plus its raw args (set), a
  /// format flag (show), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdBoot> {
    let op = tokens
      .pop("Missing op for 'fim-boot' (<set|show|clear>)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "set" => {
        let program = tokens.pop("Missing program for 'set' operation")?;
        CmdBoot::Set {
          program,
          args: tokens.drain(),
        }
      }
      "show" => {
        let (format, pos) = tokens.format()?;
        ensure!(pos.is_empty(), "Trailing arguments for fim-boot show: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdBoot::Show { format }
      }
      "clear" => CmdBoot::Clear,
      "none" => bail!("Invalid boot operation"),
      other => return Err(Tokens::enum_miss("Invalid boot operation", other)),
    };
    tokens.ensure_empty("fim-boot")?;
    Ok(sub)
  }

  /// Apply the verb to the boot slot; `show` renders through `Report`
  /// (an empty program shows the `bash` default).
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    let slot = store.boot();
    match self {
      CmdBoot::Clear => slot
        .write(&Boot::default())
        .context("Failed to clear boot configuration")?,
      CmdBoot::Set { program, args } => slot
        .write(&Boot { program, args })
        .context("Failed to set boot configuration")?,
      CmdBoot::Show { format } => {
        let mut b = slot.read().context("Failed to read boot configuration")?;
        if b.program.is_empty() {
          b.program = "bash".to_string();
        }
        let mut obj = Map::new();
        obj.insert("program".into(), Value::String(b.program));
        if !b.args.is_empty() {
          obj.insert("args".into(), json!(b.args));
        }
        Report::show("boot.show", &Value::Object(obj), format)?;
      }
    }
    Ok(0)
  }
}
