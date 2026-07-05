//! The [`DesktopStore`]: one view vending the four desktop-integration
//! slots of a binary.

use super::{entry, icon, manifest, mimetype};
use std::path::Path;

/// The desktop-integration slots of one binary.
pub struct DesktopStore<'a> {
  path: &'a Path,
}

impl<'a> DesktopStore<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> DesktopStore<'a> {
    DesktopStore { path }
  }

  /// The desktop-manifest slot.
  pub fn manifest(&self) -> manifest::ManifestSlot<'a> {
    manifest::ManifestSlot::new(self.path)
  }

  /// The packed icon-image slot.
  pub fn icon(&self) -> icon::IconSlot<'a> {
    icon::IconSlot::new(self.path)
  }

  /// The `.desktop` body override slot.
  pub fn entry(&self) -> entry::EntrySlot<'a> {
    entry::EntrySlot::new(self.path)
  }

  /// The MIME-XML override slot.
  pub fn mimetype(&self) -> mimetype::MimetypeSlot<'a> {
    mimetype::MimetypeSlot::new(self.path)
  }
}
