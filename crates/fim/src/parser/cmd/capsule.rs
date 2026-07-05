//! `fim-capsule <add|del|set|list|clear>` — the host-capsules bitfield.

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdCapsule;
use crate::parser::tokens::Tokens;
use crate::reserved::Store;
use anyhow::{bail, Context, Result};
use serde_json::json;

impl CmdCapsule {
  /// Grammar: one op token, then capsule tokens (add/del/set) with the
  /// `none` token pre-rejected, a format flag (list), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdCapsule> {
    const NONE_ITEM: &str = "Invalid capsule: 'none' is not a valid item";
    let op = tokens
      .pop("Missing op for fim-capsule (add,del,list,set,clear)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "set" => CmdCapsule::Set(
        tokens
          .collect_enum(&op, "Invalid capsule", Some(NONE_ITEM))
          .context("Failed to process capsules")?,
      ),
      "add" => CmdCapsule::Add(
        tokens
          .collect_enum(&op, "Invalid capsule", Some(NONE_ITEM))
          .context("Failed to process capsules")?,
      ),
      "del" => CmdCapsule::Del(
        tokens
          .collect_enum(&op, "Invalid capsule", Some(NONE_ITEM))
          .context("Failed to process capsules")?,
      ),
      "list" => {
        let (format, pos) = tokens.format()?;
        anyhow::ensure!(pos.is_empty(), "Trailing arguments for fim-capsule list: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdCapsule::List { format }
      }
      "clear" => CmdCapsule::Clear,
      "none" => bail!("Invalid operation for capsule"),
      other => return Err(Tokens::enum_miss("Invalid capsule operation", other)),
    };
    tokens.ensure_empty("fim-capsule")?;
    Ok(sub)
  }

  /// Apply the verb to the capsules bitfield; `list` renders through
  /// `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let field = Store::new(&fim.paths.bin.path_bin_self).capsules();
    match self {
      CmdCapsule::Add(c) => field.add(&c).context("Failed to add capsules")?,
      CmdCapsule::Del(c) => field.del(&c).context("Failed to delete capsules")?,
      CmdCapsule::Set(c) => field.set(&c).context("Failed to set capsules")?,
      CmdCapsule::Clear => field.set_all(false).context("Failed to clear capsules")?,
      CmdCapsule::List { format } => {
        let values: Vec<String> = field
          .to_strings()
          .context("Failed to list capsules")?
          .into_iter()
          .collect();
        Report::show("capsule.list", &json!(values), format)?;
      }
    }
    Ok(0)
  }
}
