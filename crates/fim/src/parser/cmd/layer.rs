//! `fim-layer <overlay save | stack add|list>` — management of the image's
//! layer stack.

use crate::config::FlatImage;
use crate::internal::report::Report;
use crate::layer::frames::Frames;
use crate::layer::save::Save;
use crate::parser::flags::{Flags, Spec};
use crate::parser::interface::CmdLayer;
use crate::parser::tokens::Tokens;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::path::PathBuf;

impl CmdLayer {
  /// Grammar: the sub-resource (`overlay`/`stack`), its verb, and the
  /// verb's flags/positionals.
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdLayer> {
    let sub = tokens
      .pop("Missing sub-resource for 'fim-layer' (overlay,stack)")?
      .to_lowercase();
    let cmd = match sub.as_str() {
      "overlay" => {
        let verb = tokens
          .pop("Missing verb for 'fim-layer overlay' (save)")?
          .to_lowercase();
        match verb.as_str() {
          "save" => {
            let rest = tokens.slice();
            let flags = Flags::parse(&rest, &[Spec::string("--from"), Spec::string("--to")])
              .context("Failed to parse flags for 'fim-layer overlay save'")?;
            let pos = flags.positionals().to_vec();
            ensure!(
              pos.is_empty(),
              "Trailing positional arguments for 'fim-layer overlay save': {}",
              Tokens::fmt(&pos)
            );
            let path_from = match flags.has("--from") {
              true => Some(PathBuf::from(flags.value("--from")?)),
              false => None,
            };
            let path_to = match flags.has("--to") {
              true => Some(PathBuf::from(flags.value("--to")?)),
              false => None,
            };
            tokens.clear();
            CmdLayer::OverlaySave { path_from, path_to }
          }
          "none" => bail!("Invalid fim-layer overlay verb"),
          other => return Err(Tokens::enum_miss("Invalid fim-layer overlay verb", other)),
        }
      }
      "stack" => {
        let verb = tokens
          .pop("Missing verb for 'fim-layer stack' (add,list)")?
          .to_lowercase();
        match verb.as_str() {
          "add" => {
            let path = PathBuf::from(tokens.pop("Missing path for 'stack add' (/path/to/file.layer)")?);
            CmdLayer::StackAdd { path }
          }
          "list" => {
            let (format, pos) = tokens.format()?;
            ensure!(pos.is_empty(), "Trailing arguments for fim-layer stack list: {}", Tokens::fmt(&pos));
            tokens.clear();
            CmdLayer::StackList { format }
          }
          "none" => bail!("Invalid fim-layer stack verb"),
          other => return Err(Tokens::enum_miss("Invalid fim-layer stack verb", other)),
        }
      }
      "none" => bail!("Invalid fim-layer sub-resource"),
      other => return Err(Tokens::enum_miss("Invalid fim-layer sub-resource", other)),
    };
    tokens.ensure_empty("fim-layer")?;
    Ok(cmd)
  }

  /// Save the overlay upper as a layer, or append/list the appended stack
  /// through `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    match self {
      CmdLayer::OverlaySave { path_from, path_to } => {
        Save::new(fim)
          .run(path_from.as_deref(), path_to.as_deref())
          .context("Failed to save overlay")?;
      }
      CmdLayer::StackAdd { path } => {
        Frames::append(&fim.paths.bin.path_bin_self, &path).context("Failed to add layer")?;
        log::debug!("Included novel layer from file '{}'", path.display());
      }
      CmdLayer::StackList { format } => {
        let records: Vec<Value> = fim
          .config
          .fuse
          .layers
          .as_slice()
          .iter()
          .enumerate()
          .map(|(i, l)| {
            json!({
                "index": i,
                "offset": l.offset,
                "size": l.size,
                "path": l.path.to_string_lossy(),
            })
          })
          .collect();
        Report::show("layer.stack.list", &json!(records), format)?;
      }
    }
    Ok(0)
  }
}
