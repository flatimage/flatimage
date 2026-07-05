//! Persistent environment variables (`KEY=VALUE`), stored as a JSON object in
//! the 1 MiB slot. Each entry is word-expanded whole (`KEY=VALUE`) on read, so
//! a key like `$(echo $META)` resolves against the runtime environment.

use super::layout;
use super::slot::JsonSlot;
use crate::internal::env::Env;
use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::path::Path;

type EnvMap = BTreeMap<String, String>;

/// The persistent-environment slot of one binary.
pub struct EnvironmentSlot<'a> {
  slot: JsonSlot<'a, EnvMap>,
}

impl<'a> EnvironmentSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> EnvironmentSlot<'a> {
    EnvironmentSlot {
      slot: JsonSlot::new(path, layout::ENVIRONMENT, "parse environment map"),
    }
  }

  /// Split `KEY=VALUE` entries into a map (entries without `=` are skipped).
  pub fn to_map<S: AsRef<str>>(entries: &[S]) -> EnvMap {
    entries
      .iter()
      .filter_map(|e| e.as_ref().split_once('=').map(|(k, v)| (k.to_string(), v.to_string())))
      .collect()
  }

  fn read_map(&self) -> Result<EnvMap> {
    Ok(self.slot.read()?.unwrap_or_default())
  }

  fn write_map(&self, map: &EnvMap) -> Result<()> {
    self.slot.write(map)
  }

  fn validate<S: AsRef<str>>(entries: &[S]) -> Result<()> {
    for e in entries {
      if !e.as_ref().contains('=') {
        bail!("Variable assignment '{}' is invalid", e.as_ref());
      }
    }
    Ok(())
  }

  /// All variables as `KEY=VALUE`, each entry word-expanded as a whole
  /// string — key and value alike — falling back to the raw entry when the
  /// expansion fails.
  pub fn entries(&self) -> Result<Vec<String>> {
    let map = self.read_map()?;
    Ok(
      map
        .into_iter()
        .map(|(k, v)| {
          let entry = format!("{k}={v}");
          Env::expand(&entry).unwrap_or(entry)
        })
        .collect(),
    )
  }

  /// Add/replace `KEY=VALUE` entries.
  pub fn add<S: AsRef<str>>(&self, entries: &[S]) -> Result<()> {
    Self::validate(entries)?;
    let mut map = self.read_map()?;
    for (k, v) in Self::to_map(entries) {
      map.insert(k, v);
    }
    self.write_map(&map)
  }

  /// Replace the entire environment with `entries`. Validation precedes the
  /// clear, so an invalid entry aborts with the stored variables intact.
  pub fn set<S: AsRef<str>>(&self, entries: &[S]) -> Result<()> {
    Self::validate(entries)?;
    self.write_map(&EnvMap::new())?;
    self.add(entries)
  }

  /// Remove variables by `KEY`. Validation precedes the mutation: a missing
  /// key is an error and the stored variables stay intact.
  pub fn del<S: AsRef<str>>(&self, keys: &[S]) -> Result<()> {
    let mut map = self.read_map()?;
    for k in keys {
      if !map.contains_key(k.as_ref()) {
        bail!("Key '{}' not found for deletion", k.as_ref());
      }
    }
    for k in keys {
      map.remove(k.as_ref());
      log::debug!("Erase key '{}'", k.as_ref());
    }
    self.write_map(&map)
  }
}

#[cfg(test)]
mod tests {
  use crate::reserved::store::Store;
  use std::path::PathBuf;

  /// A zeroed store file large enough to cover the ENVIRONMENT region
  /// (offset() is the unpatched 0 in test builds).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-env-test-{}-{name}", std::process::id()));
      std::fs::write(&path, vec![0u8; 2 * 1024 * 1024]).unwrap();
      Backing(path)
    }

    fn store(&self) -> Store {
      Store::new(&self.0)
    }
  }

  impl Drop for Backing {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }

  #[test]
  fn add_and_entries_round_trip_in_key_order() {
    let backing = Backing::new("round-trip");
    backing.store().environment().add(&["B=2", "A=1"]).unwrap();
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["A=1", "B=2"]);
  }

  #[test]
  fn only_the_first_equals_splits_key_from_value() {
    let backing = Backing::new("first-equals");
    backing.store().environment().add(&["ARGS=--key=value"]).unwrap();
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["ARGS=--key=value"]);
  }

  #[test]
  fn add_rejects_an_entry_without_equals() {
    let backing = Backing::new("add-invalid");
    let err = backing.store().environment().add(&["IMADETHIS"]).unwrap_err();
    assert_eq!(err.to_string(), "Variable assignment 'IMADETHIS' is invalid");
  }

  #[test]
  fn set_validates_before_clearing_so_a_bad_entry_keeps_the_store() {
    let backing = Backing::new("set-order");
    backing.store().environment().add(&["KEEP=1"]).unwrap();
    assert!(backing.store().environment().set(&["BAD"]).is_err());
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["KEEP=1"]);
  }

  #[test]
  fn del_of_a_missing_key_errors_and_keeps_the_store_unchanged() {
    let backing = Backing::new("del-missing");
    backing.store().environment().add(&["A=1"]).unwrap();
    let err = backing.store().environment().del(&["NOPE"]).unwrap_err();
    assert_eq!(err.to_string(), "Key 'NOPE' not found for deletion");
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["A=1"]);
  }

  #[test]
  fn del_is_atomic_when_any_key_is_missing() {
    let backing = Backing::new("del-atomic");
    backing.store().environment().add(&["A=1", "B=2"]).unwrap();
    assert!(backing.store().environment().del(&["A", "NOPE"]).is_err());
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["A=1", "B=2"]);
  }

  #[test]
  fn del_removes_an_existing_key() {
    let backing = Backing::new("del-existing");
    backing.store().environment().add(&["A=1", "B=2"]).unwrap();
    backing.store().environment().del(&["A"]).unwrap();
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["B=2"]);
  }

  #[test]
  fn entries_expands_the_whole_entry_including_the_key() {
    let backing = Backing::new("whole-entry");
    backing.store().environment().add(&["$(echo NAME)=WORLD"]).unwrap();
    assert_eq!(backing.store().environment().entries().unwrap(), vec!["NAME=WORLD"]);
  }
}
