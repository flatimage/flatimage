//! User MIME-type XML override (empty = use the generated default), 4 KiB slot.

use crate::reserved::layout;
use crate::reserved::slot::TextSlot;
use anyhow::Result;
use std::path::Path;

/// The MIME-XML override slot of one binary.
pub struct MimetypeSlot<'a> {
  slot: TextSlot<'a>,
}

impl<'a> MimetypeSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> MimetypeSlot<'a> {
    MimetypeSlot {
      slot: TextSlot::new(path, layout::DESKTOP_MIMETYPE),
    }
  }

  /// The override MIME XML (empty if unset).
  pub fn read(&self) -> Result<String> {
    self.slot.read()
  }

  /// Store the override MIME XML.
  pub fn write(&self, content: &str) -> Result<()> {
    self.slot.write(content)
  }
}
