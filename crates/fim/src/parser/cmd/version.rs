//! `fim-version show` — version metadata output: the short form emits only
//! the tag, the full formats emit the whole metadata object.

use crate::common::{FIM_COMMIT, FIM_TIMESTAMP, FIM_VERSION};
use crate::internal::env::Env;
use crate::internal::report::{Format, Report};
use crate::parser::interface::CmdVersion;
use crate::parser::tokens::Tokens;
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

/// Build-time dependency metadata (embedded tool versions).
const FIM_FILE_META: &str = include_str!(env!("FIM_FILE_META"));

impl CmdVersion {
  /// Grammar: only the optional format flag.
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdVersion> {
    let (format, pos) = tokens.format()?;
    ensure!(pos.is_empty(), "Trailing arguments for fim-version: {}", Tokens::fmt(&pos));
    tokens.clear();
    Ok(CmdVersion::Show { format })
  }

  /// Render the version: no format or `short` emits only the tag in the
  /// plain form; `plain`/`json` emit the full metadata object.
  pub fn run(self) -> Result<i32> {
    let CmdVersion::Show { format } = self;
    match format {
      None | Some(Format::Short) => Report::show("version", &json!({ "tag": FIM_VERSION }), Some(Format::Plain))?,
      Some(fmt) => {
        let meta: Value = serde_json::from_str(FIM_FILE_META).context("Failed to parse dependencies metadata")?;
        let deps = dependencies_records(meta);
        let root = Env::get("FIM_ROOT_ACTIVE").unwrap_or_default();
        Report::show(
          "version",
          &json!({
              "tag": FIM_VERSION,
              "commit": FIM_COMMIT,
              "timestamp": FIM_TIMESTAMP,
              "root": root,
              "dependencies": deps,
          }),
          Some(fmt),
        )?;
      }
    }
    Ok(0)
  }
}

/// The dependency table maps tool name to metadata; the name is data, so each
/// tool becomes a record carrying `name` as a field, and the records are sorted
/// by name.
fn dependencies_records(meta: Value) -> Vec<Value> {
  let Value::Object(tools) = meta else { return Vec::new() };
  let mut entries: Vec<(String, Value)> = tools.into_iter().collect();
  entries.sort_by(|(a, _), (b, _)| a.cmp(b));
  entries
    .into_iter()
    .filter_map(|(name, mut entry)| {
      let Value::Object(fields) = &mut entry else { return None };
      fields.insert("name".to_string(), Value::String(name));
      Some(entry)
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn tool_name_becomes_a_field_and_records_sort_by_name() {
    let meta = json!({
        "bwrap": { "version": "0.11.0" },
        "bash": { "version": "5.3.0(1)" },
    });
    assert_eq!(
      dependencies_records(meta),
      vec![
        json!({ "name": "bash", "version": "5.3.0(1)" }),
        json!({ "name": "bwrap", "version": "0.11.0" }),
      ]
    );
  }
}
