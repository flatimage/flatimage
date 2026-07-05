//! The image's `.desktop` entry: keeps the host's entry file matching the
//! stored configuration.

use super::artifacts::Artifacts;
use crate::config::Xdg;
use crate::reserved::desktop::manifest::{Desktop, IntegrationItem};
use crate::reserved::Store;
use anyhow::{anyhow, Result};
use std::path::Path;

pub struct Entry<'a> {
  store: &'a Store,
}

impl<'a> Entry<'a> {
  pub fn new(store: &'a Store) -> Self {
    Entry { store }
  }

  /// Store a user-provided `.desktop` body as the override.
  pub fn set(&self, path_file_desktop: &Path) -> Result<()> {
    let content = std::fs::read_to_string(path_file_desktop)
      .map_err(|_| anyhow!("Could not open '{}'", path_file_desktop.display()))?;
    self.store.desktop().entry().write(&content)
  }

  /// The override body; empty when unset.
  pub fn show(&self) -> Result<String> {
    self.store.desktop().entry().read()
  }

  /// Take the entry file off the host, then blank the override slot. The file
  /// is named after the stored manifest, which stays readable until the
  /// erasure succeeds.
  pub fn clear(&self, artifacts: &Artifacts) -> Result<()> {
    if let Some(desktop) = self.store.desktop().manifest().read()? {
      artifacts.erase(IntegrationItem::Entry, &desktop.name)?;
    }
    self.store.desktop().entry().write("")
  }

  /// The generated `[Desktop Entry]` body
  pub fn generate(&self, desktop: &Desktop) -> String {
    let categories = desktop.categories.iter().cloned().collect::<Vec<_>>().join(";");
    format!(
      r#"[Desktop Entry]
Name={name}
Type=Application
Comment=FlatImage distribution of "{name}"
Exec="{bin}" %F
Icon=flatimage_{name}
MimeType=application/flatimage_{name};
Categories={categories};"#,
      name = desktop.name,
      bin = self.store.path().display(),
    )
  }

  /// Write the entry file to its XDG location (parents created): the override
  /// body when the slot holds one, otherwise [`generate`](Self::generate).
  pub fn integrate(&self, xdg: &Xdg, desktop: &Desktop) -> Result<()> {
    let path_file_entry = xdg.path_file_entry(&desktop.name);
    crate::internal::fs::Fs::create_parent(&path_file_entry)?;
    // The slot is the mode: blank means no `fim-desktop entry set` was ever
    // run and the body comes from the manifest; content means the user
    // supplied a file, and it is written through untouched.
    let override_entry = self.store.desktop().entry().read()?;
    let content = if override_entry.is_empty() {
      log::debug!("Integrating desktop entry");
      self.generate(desktop)
    } else {
      log::debug!("Writing custom desktop entry from override slot");
      override_entry
    };
    std::fs::write(&path_file_entry, content)
      .map_err(|_| anyhow!("Could not open desktop file {}", path_file_entry.display()))?;
    Ok(())
  }

  /// Remove the entry file if present.
  pub fn remove(&self, xdg: &Xdg, name: &str) {
    crate::internal::fs::Fs::remove_if_present(&xdg.path_file_entry(name));
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::BTreeSet;
  use std::path::PathBuf;

  fn desktop(name: &str, categories: &[&str]) -> Desktop {
    Desktop {
      name: name.to_string(),
      icon: None,
      integrations: BTreeSet::new(),
      categories: categories.iter().map(|c| c.to_string()).collect(),
    }
  }

  #[test]
  fn generated_entry_matches_the_reference_bytes() {
    let d = desktop("echo-test", &["System"]);
    let store = Store::new(&PathBuf::from("/path/to/app.flatimage"));
    let entry = Entry::new(&store).generate(&d);
    assert_eq!(
      entry,
      r#"[Desktop Entry]
Name=echo-test
Type=Application
Comment=FlatImage distribution of "echo-test"
Exec="/path/to/app.flatimage" %F
Icon=flatimage_echo-test
MimeType=application/flatimage_echo-test;
Categories=System;"#
    );
  }

  #[test]
  fn generated_entry_joins_categories_with_semicolons() {
    let d = desktop("app", &["Game", "System"]);
    let store = Store::new(&PathBuf::from("/a"));
    let entry = Entry::new(&store).generate(&d);
    assert!(entry.ends_with("Categories=Game;System;"), "got: {entry}");
  }
}
