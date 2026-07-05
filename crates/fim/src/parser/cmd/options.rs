//! `fim-options <add|del|set|list|clear>` — the runtime-options bitfield.

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdOptions;
use crate::parser::tokens::Tokens;
use crate::reserved::Store;
use anyhow::{bail, Context, Result};
use serde_json::json;

impl CmdOptions {
  /// Grammar: one op token, then option tokens (add/del/set) with the
  /// `none` token pre-rejected, a format flag (list), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdOptions> {
    const NONE_ITEM: &str = "Invalid option: 'none' is not a valid item";
    let op = tokens
      .pop("Missing op for fim-options (add,del,list,set,clear)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "set" => CmdOptions::Set(
        tokens
          .collect_enum(&op, "Invalid option", Some(NONE_ITEM))
          .context("Failed to process options")?,
      ),
      "add" => CmdOptions::Add(
        tokens
          .collect_enum(&op, "Invalid option", Some(NONE_ITEM))
          .context("Failed to process options")?,
      ),
      "del" => CmdOptions::Del(
        tokens
          .collect_enum(&op, "Invalid option", Some(NONE_ITEM))
          .context("Failed to process options")?,
      ),
      "list" => {
        let (format, pos) = tokens.format()?;
        anyhow::ensure!(pos.is_empty(), "Trailing arguments for fim-options list: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdOptions::List { format }
      }
      "clear" => CmdOptions::Clear,
      "none" => bail!("Invalid operation for options"),
      other => return Err(Tokens::enum_miss("Invalid options operation", other)),
    };
    tokens.ensure_empty("fim-options")?;
    Ok(sub)
  }

  /// Apply the verb to the options bitfield; `list` renders through
  /// `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let field = Store::new(&fim.paths.bin.path_bin_self).options();
    match self {
      CmdOptions::Add(o) => field.add(&o).context("Failed to add options")?,
      CmdOptions::Del(o) => field.del(&o).context("Failed to delete options")?,
      CmdOptions::Set(o) => field.set(&o).context("Failed to set options")?,
      CmdOptions::Clear => field.set_all(false).context("Failed to clear options")?,
      CmdOptions::List { format } => {
        let values: Vec<String> = field
          .to_strings()
          .context("Failed to list options")?
          .into_iter()
          .collect();
        Report::show("options.list", &json!(values), format)?;
      }
    }
    Ok(0)
  }
}
