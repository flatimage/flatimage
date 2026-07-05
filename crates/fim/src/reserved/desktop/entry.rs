//! User `.desktop` body override (empty = use the generated default), 4 KiB slot.

use crate::reserved::layout;
use crate::reserved::slot::TextSlot;
use anyhow::Result;
use std::path::Path;

/// The `.desktop` body override slot of one binary.
pub struct EntrySlot<'a> {
  slot: TextSlot<'a>,
}

impl<'a> EntrySlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> EntrySlot<'a> {
    EntrySlot {
      slot: TextSlot::new(path, layout::DESKTOP_ENTRY),
    }
  }

  /// The override `.desktop` body (empty if unset).
  pub fn read(&self) -> Result<String> {
    self.slot.read()
  }

  /// Store the override `.desktop` body.
  pub fn write(&self, content: &str) -> Result<()> {
    self.slot.write(content)
  }
}
