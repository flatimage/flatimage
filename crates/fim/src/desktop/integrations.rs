//! Which desktop integrations are applied at launch: entry, mimetype, icon.
//! The set is a field of the desktop manifest, so reading or writing it is a
//! read-modify-write of the manifest slot — it has no slot of its own.

use super::artifacts::Artifacts;
use crate::reserved::desktop::manifest::IntegrationItem;
use crate::reserved::Store;
use anyhow::{Context, Result};
use std::collections::BTreeSet;

pub struct Integrations<'a> {
  store: &'a Store,
}

impl<'a> Integrations<'a> {
  pub fn new(store: &'a Store) -> Self {
    Integrations { store }
  }

  /// Replace the set inside the stored manifest. An item dropped from the set
  /// comes off the host here, so that what is installed matches what the set
  /// names.
  pub fn set(&self, items: BTreeSet<IntegrationItem>, artifacts: &Artifacts) -> Result<()> {
    let mut desktop = self
      .store
      .desktop()
      .manifest()
      .read()?
      .context("No desktop manifest is set; run 'fim-desktop manifest set' first")?;
    for item in desktop.integrations.difference(&items) {
      artifacts.erase(*item, &desktop.name)?;
    }
    desktop.integrations = items;
    self.store.desktop().manifest().write(&desktop)
  }

  /// The stored set; empty when the manifest is blank.
  pub fn show(&self) -> Result<BTreeSet<IntegrationItem>> {
    Ok(
      self
        .store
        .desktop()
        .manifest()
        .read()?
        .map(|d| d.integrations)
        .unwrap_or_default(),
    )
  }

  /// Take every installed file off the host, then empty the set inside the
  /// stored manifest; a blank manifest has no set to empty.
  pub fn clear(&self, artifacts: &Artifacts) -> Result<()> {
    let Some(mut desktop) = self.store.desktop().manifest().read()? else {
      return Ok(());
    };
    artifacts.erase_all(&desktop.name)?;
    desktop.integrations.clear();
    self.store.desktop().manifest().write(&desktop)
  }
}
