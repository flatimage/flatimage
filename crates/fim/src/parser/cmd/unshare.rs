//! `fim-unshare <add|del|set|list|clear>` — the namespace-unshare bitfield.

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdUnshare;
use crate::parser::tokens::Tokens;
use crate::reserved::Store;
use anyhow::{bail, Context, Result};
use serde_json::json;

impl CmdUnshare {
  /// Grammar: one op token, then unshare tokens (add/del/set), a format
  /// flag (list), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdUnshare> {
    let op = tokens
      .pop("Missing op for fim-unshare (add,clear,del,list,set)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "set" => CmdUnshare::Set(
        tokens
          .collect_enum(&op, "Invalid unshare option", None)
          .context("Failed to process unshare options")?,
      ),
      "add" => CmdUnshare::Add(
        tokens
          .collect_enum(&op, "Invalid unshare option", None)
          .context("Failed to process unshare options")?,
      ),
      "del" => CmdUnshare::Del(
        tokens
          .collect_enum(&op, "Invalid unshare option", None)
          .context("Failed to process unshare options")?,
      ),
      "list" => {
        let (format, pos) = tokens.format()?;
        anyhow::ensure!(pos.is_empty(), "Trailing arguments for fim-unshare list: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdUnshare::List { format }
      }
      "clear" => CmdUnshare::Clear,
      "none" => bail!("Invalid operation for unshare"),
      other => return Err(Tokens::enum_miss("Invalid unshare operation", other)),
    };
    tokens.ensure_empty("fim-unshare")?;
    Ok(sub)
  }

  /// Apply the verb to the unshare bitfield; `list` renders through
  /// `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let field = Store::new(&fim.paths.bin.path_bin_self).unshare();
    match self {
      CmdUnshare::Add(u) => field.add(&u).context("Failed to add unshare options")?,
      CmdUnshare::Del(u) => field.del(&u).context("Failed to delete unshare options")?,
      CmdUnshare::Set(u) => field.set(&u).context("Failed to set unshare options")?,
      CmdUnshare::Clear => field.clear().context("Failed to clear unshare options")?,
      CmdUnshare::List { format } => {
        let values: Vec<String> = field
          .to_strings()
          .context("Failed to list unshare options")?
          .into_iter()
          .collect();
        Report::show("unshare.list", &json!(values), format)?;
      }
    }
    Ok(0)
  }
}
