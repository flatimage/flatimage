//! Embedded icon image, stored in a packed 1 MiB slot:
//! `ext[4]` (3-char extension + NUL) · `data[(1<<20)-12]` · `size: u64` (LE).

use crate::reserved::layout;
use anyhow::{ensure, Result};
use std::path::Path;

const EXT_LEN: usize = 4;
const SIZE_LEN: usize = 8;
/// Maximum image payload that fits the slot.
pub const CAPACITY: usize = (1 << 20) - EXT_LEN - SIZE_LEN;

#[derive(Clone, Debug, Default)]
pub struct Icon {
  /// Stored extension without the dot (e.g. `png`, `svg`, `jpg`).
  pub ext: String,
  pub data: Vec<u8>,
}

/// The packed icon-image slot of one binary.
pub struct IconSlot<'a> {
  path: &'a Path,
}

impl<'a> IconSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> IconSlot<'a> {
    IconSlot { path }
  }

  /// The embedded icon (empty `Icon` if the slot is blank).
  pub fn read(&self) -> Result<Icon> {
    let buf = layout::DESKTOP_ICON.read_bytes(self.path)?;
    let ext_end = buf[..EXT_LEN].iter().position(|&b| b == 0).unwrap_or(EXT_LEN);
    let ext = String::from_utf8_lossy(&buf[..ext_end]).into_owned();
    let size_off = (1 << 20) - SIZE_LEN;
    let size = u64::from_le_bytes(buf[size_off..].try_into().unwrap()) as usize;
    let data = buf[EXT_LEN..EXT_LEN + size.min(CAPACITY)].to_vec();
    Ok(Icon { ext, data })
  }

  /// Store the embedded icon.
  pub fn write(&self, icon: &Icon) -> Result<()> {
    ensure!(icon.data.len() <= CAPACITY, "icon data ({} bytes) exceeds slot", icon.data.len());
    let mut buf = vec![0u8; 1 << 20];
    let ext = icon.ext.as_bytes();
    let ext_n = ext.len().min(EXT_LEN - 1);
    buf[..ext_n].copy_from_slice(&ext[..ext_n]);
    buf[EXT_LEN..EXT_LEN + icon.data.len()].copy_from_slice(&icon.data);
    buf[(1 << 20) - SIZE_LEN..].copy_from_slice(&(icon.data.len() as u64).to_le_bytes());
    layout::DESKTOP_ICON.write_bytes(self.path, &buf)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::common::FIM_RESERVED_SIZE;
  use crate::reserved::store::Store;
  use std::path::PathBuf;

  /// A zeroed file covering the whole reserved region (offset() reads the
  /// unpatched 0 in test builds).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-icon-test-{}-{name}", std::process::id()));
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
  fn write_and_read_round_trip_the_packed_slot() {
    // The slot layout (ext[4] · data · size:u64 LE) is the on-disk
    // contract with icons already configured in existing images.
    let backing = Backing::new("round-trip");
    let icon = Icon {
      ext: "png".to_string(),
      data: (0u32..5000).map(|i| (i % 251) as u8).collect(),
    };
    backing.store().desktop().icon().write(&icon).unwrap();
    let read_back = backing.store().desktop().icon().read().unwrap();
    assert_eq!(read_back.ext, "png");
    assert_eq!(read_back.data, icon.data);
  }

  #[test]
  fn blank_slot_reads_as_an_empty_icon() {
    let backing = Backing::new("blank");
    let icon = backing.store().desktop().icon().read().unwrap();
    assert_eq!(icon.ext, "");
    assert!(icon.data.is_empty());
  }

  #[test]
  fn oversized_data_is_rejected() {
    let backing = Backing::new("oversize");
    let icon = Icon {
      ext: "png".to_string(),
      data: vec![0u8; CAPACITY + 1],
    };
    let err = backing.store().desktop().icon().write(&icon).unwrap_err();
    assert_eq!(err.to_string(), format!("icon data ({} bytes) exceeds slot", CAPACITY + 1));
  }

  #[test]
  fn extension_is_capped_at_three_bytes_plus_nul() {
    let backing = Backing::new("ext-cap");
    let icon = Icon {
      ext: "jpeg".to_string(),
      data: vec![1, 2, 3],
    };
    backing.store().desktop().icon().write(&icon).unwrap();
    assert_eq!(backing.store().desktop().icon().read().unwrap().ext, "jpe");
  }
}
