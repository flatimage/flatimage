//! `fim-bind <add|del|set|list|clear>` — the custom bindings store
//! (host↔sandbox bind mounts applied at launch).

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdBind;
use crate::parser::tokens::Tokens;
use crate::reserved::bindings::Bind;
use crate::reserved::Store;
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde_json::{json, Value};

impl CmdBind {
  /// Grammar: one op token, then `<src>:<dst>:<mode>` bindings (add/set),
  /// an index (del), a format flag (list), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdBind> {
    let op = tokens
      .pop("Missing op for 'fim-bind' command (add,clear,del,list,set)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "add" => {
        ensure!(!tokens.is_empty(), "'add' requires at least one binding (<src>:<dst>:<mode>)");
        CmdBind::Add(
          tokens
            .drain()
            .iter()
            .map(|t| Bind::parse(t))
            .collect::<Result<Vec<_>>>()?,
        )
      }
      "set" => {
        ensure!(!tokens.is_empty(), "'set' requires at least one binding (<src>:<dst>:<mode>)");
        CmdBind::Set(
          tokens
            .drain()
            .iter()
            .map(|t| Bind::parse(t))
            .collect::<Result<Vec<_>>>()?,
        )
      }
      "clear" => {
        ensure!(tokens.is_empty(), "'clear' command takes no arguments");
        CmdBind::Clear
      }
      "del" => {
        let idx = tokens.pop("Incorrect number of arguments for 'del' (<index>)")?;
        ensure!(idx.chars().all(|c| c.is_ascii_digit()), "Index argument for 'del' is not a number");
        let index = idx.parse().map_err(|_| anyhow!("Invalid index"))?;
        ensure!(tokens.is_empty(), "Incorrect number of arguments for 'del' (<index>)");
        CmdBind::Del(index)
      }
      "list" => {
        let (format, pos) = tokens.format()?;
        ensure!(pos.is_empty(), "Trailing arguments for fim-bind list: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdBind::List { format }
      }
      "none" => bail!("Invalid operation for bind"),
      other => return Err(Tokens::enum_miss("Invalid bind operation", other)),
    };
    Ok(sub)
  }

  /// Apply the verb to the bindings store; `list` renders through
  /// `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    let slot = store.bindings();
    match self {
      CmdBind::Add(b) => {
        for bind in b {
          slot.add(bind).context("Failed to add binding")?;
        }
      }
      CmdBind::Set(b) => {
        slot.clear().context("Failed to clear bindings")?;
        for bind in b {
          slot.add(bind).context("Failed to add binding")?;
        }
      }
      CmdBind::Clear => slot.clear().context("Failed to clear bindings")?,
      CmdBind::Del(i) => slot.del(i).context("Failed to delete binding")?,
      CmdBind::List { format } => {
        let records: Vec<Value> = slot
          .read()
          .context("Failed to list bindings")?
          .into_iter()
          .map(|b| {
            json!({
                "src": b.src.to_string_lossy(),
                "dst": b.dst.to_string_lossy(),
                "type": b.kind.to_string(),
            })
          })
          .collect();
        Report::show("bind.list", &json!(records), format)?;
      }
    }
    Ok(0)
  }
}
