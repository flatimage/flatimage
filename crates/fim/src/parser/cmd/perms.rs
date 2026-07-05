//! `fim-perms <add|del|set|list|clear>` — the permissions bitfield.

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdPerms;
use crate::parser::tokens::Tokens;
use crate::reserved::Store;
use anyhow::{bail, Context, Result};
use serde_json::json;

impl CmdPerms {
  /// Grammar: one op token, then permission tokens (add/del/set), a
  /// format flag (list), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdPerms> {
    let op = tokens
      .pop("Missing op for fim-perms (add,del,list,set,clear)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "set" => CmdPerms::Set(
        tokens
          .collect_enum(&op, "Invalid permission", None)
          .context("Failed to process permissions")?,
      ),
      "add" => CmdPerms::Add(
        tokens
          .collect_enum(&op, "Invalid permission", None)
          .context("Failed to process permissions")?,
      ),
      "del" => CmdPerms::Del(
        tokens
          .collect_enum(&op, "Invalid permission", None)
          .context("Failed to process permissions")?,
      ),
      "list" => {
        let (format, pos) = tokens.format()?;
        anyhow::ensure!(pos.is_empty(), "Trailing arguments for fim-perms list: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdPerms::List { format }
      }
      "clear" => CmdPerms::Clear,
      "none" => bail!("Invalid operation for permissions"),
      other => return Err(Tokens::enum_miss("Invalid perms operation", other)),
    };
    tokens.ensure_empty("fim-perms")?;
    Ok(sub)
  }

  /// Apply the verb to the permissions bitfield; `list` renders through
  /// `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let field = Store::new(&fim.paths.bin.path_bin_self).permissions();
    match self {
      CmdPerms::Add(p) => field.add(&p).context("Failed to add permissions")?,
      CmdPerms::Del(p) => field.del(&p).context("Failed to delete permissions")?,
      CmdPerms::Set(p) => field.set(&p).context("Failed to set permissions")?,
      CmdPerms::Clear => field.set_all(false).context("Failed to clear permissions")?,
      CmdPerms::List { format } => {
        // "stringfy" is the exact user-visible error text, typo included.
        let values: Vec<String> = field
          .to_strings()
          .context("Failed to stringfy permissions")?
          .into_iter()
          .collect();
        Report::show("perms.list", &json!(values), format)?;
      }
    }
    Ok(0)
  }
}
