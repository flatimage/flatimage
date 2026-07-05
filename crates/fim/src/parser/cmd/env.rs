//! `fim-env <add|del|set|list|clear>` — the environment slot (KEY=VALUE
//! entries applied inside the sandbox).

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdEnv;
use crate::parser::tokens::Tokens;
use crate::reserved::Store;
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

impl CmdEnv {
  /// Grammar: one op token, then raw KEY=VALUE tokens (add/del/set), a
  /// format flag (list), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdEnv> {
    let op = tokens
      .pop("Missing op for 'fim-env' (add,del,list,set,clear)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "set" => CmdEnv::Set(tokens.collect_raw(&op).context("Failed to process variables")?),
      "add" => CmdEnv::Add(tokens.collect_raw(&op).context("Failed to process variables")?),
      "del" => CmdEnv::Del(tokens.collect_raw(&op).context("Failed to process variables")?),
      "list" => {
        let (format, pos) = tokens.format()?;
        anyhow::ensure!(pos.is_empty(), "Trailing arguments for fim-env list: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdEnv::List { format }
      }
      "clear" => CmdEnv::Clear,
      "none" => bail!("Invalid operation for environment"),
      other => return Err(Tokens::enum_miss("Invalid env operation", other)),
    };
    tokens.ensure_empty("fim-env")?;
    Ok(sub)
  }

  /// Apply the verb to the environment slot; `list` renders through
  /// `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    let slot = store.environment();
    match self {
      CmdEnv::Add(v) => slot.add(&v).context("Failed to add variables")?,
      CmdEnv::Del(v) => slot.del(&v).context("Failed to delete variables")?,
      CmdEnv::Set(v) => slot.set(&v).context("Failed to set variables")?,
      CmdEnv::Clear => slot.set(&[] as &[String]).context("Failed to clear variables")?,
      CmdEnv::List { format } => {
        // A variable's name is data, so it's a record field, not a key.
        // Entries come sorted by name.
        let records: Vec<Value> = slot
          .entries()
          .context("Failed to list variables")?
          .into_iter()
          .filter_map(|entry| {
            entry
              .split_once('=')
              .map(|(name, value)| json!({ "name": name, "value": value }))
          })
          .collect();
        Report::show("env.list", &json!(records), format)?;
      }
    }
    Ok(0)
  }
}
