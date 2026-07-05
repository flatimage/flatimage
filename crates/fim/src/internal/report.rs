//! What a read verb prints on stdout. A command like `fim-bind list` builds
//! its result as one `serde_json::Value`; this module renders that value as
//! Shout lines (`bind.list.0.src=/tmp`, the `--format=plain` default) or as
//! pretty-printed JSON (`--format=json`).

use crate::internal::shout;
use anyhow::Result;
use serde_json::Value;
use std::io::Write;

/// The output encoding a read verb was asked for via `--format=<value>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString, strum::Display)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
pub enum Format {
  /// Shout lines under the command path, e.g. `perms.list.0=audio`.
  Plain,
  /// The same value pretty-printed as JSON.
  Json,
  /// The most condensed form the command offers — still `path=value`
  /// lines, never a bare value.
  Short,
}

/// Renders a read verb's result in the format the user asked for.
pub struct Report;

impl Report {
  /// Prints `value` on stdout. `scope` is the invocation's command and
  /// sub-command tokens joined by `.` — `fim-layer stack list` passes
  /// `layer.stack.list` (SHOUT §6). `None` for `format` (no `--format`
  /// passed) prints `Plain`.
  pub fn show(scope: &str, value: &Value, format: Option<Format>) -> Result<()> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    Report::render_to(&mut lock, scope, value, format.unwrap_or(Format::Plain))
  }

  /// Writes `value` to `out`: `Plain` and `Short` as Shout lines prefixed
  /// by `scope`, `Json` as the value alone with a trailing newline. The
  /// Shout render is all-or-nothing: a value it cannot represent
  /// unambiguously is refused and `out` is left untouched.
  pub fn render_to<W: Write>(out: &mut W, scope: &str, value: &Value, format: Format) -> Result<()> {
    match format {
      Format::Json => writeln!(out, "{}", serde_json::to_string_pretty(value)?)?,
      Format::Plain | Format::Short => shout::value_emit(out, value, scope)?,
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use std::str::FromStr;

  fn render(scope: &str, value: &Value, format: Format) -> String {
    let mut buf: Vec<u8> = Vec::new();
    Report::render_to(&mut buf, scope, value, format).unwrap();
    String::from_utf8(buf).unwrap()
  }

  #[test]
  fn plain_prefixes_every_line_with_the_scope() {
    let value = json!([{ "dst": "/b", "src": "/a" }]);
    assert_eq!(render("bind.list", &value, Format::Plain), "bind.list.0.dst=/b\nbind.list.0.src=/a\n");
  }

  #[test]
  fn short_renders_as_the_shout_form() {
    let value = json!({ "tag": "1.2.3" });
    assert_eq!(render("version", &value, Format::Short), "version.tag=1.2.3\n");
  }

  #[test]
  fn json_is_unscoped_and_two_space_indented() {
    assert_eq!(render("bind.list", &json!({ "a": "b" }), Format::Json), "{\n  \"a\": \"b\"\n}\n");
  }

  #[test]
  fn empty_containers_emit_zero_bytes_in_plain() {
    assert_eq!(render("env.list", &json!([]), Format::Plain), "");
    assert_eq!(render("boot.show", &json!({}), Format::Plain), "");
  }

  #[test]
  fn format_tokens_parse_case_insensitively() {
    assert_eq!(Format::from_str("JSON").unwrap(), Format::Json);
    assert_eq!(Format::from_str("plain").unwrap(), Format::Plain);
    assert_eq!(Format::from_str("Short").unwrap(), Format::Short);
    assert!(Format::from_str("garbage").is_err());
  }
}
