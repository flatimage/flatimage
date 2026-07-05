//! The desktop files an image owns on the host.

use super::entry::Entry;
use super::icon::Icons;
use super::mime::MimeDatabase;
use crate::config::{Scratch, Xdg};
use crate::reserved::desktop::manifest::{Desktop, IntegrationItem};
use crate::reserved::Store;
use anyhow::Result;
use strum::IntoEnumIterator;

/// The files one image installs under `$XDG_DATA_HOME`, addressed by the
/// integration item that owns them.
pub struct Artifacts<'a> {
  store: &'a Store,
  scratch: &'a Scratch,
  xdg: Xdg,
}

impl<'a> Artifacts<'a> {
  /// The destination read from the environment.
  pub fn open(store: &'a Store, scratch: &'a Scratch) -> Result<Artifacts<'a>> {
    Ok(Artifacts {
      store,
      scratch,
      xdg: Xdg::open()?,
    })
  }

  /// A destination rooted at an explicit directory (the testable core).
  pub fn at(store: &'a Store, scratch: &'a Scratch, xdg: Xdg) -> Artifacts<'a> {
    Artifacts { store, scratch, xdg }
  }

  pub fn xdg(&self) -> &Xdg {
    &self.xdg
  }

  pub(super) fn scratch(&self) -> &'a Scratch {
    self.scratch
  }

  /// Write `item`'s files from the stored configuration.
  pub fn install(&self, item: IntegrationItem, desktop: &Desktop) -> Result<()> {
    match item {
      IntegrationItem::Entry => Entry::new(self.store).integrate(&self.xdg, desktop),
      IntegrationItem::Mimetype => MimeDatabase::new(self.store).integrate(&self.xdg, desktop),
      IntegrationItem::Icon => Icons::new(self.store, self.scratch).integrate(&self.xdg, desktop),
    }
  }

  /// Erase the files `item` installed for the application named `name`.
  pub fn erase(&self, item: IntegrationItem, name: &str) -> Result<()> {
    match item {
      IntegrationItem::Entry => Entry::new(self.store).remove(&self.xdg, name),
      IntegrationItem::Mimetype => MimeDatabase::new(self.store).remove(&self.xdg, name)?,
      IntegrationItem::Icon => Icons::new(self.store, self.scratch).remove(&self.xdg, name),
    };
    Ok(())
  }

  /// Erase the files of every item.
  pub fn erase_all(&self, name: &str) -> Result<()> {
    for item in IntegrationItem::iter() {
      self.erase(item, name)?;
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::common::FIM_RESERVED_SIZE;
  use crate::reserved::desktop::icon::Icon;
  use std::collections::BTreeSet;
  use std::path::PathBuf;

  /// An image whose reserved region is zeroed, beside a scratch directory and
  /// an XDG root of its own.
  struct Fixture {
    path_dir_root: PathBuf,
    path_bin: PathBuf,
    path_dir_xdg: PathBuf,
    path_dir_tmp: PathBuf,
  }

  impl Fixture {
    fn new(name: &str) -> Fixture {
      let path_dir_root = std::env::temp_dir().join(format!("fim-artifacts-{}-{name}", std::process::id()));
      let path_dir_xdg = path_dir_root.join("xdg");
      let path_dir_tmp = path_dir_root.join("tmp");
      std::fs::create_dir_all(&path_dir_xdg).unwrap();
      std::fs::create_dir_all(&path_dir_tmp).unwrap();
      let path_bin = path_dir_root.join("app.flatimage");
      std::fs::write(&path_bin, vec![0u8; FIM_RESERVED_SIZE as usize]).unwrap();
      Fixture {
        path_dir_root,
        path_bin,
        path_dir_xdg,
        path_dir_tmp,
      }
    }

    fn store(&self) -> Store {
      Store::new(&self.path_bin)
    }

    fn scratch(&self) -> Scratch {
      Scratch::new(&self.path_dir_tmp, 1)
    }

    fn xdg(&self) -> Xdg {
      Xdg::at(self.path_dir_xdg.clone())
    }
  }

  impl Drop for Fixture {
    fn drop(&mut self) {
      let _ = std::fs::remove_dir_all(&self.path_dir_root);
    }
  }

  fn desktop() -> Desktop {
    Desktop {
      name: "MyApp".to_string(),
      icon: None,
      integrations: BTreeSet::new(),
      categories: ["System"].iter().map(|c| c.to_string()).collect(),
    }
  }

  #[test]
  fn an_erased_entry_leaves_no_file_behind() {
    let fixture = Fixture::new("entry");
    let (store, scratch) = (fixture.store(), fixture.scratch());
    let artifacts = Artifacts::at(&store, &scratch, fixture.xdg());

    artifacts.install(IntegrationItem::Entry, &desktop()).unwrap();
    let path_file_entry = fixture.xdg().path_file_entry("MyApp");
    assert!(path_file_entry.exists());

    artifacts.erase(IntegrationItem::Entry, "MyApp").unwrap();
    assert!(!path_file_entry.exists());
  }

  #[test]
  fn erase_all_takes_the_icons_of_the_stored_image_off_the_host() {
    let fixture = Fixture::new("icons");
    let (store, scratch) = (fixture.store(), fixture.scratch());
    // An SVG icon installs by copy, so the fixture needs no encoded image.
    let icon = Icon {
      ext: "svg".to_string(),
      data: b"<svg></svg>".to_vec(),
    };
    store.desktop().icon().write(&icon).unwrap();
    let artifacts = Artifacts::at(&store, &scratch, fixture.xdg());

    artifacts.install(IntegrationItem::Icon, &desktop()).unwrap();
    let pair = fixture.xdg().paths_icon_svg("MyApp");
    assert!(pair.path_file_application.exists());
    assert!(pair.path_file_mimetype.exists());

    artifacts.erase_all("MyApp").unwrap();
    assert!(!pair.path_file_application.exists());
    assert!(!pair.path_file_mimetype.exists());
  }

  #[test]
  fn erasing_an_image_that_installed_nothing_succeeds() {
    let fixture = Fixture::new("absent");
    let (store, scratch) = (fixture.store(), fixture.scratch());
    Artifacts::at(&store, &scratch, fixture.xdg())
      .erase_all("MyApp")
      .unwrap();
  }
}
