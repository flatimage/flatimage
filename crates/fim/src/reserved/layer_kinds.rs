//! Each layer's `kind` and optional mountpoint (`dst`), stored as a JSON
//! array in the LAYER_KINDS slot, keyed by the layer's content hash. The
//! `offset`/`size` fields are a fast local index into the in-binary layer chain
//! (append-only, so they never move); the `hash` is the portable identity that
//! survives a layer being copied into another binary. An entry is written for
//! every layer appended into the binary: `committed` layers come from
//! `fim-layer overlay save`, `included` layers from `fim-layer stack add`, and
//! only `included` layers may carry a `dst`.
//!
//! An `included` entry with `size == 0` records no in-binary bytes: it is an
//! *external* mountpoint registration for a layer supplied at launch via
//! `FIM_LAYERS` and bound by content hash (`fim-layer mount set <hash> <dst>`).
//! Dropping such an entry removes it outright — there are no bytes to keep.

use super::layout;
use super::slot::JsonSlot;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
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
  #[serde(skip_serializing_if = "Option::is_none")]
  pub dst: Option<PathBuf>,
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

  /// Drop a layer's mountpoint. An external entry (no in-binary bytes,
  /// `size == 0`) is removed entirely; an appended layer keeps its entry
  /// and only loses its `dst`. A missing hash is an error and leaves the
  /// list unchanged.
  pub fn unmount(&self, hash: &str) -> Result<()> {
    let mut entries = self.read()?;
    let Some(i) = entries.iter().position(|e| e.hash == hash) else {
      bail!("No layer entry with hash '{hash}'");
    };
    if entries[i].size == 0 {
      entries.remove(i);
    } else {
      entries[i].dst = None;
    }
    self.write(&entries)
  }

  /// Drop every mountpoint: external entries (size 0) are removed; appended
  /// layers keep their entries with `dst` cleared.
  pub fn clear_mounts(&self) -> Result<()> {
    let mut entries = self.read()?;
    entries.retain(|e| e.size != 0);
    for e in &mut entries {
      e.dst = None;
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

  fn entry(hash: &str, size: u64, kind: LayerKind, dst: Option<&str>) -> Entry {
    Entry {
      hash: hash.to_string(),
      offset: 0,
      size,
      kind,
      dst: dst.map(PathBuf::from),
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
      .upsert(entry("aa", 1, LayerKind::Committed, None))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("bb", 1, LayerKind::Included, Some("/opt/x")))
      .unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].kind, LayerKind::Included);
    assert_eq!(entries[1].dst, Some(PathBuf::from("/opt/x")));
  }

  #[test]
  fn upsert_replaces_the_same_hash_in_place() {
    let backing = Backing::new("replace");
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Included, None))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Included, Some("/opt/y")))
      .unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].dst, Some(PathBuf::from("/opt/y")));
  }

  #[test]
  fn unmount_clears_dst_of_an_appended_layer() {
    let backing = Backing::new("unmount-appended");
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Included, Some("/opt/x")))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("bb", 1, LayerKind::Included, Some("/opt/y")))
      .unwrap();
    backing.store().layers().unmount("aa").unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries[0].dst, None);
    assert_eq!(entries[1].dst, Some(PathBuf::from("/opt/y")));
  }

  #[test]
  fn unmount_removes_an_external_entry() {
    let backing = Backing::new("unmount-external");
    backing
      .store()
      .layers()
      .upsert(entry("ext", 0, LayerKind::Included, Some("/opt/game")))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("baked", 1, LayerKind::Included, Some("/opt/y")))
      .unwrap();
    backing.store().layers().unmount("ext").unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].hash, "baked");
  }

  #[test]
  fn unmount_on_a_missing_hash_errors_and_keeps_the_list() {
    let backing = Backing::new("unmount-miss");
    backing
      .store()
      .layers()
      .upsert(entry("aa", 1, LayerKind::Included, Some("/opt/x")))
      .unwrap();
    let err = backing.store().layers().unmount("zz").unwrap_err();
    assert_eq!(err.to_string(), "No layer entry with hash 'zz'");
    assert_eq!(backing.store().layers().read().unwrap()[0].dst, Some(PathBuf::from("/opt/x")));
  }

  #[test]
  fn clear_mounts_drops_externals_and_nulls_appended() {
    let backing = Backing::new("clear-all");
    backing
      .store()
      .layers()
      .upsert(entry("ext", 0, LayerKind::Included, Some("/opt/x")))
      .unwrap();
    backing
      .store()
      .layers()
      .upsert(entry("baked", 1, LayerKind::Included, Some("/opt/y")))
      .unwrap();
    backing.store().layers().clear_mounts().unwrap();
    let entries = backing.store().layers().read().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].hash, "baked");
    assert!(entries[0].dst.is_none());
  }
}
