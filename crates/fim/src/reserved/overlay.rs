//! Overlay backend selector — a single byte holding one mutually-exclusive
//! mask (`BUILTIN=1<<1`, `OVERLAYFS=1<<2`, `UNIONFS=1<<3`; bit 0 is unused).
//! The overlay type determines how the writable layer is merged with the
//! read-only base layers to create the final root filesystem: BUILTIN is
//! the sandbox-native overlay, OVERLAYFS is fuse-overlayfs, and UNIONFS is
//! unionfs-fuse.

use super::layout;
use crate::internal::env::Env;
use anyhow::{anyhow, bail, Result};
use std::path::Path;
use std::str::FromStr;
use strum::{Display, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Display, EnumString)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
pub enum OverlayType {
  Builtin,
  Overlayfs,
  Unionfs,
}

impl OverlayType {
  fn mask(self) -> u8 {
    match self {
      OverlayType::Builtin => 1 << 1,
      OverlayType::Overlayfs => 1 << 2,
      OverlayType::Unionfs => 1 << 3,
    }
  }
}

/// The overlay-selector byte of one binary.
pub struct OverlaySlot<'a> {
  path: &'a Path,
}

impl<'a> OverlaySlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> OverlaySlot<'a> {
    OverlaySlot { path }
  }

  /// The overlay backend this invocation uses, highest priority first:
  /// - `FIM_OVERLAY` (must name a valid backend, otherwise an error)
  /// - the stored slot
  /// - `OverlayType::Builtin`
  pub fn resolve(&self) -> Result<OverlayType> {
    if let Some(value) = Env::get_opt("FIM_OVERLAY")? {
      return OverlayType::from_str(&value)
        .map_err(|_| anyhow!("invalid FIM_OVERLAY value {value:?} (expected builtin, overlayfs, or unionfs)"));
    }
    Ok(self.read()?.unwrap_or(OverlayType::Builtin))
  }

  /// The stored overlay type; `Ok(None)` when the field was never set.
  pub fn read(&self) -> Result<Option<OverlayType>> {
    let byte = layout::OVERLAY.read_bytes(self.path)?[0];
    Ok(match byte {
      0 => None,
      x if x == OverlayType::Builtin.mask() => Some(OverlayType::Builtin),
      x if x == OverlayType::Overlayfs.mask() => Some(OverlayType::Overlayfs),
      x if x == OverlayType::Unionfs.mask() => Some(OverlayType::Unionfs),
      other => bail!("invalid overlay byte {other:#x}"),
    })
  }

  /// Store the overlay type.
  pub fn write(&self, overlay: OverlayType) -> Result<()> {
    layout::OVERLAY.write_bytes(self.path, &[overlay.mask()])
  }
}
