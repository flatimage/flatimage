//! The argv token stream every command grammar consumes; owns the exact
//! error spellings of the CLI contract.

use super::flags::{Flags, Spec};
use crate::internal::report::Format;
use anyhow::{anyhow, ensure, Result};
use std::collections::{BTreeSet, VecDeque};
use std::str::FromStr;

/// The remaining argv tokens of one command invocation.
pub struct Tokens(VecDeque<String>);

impl Tokens {
  pub fn new(args: &[String]) -> Tokens {
    Tokens(args.iter().cloned().collect())
  }

  /// The front token, or an error carrying exactly `msg`.
  pub fn pop(&mut self, msg: &str) -> Result<String> {
    self.0.pop_front().ok_or_else(|| anyhow!("{msg}"))
  }

  /// A copy of the remaining tokens, nothing consumed.
  pub fn slice(&self) -> Vec<String> {
    self.0.iter().cloned().collect()
  }

  /// All remaining tokens, consumed.
  pub fn drain(&mut self) -> Vec<String> {
    self.0.drain(..).collect()
  }

  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  pub fn len(&self) -> usize {
    self.0.len()
  }

  /// The token at `index`, if present (nothing consumed).
  pub fn get(&self, index: usize) -> Option<&String> {
    self.0.get(index)
  }

  /// Discard the remaining tokens.
  pub fn clear(&mut self) {
    self.0.clear();
  }

  /// Reject leftover tokens: `Trailing arguments for {context}: ['a',]`.
  pub fn ensure_empty(&self, context: &str) -> Result<()> {
    ensure!(self.is_empty(), "Trailing arguments for {context}: {}", Tokens::fmt(&self.slice()));
    Ok(())
  }

  /// `[--format <fmt>] [positionals...]` over the remaining tokens (nothing
  /// consumed — read verbs clear the stream themselves after rejecting the
  /// positionals). `None` = flag absent. An unknown value is
  /// `Invalid format`; the literal `none` is the reserved absent-flag
  /// sentinel and errors with `Invalid format value`.
  pub fn format(&self) -> Result<(Option<Format>, Vec<String>)> {
    let rest = self.slice();
    let flags = Flags::parse(&rest, &[Spec::string("--format")])?;
    let format = if flags.has("--format") {
      let raw = flags.value("--format")?;
      ensure!(!raw.eq_ignore_ascii_case("none"), "Invalid format value");
      Some(Format::from_str(&raw).map_err(|_| Tokens::enum_miss("Invalid format", &raw))?)
    } else {
      None
    };
    Ok((format, flags.positionals().to_vec()))
  }

  /// Collect a flag set for add/del/set, draining the stream. `all`/`none`
  /// parse as enum sentinels for the reserved `Field` to validate;
  /// `none_item_err`, when given, pre-rejects the `none` token at the
  /// parser level instead.
  pub fn collect_enum<F>(
    &mut self,
    op: &str,
    invalid_label: &'static str,
    none_item_err: Option<&'static str>,
  ) -> Result<BTreeSet<F>>
  where
    F: FromStr + Ord,
  {
    ensure!(!self.is_empty(), "No arguments for '{op}' command");
    let mut out = BTreeSet::new();
    for tok in self.0.iter() {
      if let Some(err) = none_item_err {
        ensure!(!tok.eq_ignore_ascii_case("none"), "{err}");
      }
      out.insert(F::from_str(tok).map_err(|_| Tokens::enum_miss(invalid_label, tok))?);
    }
    self.clear();
    Ok(out)
  }

  /// Collect the raw KEY=VALUE tokens for fim-env's add/del/set, draining
  /// the stream.
  pub fn collect_raw(&mut self, op: &str) -> Result<Vec<String>> {
    ensure!(!self.is_empty(), "Missing arguments for '{op}'");
    Ok(self.drain())
  }

  /// Format leftover positionals as `['a','b',]` — each element
  /// single-quoted with a trailing comma.
  pub fn fmt(tokens: &[String]) -> String {
    let mut out = String::from("[");
    for tok in tokens {
      out.push('\'');
      out.push_str(tok);
      out.push_str("',");
    }
    out.push(']');
    out
  }

  /// An enum-token miss: the error carries only the bare label; the
  /// offending token is reported on a debug line
  /// (`Could not determine enum entry from '<TOKEN>'`).
  pub fn enum_miss(label: &'static str, token: &str) -> anyhow::Error {
    log::debug!("Could not determine enum entry from '{}'", token.to_uppercase());
    anyhow!(label)
  }
}

#[cfg(test)]
mod tests {
  use super::Tokens;

  #[test]
  fn fmt_single_quotes_each_token_with_a_trailing_comma() {
    assert_eq!(Tokens::fmt(&[]), "[]");
    assert_eq!(Tokens::fmt(&["foo".to_string()]), "['foo',]");
    assert_eq!(Tokens::fmt(&["a".to_string(), "b".to_string()]), "['a','b',]");
  }

  #[test]
  fn pop_returns_the_front_and_the_exact_message_on_empty() {
    let mut tokens = Tokens::new(&["a".to_string()]);
    assert_eq!(tokens.pop("Missing op").unwrap(), "a");
    let err = tokens.pop("Missing op").unwrap_err();
    assert_eq!(err.to_string(), "Missing op");
  }

  #[test]
  fn ensure_empty_reports_the_leftovers() {
    let tokens = Tokens::new(&["x".to_string()]);
    let err = tokens.ensure_empty("fim-perms").unwrap_err();
    assert_eq!(err.to_string(), "Trailing arguments for fim-perms: ['x',]");
    assert!(Tokens::new(&[]).ensure_empty("fim-perms").is_ok());
  }
}
