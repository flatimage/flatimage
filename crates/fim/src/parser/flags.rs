//! Flag extraction: `[--flags...] [positionals...]`. Once a non-`--` token (or
//! `--`) is hit, the rest are positionals. Hand-rolled so the cutover rule and
//! the exact error spellings stay part of the CLI contract.

use anyhow::{ensure, Result};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FlagType {
  String,
  Boolean,
}

pub struct Spec {
  pub name: &'static str,
  pub flag_type: FlagType,
  pub required: bool,
}

impl Spec {
  pub fn string(name: &'static str) -> Spec {
    Spec {
      name,
      flag_type: FlagType::String,
      required: false,
    }
  }
  pub fn boolean(name: &'static str) -> Spec {
    Spec {
      name,
      flag_type: FlagType::Boolean,
      required: false,
    }
  }
  pub fn required(mut self) -> Spec {
    self.required = true;
    self
  }
}

#[derive(Debug)]
pub struct Flags {
  values: BTreeMap<String, String>,
  positionals: Vec<String>,
}

impl Flags {
  pub fn parse(args: &[String], specs: &[Spec]) -> Result<Flags> {
    let spec_map: BTreeMap<&str, &Spec> = specs.iter().map(|s| (s.name, s)).collect();
    let mut flags = Flags {
      values: BTreeMap::new(),
      positionals: Vec::new(),
    };

    let mut i = 0;
    while i < args.len() {
      let arg = &args[i];
      // Explicit end-of-flags separator: everything after is positional.
      if arg == "--" {
        flags.positionals.extend_from_slice(&args[i + 1..]);
        break;
      }
      // First non-flag argument: everything from here is positional.
      if !arg.starts_with("--") {
        flags.positionals.extend_from_slice(&args[i..]);
        break;
      }

      // Split off an inline value when the token is in --name=value form.
      let (name, inline_value) = match arg.split_once('=') {
        Some((n, v)) => (n.to_string(), Some(v.to_string())),
        None => (arg.clone(), None),
      };

      let spec = spec_map
        .get(name.as_str())
        .ok_or_else(|| anyhow::anyhow!("Unknown flag '{name}'"))?;

      match spec.flag_type {
        FlagType::Boolean => {
          ensure!(inline_value.is_none(), "Boolean flag '{name}' does not accept an inline value");
          flags.values.insert(spec.name.to_string(), "true".to_string());
        }
        FlagType::String => {
          let value = match inline_value {
            Some(v) => v,
            None => {
              ensure!(i + 1 < args.len(), "Flag '{}' requires a value", spec.name);
              i += 1;
              args[i].clone()
            }
          };
          flags.values.insert(spec.name.to_string(), value);
        }
      }
      i += 1;
    }

    for spec in specs {
      ensure!(!spec.required || flags.values.contains_key(spec.name), "Required flag '{}' is missing", spec.name);
    }
    Ok(flags)
  }

  pub fn value(&self, name: &str) -> Result<String> {
    self
      .values
      .get(name)
      .cloned()
      .ok_or_else(|| anyhow::anyhow!("Flag '{name}' was not provided"))
  }

  pub fn has(&self, name: &str) -> bool {
    self.values.contains_key(name)
  }

  pub fn positionals(&self) -> &[String] {
    &self.positionals
  }

  /// Detect whether an argv slice contains a flag. Matches three forms:
  /// `--long`, `--long=VALUE`, and `-S` (single-letter short). Stops
  /// scanning at the POSIX `--` terminator; strictly a detection probe —
  /// nothing is consumed.
  pub fn contains(args: &[String], long: &str, short: Option<&str>) -> bool {
    let prefix = format!("{long}=");
    for arg in args {
      if arg == "--" {
        return false;
      }
      if arg == long || arg.starts_with(&prefix) || short == Some(arg.as_str()) {
        return true;
      }
    }
    false
  }

  /// Find the value associated with a flag: `--long VALUE` (two tokens),
  /// `--long=VALUE` (one token), or `-S VALUE` (two tokens). Stops at the
  /// POSIX `--` terminator; `None` on a miss or when the flag is the last
  /// token with no value after it.
  pub fn find_value(args: &[String], long: &str, short: Option<&str>) -> Option<String> {
    let prefix = format!("{long}=");
    for (i, arg) in args.iter().enumerate() {
      if arg == "--" {
        return None;
      }
      if arg == long && i + 1 < args.len() {
        return Some(args[i + 1].clone());
      }
      if let Some(v) = arg.strip_prefix(&prefix) {
        return Some(v.to_string());
      }
      if short == Some(arg.as_str()) && i + 1 < args.len() {
        return Some(args[i + 1].clone());
      }
    }
    None
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn argv(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
  }

  #[test]
  fn parses_string_flag() {
    let flags = Flags::parse(&argv(&["--format", "json"]), &[Spec::string("--format")]).unwrap();
    assert_eq!(flags.value("--format").unwrap(), "json");
    assert!(flags.positionals().is_empty());
  }

  #[test]
  fn parses_string_flag_inline_value() {
    let flags = Flags::parse(&argv(&["--format=json"]), &[Spec::string("--format")]).unwrap();
    assert_eq!(flags.value("--format").unwrap(), "json");
  }

  #[test]
  fn parses_boolean_flag() {
    let flags = Flags::parse(&argv(&["--verbose", "x"]), &[Spec::boolean("--verbose")]).unwrap();
    assert!(flags.has("--verbose"));
    assert_eq!(flags.positionals(), argv(&["x"]));
  }

  #[test]
  fn boolean_flag_rejects_inline_value() {
    let err = Flags::parse(&argv(&["--verbose=yes"]), &[Spec::boolean("--verbose")]).unwrap_err();
    assert_eq!(err.to_string(), "Boolean flag '--verbose' does not accept an inline value");
  }

  #[test]
  fn parses_mixed_flags() {
    let specs = [Spec::string("--format"), Spec::boolean("--verbose")];
    let flags = Flags::parse(&argv(&["--format", "json", "--verbose", "a", "b"]), &specs).unwrap();
    assert_eq!(flags.value("--format").unwrap(), "json");
    assert!(flags.has("--verbose"));
    assert_eq!(flags.positionals(), argv(&["a", "b"]));
  }

  #[test]
  fn rejects_unknown_flag() {
    let err = Flags::parse(&argv(&["--nope"]), &[Spec::string("--format")]).unwrap_err();
    assert_eq!(err.to_string(), "Unknown flag '--nope'");
  }

  #[test]
  fn errors_on_missing_required_flag() {
    let err = Flags::parse(&argv(&["x"]), &[Spec::string("--from").required()]).unwrap_err();
    assert_eq!(err.to_string(), "Required flag '--from' is missing");
  }

  #[test]
  fn errors_on_string_flag_without_value() {
    let err = Flags::parse(&argv(&["--format"]), &[Spec::string("--format")]).unwrap_err();
    assert_eq!(err.to_string(), "Flag '--format' requires a value");
  }

  #[test]
  fn optional_flag_missing_is_ok() {
    let flags = Flags::parse(&argv(&["x"]), &[Spec::string("--format")]).unwrap();
    assert!(!flags.has("--format"));
    assert_eq!(flags.positionals(), argv(&["x"]));
  }

  #[test]
  fn explicit_separator_ends_flags() {
    let flags =
      Flags::parse(&argv(&["--format", "json", "--", "--not-a-flag", "x"]), &[Spec::string("--format")]).unwrap();
    assert_eq!(flags.value("--format").unwrap(), "json");
    assert_eq!(flags.positionals(), argv(&["--not-a-flag", "x"]));
  }

  #[test]
  fn separator_with_no_following_args() {
    let flags = Flags::parse(&argv(&["--"]), &[Spec::string("--format")]).unwrap();
    assert!(flags.positionals().is_empty());
  }

  #[test]
  fn implicit_positional_stops_flags() {
    // Once a non-flag token appears, later `--x` tokens are positionals too.
    let flags = Flags::parse(&argv(&["pos", "--format", "json"]), &[Spec::string("--format")]).unwrap();
    assert!(!flags.has("--format"));
    assert_eq!(flags.positionals(), argv(&["pos", "--format", "json"]));
  }

  #[test]
  fn all_positional_when_first_arg_is_non_flag() {
    let flags = Flags::parse(&argv(&["a", "b", "c"]), &[]).unwrap();
    assert_eq!(flags.positionals(), argv(&["a", "b", "c"]));
  }

  #[test]
  fn empty_args_with_no_required_flags() {
    let flags = Flags::parse(&[], &[Spec::string("--format")]).unwrap();
    assert!(flags.positionals().is_empty());
    assert!(!flags.has("--format"));
  }

  #[test]
  fn empty_args_with_required_flag() {
    let err = Flags::parse(&[], &[Spec::string("--from").required()]).unwrap_err();
    assert_eq!(err.to_string(), "Required flag '--from' is missing");
  }

  #[test]
  fn value_on_missing_flag() {
    let flags = Flags::parse(&[], &[Spec::string("--format")]).unwrap();
    let err = flags.value("--format").unwrap_err();
    assert_eq!(err.to_string(), "Flag '--format' was not provided");
  }

  #[test]
  fn has_returns_true_for_present_flag() {
    let flags = Flags::parse(&argv(&["--verbose"]), &[Spec::boolean("--verbose")]).unwrap();
    assert!(flags.has("--verbose"));
  }

  #[test]
  fn has_returns_false_for_absent_flag() {
    let flags = Flags::parse(&[], &[Spec::boolean("--verbose")]).unwrap();
    assert!(!flags.has("--verbose"));
  }

  #[test]
  fn no_specs_and_no_flags() {
    let flags = Flags::parse(&argv(&["just", "positionals"]), &[]).unwrap();
    assert_eq!(flags.positionals(), argv(&["just", "positionals"]));
  }

  #[test]
  fn no_specs_rejects_any_flag() {
    let err = Flags::parse(&argv(&["--anything"]), &[]).unwrap_err();
    assert_eq!(err.to_string(), "Unknown flag '--anything'");
  }

  #[test]
  fn contains_matches_long_inline_and_short_forms() {
    assert!(Flags::contains(&argv(&["--output", "x"]), "--output", Some("-o")));
    assert!(Flags::contains(&argv(&["--output=x"]), "--output", Some("-o")));
    assert!(Flags::contains(&argv(&["-o", "x"]), "--output", Some("-o")));
    assert!(!Flags::contains(&argv(&["--", "--output"]), "--output", Some("-o")));
    assert!(!Flags::contains(&argv(&["install"]), "--output", Some("-o")));
  }

  #[test]
  fn find_value_reads_all_three_forms_and_stops_at_the_terminator() {
    assert_eq!(
      Flags::find_value(&argv(&["--from", "debian:bookworm"]), "--from", None).as_deref(),
      Some("debian:bookworm")
    );
    assert_eq!(Flags::find_value(&argv(&["--from=alpine:v3.21"]), "--from", None).as_deref(), Some("alpine:v3.21"));
    assert_eq!(Flags::find_value(&argv(&["-f", "x"]), "--from", Some("-f")).as_deref(), Some("x"));
    assert_eq!(Flags::find_value(&argv(&["--", "--from", "x"]), "--from", None), None);
    assert_eq!(Flags::find_value(&argv(&["--from"]), "--from", None), None);
  }
}
