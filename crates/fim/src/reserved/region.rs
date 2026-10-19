//! The reserved region's byte layout and addressing: the stamped offset that
//! locates the region inside the file, the [`Region`] every field is
//! addressed by, and the ordered field map.
//!
//! `FIM_RESERVED_OFFSET` is a 4-byte value the build patches into a dedicated
//! ELF section with `objcopy --update-section`. Defining it in the library means
//! every binary carries the section, but only the assembled `boot` is patched
//! (the others keep the unused default and never read it). It is read through a
//! volatile load so the compiler cannot fold the initial `0`.

use anyhow::{ensure, Context, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::common::{FIM_RESERVED_SIZE, KIB, MIB};

#[no_mangle]
#[used]
#[link_section = ".fim_reserved_offset"]
pub static FIM_RESERVED_OFFSET: u32 = 0;

/// Absolute byte offset of the reserved region within the binary.
pub(in crate::reserved) fn offset() -> u64 {
  // Volatile so the patched-in value is read, not the const-folded 0.
  unsafe { std::ptr::read_volatile(&FIM_RESERVED_OFFSET) as u64 }
}

/// A fixed-length field of the reserved region, addressed relative to the
/// region's start. Owns the raw byte and NUL-terminated-text access every
/// field goes through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Region {
  begin: u64,
  len: u64,
}

impl Region {
  pub const fn new(begin: u64, len: u64) -> Region {
    Region { begin, len }
  }

  /// The field of `len` bytes starting where `self` ends.
  pub const fn then(&self, len: u64) -> Region {
    Region {
      begin: self.begin + self.len,
      len,
    }
  }

  /// Length of the field in bytes.
  pub const fn len(&self) -> u64 {
    self.len
  }

  /// First byte past the field, relative to the region's start.
  pub const fn end(&self) -> u64 {
    self.begin + self.len
  }

  /// Read the field's `len` bytes from `path`.
  pub(in crate::reserved) fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
    let mut file = File::open(path).with_context(|| format!("open '{}'", path.display()))?;
    file.seek(SeekFrom::Start(offset() + self.begin))?;
    let mut buf = vec![0u8; self.len as usize];
    file
      .read_exact(&mut buf)
      .with_context(|| format!("read reserved field at {}", self.begin))?;
    Ok(buf)
  }

  /// Blank the field then write `data` (which must fit) at `path`.
  pub(in crate::reserved) fn write_bytes(&self, path: &Path, data: &[u8]) -> Result<()> {
    ensure!(data.len() as u64 <= self.len, "data ({} bytes) exceeds reserved field ({} bytes)", data.len(), self.len);
    let mut file = OpenOptions::new()
      .read(true)
      .write(true)
      .open(path)
      .with_context(|| format!("open '{}' for write", path.display()))?;
    file.seek(SeekFrom::Start(offset() + self.begin))?;
    file.write_all(&vec![0u8; self.len as usize])?;
    file.seek(SeekFrom::Start(offset() + self.begin))?;
    file.write_all(data)?;
    Ok(())
  }

  /// Read a NUL-terminated UTF-8 blob (the boot/env/bind/root/desktop text
  /// slots).
  pub(in crate::reserved) fn read_text(&self, path: &Path) -> Result<String> {
    let bytes = self.read_bytes(path)?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
  }

  /// Write a UTF-8 blob, requiring at least one trailing byte for the NUL
  /// terminator.
  pub(in crate::reserved) fn write_text(&self, path: &Path, text: &str) -> Result<()> {
    ensure!(
      (text.len() as u64) < self.len,
      "text ({} bytes) does not fit reserved field ({} bytes incl. NUL)",
      text.len(),
      self.len
    );
    self.write_bytes(path, text.as_bytes())
  }
}

/// Field layout, in order: each field starts where the previous one ends.
pub mod layout {
  use super::{Region, KIB, MIB};
  pub const PERMISSIONS: Region = Region::new(0, 8);
  pub const OPTIONS: Region = PERMISSIONS.then(8);
  pub const OVERLAY: Region = OPTIONS.then(1);
  pub const BOOT: Region = OVERLAY.then(8 * KIB);
  pub const ENVIRONMENT: Region = BOOT.then(MIB);
  pub const BINDINGS: Region = ENVIRONMENT.then(MIB);
  pub const UNSHARE: Region = BINDINGS.then(2);
  pub const ROOT: Region = UNSHARE.then(256);
  pub const DESKTOP_MANIFEST: Region = ROOT.then(4 * KIB);
  pub const DESKTOP_ICON: Region = DESKTOP_MANIFEST.then(MIB);
  pub const DESKTOP_ENTRY: Region = DESKTOP_ICON.then(4 * KIB);
  pub const DESKTOP_MIMETYPE: Region = DESKTOP_ENTRY.then(4 * KIB);
  pub const CAPSULES: Region = DESKTOP_MIMETYPE.then(8);
  pub const LAYER_KINDS: Region = CAPSULES.then(64 * KIB);
  pub const SANDBOX: Region = LAYER_KINDS.then(1);
}

// Compile-time check that the layout fits the reserved region.
const _: () = assert!(layout::LAYER_KINDS.end() < FIM_RESERVED_SIZE, "reserved-space layout exceeds FIM_RESERVED_SIZE");

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::PathBuf;

  /// A zeroed file standing in for the binary (offset() reads the unpatched 0).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-reserved-test-{}-{name}", std::process::id()));
      std::fs::write(&path, vec![0u8; 64]).unwrap();
      Backing(path)
    }
  }

  impl Drop for Backing {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }

  #[test]
  fn then_places_the_next_field_where_the_previous_ends() {
    let first = Region::new(0, 8);
    assert_eq!(first.then(4), Region::new(8, 4));
    assert_eq!(first.then(4).end(), 12);
    assert_eq!(first.then(4).len(), 4);
  }

  #[test]
  fn write_bytes_blanks_the_region_before_writing() {
    let backing = Backing::new("blank-first");
    Region::new(0, 8).write_bytes(&backing.0, &[0xAA; 8]).unwrap();
    Region::new(0, 8).write_bytes(&backing.0, &[0x01, 0x02]).unwrap();
    assert_eq!(Region::new(0, 8).read_bytes(&backing.0).unwrap(), vec![1, 2, 0, 0, 0, 0, 0, 0]);
  }

  #[test]
  fn write_bytes_rejects_data_larger_than_the_region() {
    let backing = Backing::new("oversize");
    let err = Region::new(0, 8).write_bytes(&backing.0, &[0u8; 16]).unwrap_err();
    assert_eq!(err.to_string(), "data (16 bytes) exceeds reserved field (8 bytes)");
  }

  #[test]
  fn write_bytes_only_touches_its_own_region() {
    let backing = Backing::new("isolated");
    Region::new(8, 8).write_bytes(&backing.0, &[0xFF; 8]).unwrap();
    assert_eq!(Region::new(0, 8).read_bytes(&backing.0).unwrap(), vec![0u8; 8]);
    assert_eq!(Region::new(16, 8).read_bytes(&backing.0).unwrap(), vec![0u8; 8]);
  }

  #[test]
  fn read_text_stops_at_the_nul_terminator() {
    let backing = Backing::new("nul-stop");
    Region::new(0, 16).write_bytes(&backing.0, b"abc").unwrap();
    assert_eq!(Region::new(0, 16).read_text(&backing.0).unwrap(), "abc");
  }

  #[test]
  fn write_text_requires_room_for_the_terminator() {
    let backing = Backing::new("terminator");
    Region::new(0, 4).write_text(&backing.0, "abc").unwrap();
    let err = Region::new(0, 4).write_text(&backing.0, "abcd").unwrap_err();
    assert_eq!(err.to_string(), "text (4 bytes) does not fit reserved field (4 bytes incl. NUL)");
  }

  #[test]
  fn read_bytes_on_a_missing_file_is_an_error() {
    let missing = std::env::temp_dir().join("fim-reserved-test-definitely-missing");
    assert!(Region::new(0, 8).read_bytes(&missing).is_err());
  }
}
