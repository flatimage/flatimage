//! Default boot command (program + args), stored as JSON in the 8 KiB slot.

use super::layout;
use super::slot::JsonSlot;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Boot {
  #[serde(default)]
  pub program: String,
  #[serde(default)]
  pub args: Vec<String>,
}

/// The boot-command slot of one binary.
pub struct BootSlot<'a> {
  slot: JsonSlot<'a, Boot>,
}

impl<'a> BootSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> BootSlot<'a> {
    BootSlot {
      slot: JsonSlot::new(path, layout::BOOT, "parse boot config"),
    }
  }

  /// The boot config (default/empty if the slot is blank).
  pub fn read(&self) -> Result<Boot> {
    Ok(self.slot.read()?.unwrap_or_default())
  }

  /// Store the boot config.
  pub fn write(&self, boot: &Boot) -> Result<()> {
    self.slot.write(boot)
  }
}
