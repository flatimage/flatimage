//! Each layer's `kind`, stored as a JSON array in the LAYER_KINDS slot,
//! keyed by the layer's content hash. The `offset`/`size` fields are a fast
//! local index into the in-binary layer chain (append-only, so they never
//! move); the `hash` is the portable identity that survives a layer being
//! copied into another binary. An entry is written for every layer appended
//! into the binary: `committed` layers come from `fim-layer overlay save`,
//! `included` layers from `fim-layer stack add`.

use super::layout;
use super::slot::JsonSlot;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use strum::{Display, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Display, EnumString, Serialize, Deserialize)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum LayerKind {
  Committed,
  Included,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
  pub hash: String,
  pub offset: u64,
  pub size: u64,
  pub kind: LayerKind,
}

/// One binary's ledger of layer entries.
pub struct LayerLedger<'a> {
  slot: JsonSlot<'a, Vec<Entry>>,
}

impl<'a> LayerLedger<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> LayerLedger<'a> {
    LayerLedger {
      slot: JsonSlot::new(path, layout::LAYER_KINDS, "parse layer kinds"),
    }
  }

  /// All entries (empty if the slot is blank).
  pub fn read(&self) -> Result<Vec<Entry>> {
    Ok(self.slot.read()?.unwrap_or_default())
  }

  /// Store all entries.
  pub fn write(&self, entries: &[Entry]) -> Result<()> {
    self.slot.write(&entries.to_vec())
  }

  /// Insert `entry`, or replace the existing entry with the same hash. A
  /// layer's bytes are never removed from the append-only binary, so there is
  /// no delete — re-recording is always an in-place upsert.
  pub fn upsert(&self, entry: Entry) -> Result<()> {
    let mut entries = self.read()?;
    match entries.iter_mut().find(|e| e.hash == entry.hash) {
      Some(existing) => *existing = entry,
      None => entries.push(entry),
    }
    self.write(&entries)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::reserved::store::Store;
  use std::path::PathBuf;

  /// A zeroed store file large enough to cover the LAYER_KINDS region
  /// (offset() is the unpatched 0 in test builds).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-layerkinds-test-{}-{name}", std::process::id()));
      std::fs::write(&path, vec![0u8; 4 * 1024 * 1024]).unwrap();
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

  fn entry(hash: &str, size: u64, kind: LayerKind) -> Entry {
    Entry {
      hash: hash.to_string(),
      offset: 0,
      size,
      kind,
    }
  }

  #[test]
  fn read_empty_slot_yields_no_entries() {
    let backing = Backing::new("empty");
    assert!(backing.store().layers().read().unwrap().is_empty());
  }

  #[test]
  fn upsert_appends_a_new_hash() {
    let backing = Backing::new("append");
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Committed))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("bb", 1, LayerKind::Included))
      .unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].kind, LayerKind::Included);
  }

  #[test]
  fn upsert_replaces_the_same_hash_in_place() {
    let backing = Backing::new("replace");
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Committed))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Included))
      .unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].kind, LayerKind::Included);
  }
}
