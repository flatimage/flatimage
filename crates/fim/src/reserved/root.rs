//! Active root name, a 256-byte NUL-terminated string. The name identifies
//! which root directory under the data dir's `roots/` is used as the
//! container's filesystem root (e.g. `debian-bookworm`, `alpine-v3.21`,
//! `fedora-42`).

use super::layout;
use super::slot::TextSlot;
use anyhow::Result;
use std::path::Path;

/// The active-root-name slot of one binary.
pub struct RootSlot<'a> {
  slot: TextSlot<'a>,
}

impl<'a> RootSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> RootSlot<'a> {
    RootSlot {
      slot: TextSlot::new(path, layout::ROOT),
    }
  }

  /// The active root name (empty if unset).
  pub fn read(&self) -> Result<String> {
    self.slot.read()
  }

  /// Store the active root name.
  pub fn write(&self, name: &str) -> Result<()> {
    self.slot.write(name)
  }
}

#[cfg(test)]
mod tests {
  use crate::common::FIM_RESERVED_SIZE;
  use crate::reserved::store::Store;
  use std::path::PathBuf;

  /// A zeroed file covering the whole reserved region (offset() is the
  /// unpatched 0 in test builds, so the ROOT slot sits at its layout offset).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-root-test-{}-{name}", std::process::id()));
      std::fs::write(&path, vec![0u8; FIM_RESERVED_SIZE as usize]).unwrap();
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

  #[test]
  fn write_and_read_round_trip() {
    let backing = Backing::new("round-trip");
    backing.store().root().write("debian-bookworm").unwrap();
    assert_eq!(backing.store().root().read().unwrap(), "debian-bookworm");
  }

  #[test]
  fn read_empty_returns_empty_string() {
    let backing = Backing::new("empty");
    assert_eq!(backing.store().root().read().unwrap(), "");
  }

  #[test]
  fn overwrite_replaces_previous_value_without_residue() {
    // The write blanks the whole slot first, so a shorter name must not
    // leave trailing bytes of the longer one behind.
    let backing = Backing::new("overwrite");
    backing.store().root().write("alpine-v3.21").unwrap();
    backing.store().root().write("arch").unwrap();
    assert_eq!(backing.store().root().read().unwrap(), "arch");
  }

  #[test]
  fn name_at_max_length_fits() {
    // 255 bytes + the NUL terminator exactly fill the 256-byte slot.
    let backing = Backing::new("max-len");
    let name = "r".repeat(255);
    backing.store().root().write(&name).unwrap();
    assert_eq!(backing.store().root().read().unwrap(), name);
  }

  #[test]
  fn name_too_long_is_rejected() {
    let backing = Backing::new("too-long");
    let err = backing.store().root().write(&"r".repeat(256)).unwrap_err();
    assert_eq!(err.to_string(), "text (256 bytes) does not fit reserved field (256 bytes incl. NUL)");
  }

  #[test]
  fn special_characters_are_preserved() {
    let backing = Backing::new("special");
    backing.store().root().write("debian-bookworm@2024_06.15").unwrap();
    assert_eq!(backing.store().root().read().unwrap(), "debian-bookworm@2024_06.15");
  }
}
