//! Custom bind mounts, stored as a JSON array in the 1 MiB slot. The list
//! index is the array position, so removing an entry renumbers the tail
//! contiguously.

use super::layout;
use super::slot::JsonSlot;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use strum::{Display, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Display, EnumString, Serialize, Deserialize)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum BindType {
  Ro,
  Rw,
  Dev,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bind {
  pub src: PathBuf,
  pub dst: PathBuf,
  #[serde(rename = "type")]
  pub kind: BindType,
}

impl Bind {
  /// Parse `<src>:<dst>:<mode>` (exactly two colons, all parts non-empty).
  /// Paths containing a literal `:` are not supported — the docker convention.
  /// A destination of `/` is rejected: the launch mounts binds over the
  /// composed root, so it would replace the entire container filesystem.
  /// A bad mode token is reported on a debug line and errors with the bare
  /// `Invalid bind type` label (the CLI enum-miss shape).
  pub fn parse(token: &str) -> Result<Bind> {
    let parts: Vec<&str> = token.split(':').collect();
    ensure!(
      parts.len() == 3 && parts.iter().all(|p| !p.is_empty()),
      "Invalid binding '{token}' — expected <src>:<dst>:<mode>"
    );
    ensure!(parts[1] != "/", "Invalid binding '{token}' — destination '/' would replace the container root");
    let kind = BindType::from_str(parts[2]).map_err(|_| {
      log::debug!("Could not determine enum entry from '{}'", parts[2].to_uppercase());
      anyhow::anyhow!("Invalid bind type")
    })?;
    Ok(Bind {
      src: PathBuf::from(parts[0]),
      dst: PathBuf::from(parts[1]),
      kind,
    })
  }
}

/// The custom bind-mounts slot of one binary.
pub struct BindingsSlot<'a> {
  slot: JsonSlot<'a, Vec<Bind>>,
}

impl<'a> BindingsSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> BindingsSlot<'a> {
    BindingsSlot {
      slot: JsonSlot::new(path, layout::BINDINGS, "parse bindings"),
    }
  }

  /// All bind mounts (empty if the slot is blank).
  pub fn read(&self) -> Result<Vec<Bind>> {
    Ok(self.slot.read()?.unwrap_or_default())
  }

  /// Append a bind mount.
  pub fn add(&self, bind: Bind) -> Result<()> {
    let mut binds = self.read()?;
    binds.push(bind);
    self.slot.write(&binds)
  }

  /// Remove the bind mount at `index`, renumbering the tail. A missing
  /// index is an error and leaves the list unchanged.
  pub fn del(&self, index: usize) -> Result<()> {
    let mut binds = self.read()?;
    ensure!(index < binds.len(), "No element with index '{index}' found");
    binds.remove(index);
    log::debug!("Erase element with index '{index}'");
    self.slot.write(&binds)
  }

  /// Clear all bind mounts.
  pub fn clear(&self) -> Result<()> {
    self.slot.write(&Vec::new())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::reserved::store::Store;
  use std::path::PathBuf;

  /// A zeroed store file large enough to cover the BINDINGS region
  /// (offset() is the unpatched 0 in test builds).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-bind-test-{}-{name}", std::process::id()));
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

  fn bind(src: &str, dst: &str, kind: BindType) -> Bind {
    Bind {
      src: PathBuf::from(src),
      dst: PathBuf::from(dst),
      kind,
    }
  }

  #[test]
  fn add_appends_at_the_tail() {
    let backing = Backing::new("add-tail");
    backing
      .store()
      .bindings()
      .add(bind("/tmp", "/host_tmp", BindType::Rw))
      .unwrap();
    backing
      .store()
      .bindings()
      .add(bind("/etc", "/host_etc", BindType::Ro))
      .unwrap();
    let binds = backing.store().bindings().read().unwrap();
    assert_eq!(binds.len(), 2);
    assert_eq!(binds[1].src, PathBuf::from("/etc"));
  }

  #[test]
  fn del_reindexes_the_remaining_binds_contiguously() {
    let backing = Backing::new("del-reindex");
    backing
      .store()
      .bindings()
      .add(bind("/tmp", "/host_tmp", BindType::Rw))
      .unwrap();
    backing
      .store()
      .bindings()
      .add(bind("/etc", "/host_etc", BindType::Ro))
      .unwrap();
    backing
      .store()
      .bindings()
      .add(bind("/var", "/host_var", BindType::Dev))
      .unwrap();
    backing.store().bindings().del(1).unwrap();
    let binds = backing.store().bindings().read().unwrap();
    assert_eq!(binds.len(), 2);
    assert_eq!(binds[0].src, PathBuf::from("/tmp"));
    assert_eq!(binds[1].src, PathBuf::from("/var"));
  }

  #[test]
  fn del_out_of_range_errors_and_keeps_the_list_unchanged() {
    let backing = Backing::new("del-miss");
    backing
      .store()
      .bindings()
      .add(bind("/tmp", "/host_tmp", BindType::Rw))
      .unwrap();
    let err = backing.store().bindings().del(5).unwrap_err();
    assert_eq!(err.to_string(), "No element with index '5' found");
    assert_eq!(backing.store().bindings().read().unwrap().len(), 1);
  }

  #[test]
  fn del_on_an_empty_store_errors() {
    let backing = Backing::new("del-empty");
    let err = backing.store().bindings().del(0).unwrap_err();
    assert_eq!(err.to_string(), "No element with index '0' found");
    assert!(backing.store().bindings().read().unwrap().is_empty());
  }

  #[test]
  fn parse_accepts_the_three_part_form_and_rejects_others() {
    let b = Bind::parse("/a:/b:rw").unwrap();
    assert_eq!(b.src, PathBuf::from("/a"));
    assert_eq!(b.dst, PathBuf::from("/b"));
    assert_eq!(b.kind, BindType::Rw);
    let err = Bind::parse("/a:/b").unwrap_err();
    assert_eq!(err.to_string(), "Invalid binding '/a:/b' — expected <src>:<dst>:<mode>");
    let err = Bind::parse("/a:/b:zz").unwrap_err();
    assert_eq!(err.to_string(), "Invalid bind type");
  }

  #[test]
  fn parse_rejects_the_container_root_as_destination() {
    let err = Bind::parse("/a:/:rw").unwrap_err();
    assert_eq!(err.to_string(), "Invalid binding '/a:/:rw' — destination '/' would replace the container root");
  }
}
