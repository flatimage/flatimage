//! The fim-sandbox command

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdSandbox;
use crate::parser::tokens::Tokens;
use crate::reserved::sandbox::Sandbox;
use crate::reserved::Store;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::str::FromStr;

impl CmdSandbox {
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdSandbox> {
    let op = tokens
      .pop("Missing op for 'fim-sandbox' (<clear|set|show>)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "clear" => CmdSandbox::Clear,
      "set" => {
        let val = tokens.pop("Missing argument for 'set'")?;
        let sandbox = Sandbox::from_str(&val).map_err(|_| Tokens::enum_miss("Invalid sandbox mode", &val))?;
        CmdSandbox::Set(sandbox)
      }
      "show" => {
        let (format, pos) = tokens.format()?;
        ensure!(pos.is_empty(), "Trailing arguments for fim-sandbox show: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdSandbox::Show { format }
      }
      other => return Err(Tokens::enum_miss("Invalid sandbox operation", other)),
    };
    tokens.ensure_empty("fim-sandbox")?;
    Ok(sub)
  }

  /// Apply the verb to the sandbox slot
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    match self {
      CmdSandbox::Clear => store
        .sandbox()
        .write(Sandbox::Bwrap)
        .context("Failed to clear sandbox mode")?,
      CmdSandbox::Set(sandbox) => store.sandbox().write(sandbox).context("Failed to set sandbox mode")?,
      CmdSandbox::Show { format } => {
        let stored = store.sandbox().read()?;
        let value = match stored {
          Some(sandbox) => Value::String(sandbox.to_string()),
          None => Value::Null,
        };
        Report::show("sandbox.show", &value, format)?;
      }
    }
    Ok(0)
  }
}
