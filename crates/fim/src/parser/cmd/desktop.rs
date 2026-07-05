//! `fim-desktop <manifest|integrations|entry|mimetype|icon>` — dispatches
//! each sub-noun's verbs onto its desktop entity.

use crate::config::FlatImage;
use crate::desktop;
use crate::internal::report::Report;
use crate::parser::interface::{CmdDesktop, DesktopFile, DesktopIntegrations};
use crate::parser::tokens::Tokens;
use crate::reserved::desktop::manifest::IntegrationItem;
use crate::reserved::Store;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::str::FromStr;

impl CmdDesktop {
  /// Grammar: a sub-noun (manifest/integrations/entry/mimetype/icon), then
  /// a `set <path> | show [--format] | clear` verb (integrations `set`
  /// takes item tokens instead of a path).
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdDesktop> {
    let noun = tokens
      .pop("Missing sub-noun for 'fim-desktop' (entry,icon,integrations,manifest,mimetype)")?
      .to_lowercase();
    // The noun is validated before the verb is even required; the literal
    // `none` passes noun validation as a sentinel and errors at dispatch
    // below, after the verb is consumed.
    ensure_noun(&noun)?;
    let verb = tokens
      .pop("Missing verb for 'fim-desktop' (set,show,clear)")?
      .to_lowercase();
    if !matches!(verb.as_str(), "set" | "show" | "clear" | "none") {
      return Err(Tokens::enum_miss("Invalid desktop verb", &verb));
    }

    let cmd = match noun.as_str() {
      "manifest" => CmdDesktop::Manifest(parse_file_verb(
        tokens,
        &noun,
        &verb,
        "Missing path for 'manifest set' (/path/to/file.json)",
        "Invalid manifest verb",
      )?),
      "entry" => CmdDesktop::Entry(parse_file_verb(
        tokens,
        &noun,
        &verb,
        "Missing path for 'entry set' (/path/to/file.desktop)",
        "Invalid entry verb",
      )?),
      "mimetype" => CmdDesktop::Mimetype(parse_file_verb(
        tokens,
        &noun,
        &verb,
        "Missing path for 'mimetype set' (/path/to/file.xml)",
        "Invalid mimetype verb",
      )?),
      "icon" => CmdDesktop::Icon(parse_file_verb(
        tokens,
        &noun,
        &verb,
        "Missing path for 'icon set' (/path/to/file.png|svg|jpg)",
        "Invalid icon verb",
      )?),
      "integrations" => {
        let sub = match verb.as_str() {
          "set" => {
            ensure!(!tokens.is_empty(), "'integrations set' requires at least one item (entry, mimetype, icon)");
            let mut items = BTreeSet::new();
            for tok in tokens.drain() {
              ensure!(
                !tok.eq_ignore_ascii_case("none"),
                "Invalid integration item: '{tok}' is not a valid item (use entry, mimetype, or icon)"
              );
              items.insert(
                IntegrationItem::from_str(&tok).map_err(|_| Tokens::enum_miss("Invalid integration item", &tok))?,
              );
            }
            DesktopIntegrations::Set(items)
          }
          "show" => {
            let (format, pos) = tokens.format()?;
            ensure!(pos.is_empty(), "Trailing arguments for fim-desktop integrations show: {}", Tokens::fmt(&pos));
            tokens.clear();
            DesktopIntegrations::Show { format }
          }
          "clear" => DesktopIntegrations::Clear,
          _ => bail!("Invalid integrations verb"),
        };
        CmdDesktop::Integrations(sub)
      }
      // Reachable only for the literal `none` noun (validated above).
      _ => bail!("Invalid desktop sub-noun"),
    };
    tokens.ensure_empty("fim-desktop")?;
    Ok(cmd)
  }

  /// Construct the addressed desktop entity and apply the verb; read
  /// verbs render through `Report` (entry/mimetype/icon `show` emit
  /// the raw slot bytes). The verbs that take files off the host resolve
  /// [`desktop::Artifacts`] against the environment.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    let icons = desktop::Icons::new(&store, &fim.paths.scratch);
    match self {
      CmdDesktop::Manifest(DesktopFile::Set(p)) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to set manifest")?;
        desktop::Manifest::new(&store)
          .set(&p, &artifacts)
          .context("Failed to set manifest")?
      }
      CmdDesktop::Manifest(DesktopFile::Clear) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to clear manifest")?;
        desktop::Manifest::new(&store)
          .clear(&artifacts)
          .context("Failed to clear manifest")?
      }
      CmdDesktop::Manifest(DesktopFile::Show { format }) => {
        let mut obj = Map::new();
        if let Some(d) = desktop::Manifest::new(&store)
          .show()
          .context("Failed to read manifest")?
        {
          obj.insert("name".into(), Value::String(d.name));
          if !d.categories.is_empty() {
            obj.insert("categories".into(), json!(d.categories.iter().collect::<Vec<_>>()));
          }
          if !d.integrations.is_empty() {
            let ints: Vec<String> = d.integrations.iter().map(|i| i.to_string()).collect();
            obj.insert("integrations".into(), json!(ints));
          }
        }
        Report::show("desktop.manifest.show", &Value::Object(obj), format)?;
      }
      CmdDesktop::Integrations(DesktopIntegrations::Set(items)) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to set integrations")?;
        desktop::Integrations::new(&store)
          .set(items, &artifacts)
          .context("Failed to set integrations")?
      }
      CmdDesktop::Integrations(DesktopIntegrations::Clear) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to clear integrations")?;
        desktop::Integrations::new(&store)
          .clear(&artifacts)
          .context("Failed to clear integrations")?
      }
      CmdDesktop::Integrations(DesktopIntegrations::Show { format }) => {
        let items = desktop::Integrations::new(&store)
          .show()
          .context("Failed to read integrations")?;
        let values: Vec<String> = items.iter().map(|i| i.to_string()).collect();
        Report::show("desktop.integrations.show", &json!(values), format)?;
      }
      CmdDesktop::Entry(DesktopFile::Set(p)) => desktop::Entry::new(&store).set(&p).context("Failed to set entry")?,
      CmdDesktop::Entry(DesktopFile::Clear) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to clear entry")?;
        desktop::Entry::new(&store)
          .clear(&artifacts)
          .context("Failed to clear entry")?
      }
      CmdDesktop::Entry(DesktopFile::Show { .. }) => {
        print!("{}", desktop::Entry::new(&store).show().context("Failed to read entry")?)
      }
      CmdDesktop::Mimetype(DesktopFile::Set(p)) => desktop::Mimetype::new(&store)
        .set(&p)
        .context("Failed to set mimetype")?,
      CmdDesktop::Mimetype(DesktopFile::Clear) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to clear mimetype")?;
        desktop::Mimetype::new(&store)
          .clear(&artifacts)
          .context("Failed to clear mimetype")?
      }
      CmdDesktop::Mimetype(DesktopFile::Show { .. }) => {
        print!(
          "{}",
          desktop::Mimetype::new(&store)
            .show()
            .context("Failed to read mimetype")?
        )
      }
      CmdDesktop::Icon(DesktopFile::Set(p)) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to set icon")?;
        icons.set(&p, &artifacts).context("Failed to set icon")?
      }
      CmdDesktop::Icon(DesktopFile::Clear) => {
        let artifacts = desktop::Artifacts::open(&store, &fim.paths.scratch).context("Failed to clear icon")?;
        icons.clear(&artifacts).context("Failed to clear icon")?
      }
      CmdDesktop::Icon(DesktopFile::Show { .. }) => icons.show().context("Failed to read icon")?,
    }
    Ok(0)
  }
}

fn ensure_noun(noun: &str) -> Result<()> {
  match noun {
    "entry" | "icon" | "integrations" | "manifest" | "mimetype" | "none" => Ok(()),
    other => Err(Tokens::enum_miss("Invalid desktop sub-noun", other)),
  }
}

/// One `set <path> | show [--format] | clear` desktop noun. `none_verb_err` is
/// the per-noun error text reported when the verb is the `none` sentinel.
fn parse_file_verb(
  tokens: &mut Tokens,
  noun: &str,
  verb: &str,
  set_hint: &str,
  none_verb_err: &'static str,
) -> Result<DesktopFile> {
  match verb {
    "set" => Ok(DesktopFile::Set(PathBuf::from(tokens.pop(set_hint)?))),
    "show" => {
      let (format, pos) = tokens.format()?;
      ensure!(pos.is_empty(), "Trailing arguments for fim-desktop {noun} show: {}", Tokens::fmt(&pos));
      tokens.clear();
      Ok(DesktopFile::Show { format })
    }
    "clear" => Ok(DesktopFile::Clear),
    _ => bail!(none_verb_err),
  }
}
