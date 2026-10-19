//! The settings store: one owner over the binary's reserved region, vending
//! a typed view per field. Every setting read or write in the program goes
//! through a view obtained here, so the binary path is threaded exactly once.

use super::bindings::BindingsSlot;
use super::bitfield::Field;
use super::boot::BootSlot;
use super::capsules::{self, Capsule};
use super::desktop::DesktopStore;
use super::environment::EnvironmentSlot;
use super::layer_kinds::LayerLedger;
use super::layout;
use super::options::{self, Option_};
use super::overlay::OverlaySlot;
use super::permissions::{self, Permission};
use super::root::RootSlot;
use super::sandbox::SandboxSlot;
use super::unshare::{self, Unshare};
use crate::internal::env::Env;
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// The reserved-region settings store of one FlatImage binary.
pub struct Store {
  path: PathBuf,
}

impl Store {
  pub fn new(path: &Path) -> Store {
    Store {
      path: path.to_path_buf(),
    }
  }

  /// The binary this store reads and writes.
  pub fn path(&self) -> &Path {
    &self.path
  }

  /// Absolute byte offset of the reserved region within the binary.
  pub fn offset() -> u64 {
    super::offset()
  }

  /// The sandbox-permissions bitfield.
  pub fn permissions(&self) -> Field<Permission> {
    Field::new(&self.path, layout::PERMISSIONS, permissions::LABELS)
  }

  /// The runtime-options bitfield.
  pub fn options(&self) -> Field<Option_> {
    Field::new(&self.path, layout::OPTIONS, options::LABELS)
  }

  /// The namespace-unshare bitfield.
  pub fn unshare(&self) -> Field<Unshare> {
    Field::new(&self.path, layout::UNSHARE, unshare::LABELS)
  }

  /// The host-capsules bitfield.
  pub fn capsules(&self) -> Field<Capsule> {
    Field::new(&self.path, layout::CAPSULES, capsules::LABELS)
  }

  /// Whether `option` is enabled. With `FIM_OPTIONS` set, its colon-separated
  /// tokens are the active set for this invocation (an empty string is an
  /// explicit empty set) and an unrecognized token is an error; otherwise the
  /// stored options bitfield decides.
  pub fn option_enabled(&self, option: Option_) -> Result<bool> {
    if let Some(value) = Env::get_opt("FIM_OPTIONS")? {
      let mut is_active = false;
      for token in value.split(':').filter(|token| !token.is_empty()) {
        let parsed = Option_::from_str(token)
          .map_err(|_| anyhow!("invalid FIM_OPTIONS token {token:?} (expected casefold, notify, or all)"))?;
        is_active |= parsed == option;
      }
      return Ok(is_active);
    }
    self.options().contains(option)
  }

  /// The overlay-backend selector byte.
  pub fn overlay(&self) -> OverlaySlot<'_> {
    OverlaySlot::new(&self.path)
  }

  /// The boot-command slot.
  pub fn boot(&self) -> BootSlot<'_> {
    BootSlot::new(&self.path)
  }

  /// The persistent-environment slot.
  pub fn environment(&self) -> EnvironmentSlot<'_> {
    EnvironmentSlot::new(&self.path)
  }

  /// The custom bind-mounts slot.
  pub fn bindings(&self) -> BindingsSlot<'_> {
    BindingsSlot::new(&self.path)
  }

  /// The active-root-name slot.
  pub fn root(&self) -> RootSlot<'_> {
    RootSlot::new(&self.path)
  }

  /// The sandbox-selector byte.
  pub fn sandbox(&self) -> SandboxSlot<'_> {
    SandboxSlot::new(&self.path)
  }

  /// The ledger of each layer's kind and mountpoint.
  pub fn layers(&self) -> LayerLedger<'_> {
    LayerLedger::new(&self.path)
  }

  /// The desktop-integration slots.
  pub fn desktop(&self) -> DesktopStore<'_> {
    DesktopStore::new(&self.path)
  }
}
