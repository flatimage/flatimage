//! `fim-overlay <set|show|clear>` — the persisted overlay backend choice.

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::parser::interface::CmdOverlay;
use crate::parser::tokens::Tokens;
use crate::reserved::overlay::OverlayType;
use crate::reserved::Store;
use anyhow::{bail, ensure, Context, Result};
use serde_json::json;
use std::str::FromStr;

impl CmdOverlay {
  /// Grammar: one op token, then a backend name (set), a format flag
  /// (show), or nothing (clear).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdOverlay> {
    let op = tokens
      .pop("Missing op for 'fim-overlay' (<clear|set|show>)")?
      .to_lowercase();
    let sub = match op.as_str() {
      "clear" => CmdOverlay::Clear,
      "set" => {
        let val = tokens.pop("Missing argument for 'set'")?;
        let overlay = OverlayType::from_str(&val).map_err(|_| Tokens::enum_miss("Invalid overlay type", &val))?;
        CmdOverlay::Set(overlay)
      }
      "show" => {
        let (format, pos) = tokens.format()?;
        ensure!(pos.is_empty(), "Trailing arguments for fim-overlay show: {}", Tokens::fmt(&pos));
        tokens.clear();
        CmdOverlay::Show { format }
      }
      "none" => bail!("Invalid operation for fim-overlay"),
      other => return Err(Tokens::enum_miss("Invalid overlay operation", other)),
    };
    tokens.ensure_empty("fim-overlay")?;
    Ok(sub)
  }

  /// Apply the verb to the overlay slot; `show` reports the type this
  /// session resolved — a set `FIM_OVERLAY` takes precedence over the
  /// slot.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    match self {
      CmdOverlay::Clear => store
        .overlay()
        .write(OverlayType::Builtin)
        .context("Failed to clear overlay backend")?,
      CmdOverlay::Set(t) => store.overlay().write(t).context("Failed to set overlay backend")?,
      CmdOverlay::Show { format } => {
        let ty = fim.config.fuse.overlay_type.to_string();
        Report::show("overlay.show", &json!(ty), format)?;
      }
    }
    Ok(0)
  }
}
