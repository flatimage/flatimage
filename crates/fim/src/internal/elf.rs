//! ELF layout queries for the embedded-tool / reserved-space format.

use anyhow::{ensure, Context, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Executable-image layout queries.
pub struct Elf;

impl Elf {
  /// Read the ELF header at `offset` and return the offset of the first byte
  /// past the section-header table (`e_shoff + e_ehsize * e_shnum`) — where
  /// appended tools/layers begin. 64-bit ELF only (the runtime target).
  pub fn payload_offset(path: &Path, offset: u64) -> Result<u64> {
    let mut file = File::open(path).with_context(|| format!("open elf '{}'", path.display()))?;
    file.seek(SeekFrom::Start(offset))?;
    let mut h = [0u8; 64];
    file.read_exact(&mut h).context("read elf header")?;
    ensure!(&h[0..4] == b"\x7fELF", "'{}' is not an ELF file", path.display());
    ensure!(h[4] == 2, "'{}' is not a 64-bit ELF", path.display()); // EI_CLASS == ELFCLASS64
    let e_shoff = u64::from_le_bytes(h[40..48].try_into().unwrap());
    let e_ehsize = u16::from_le_bytes(h[52..54].try_into().unwrap()) as u64;
    let e_shnum = u16::from_le_bytes(h[60..62].try_into().unwrap()) as u64;
    Ok(e_shoff + e_ehsize * e_shnum)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::PathBuf;

  struct TempFile(PathBuf);

  impl TempFile {
    fn new(name: &str, content: &[u8]) -> TempFile {
      let path = std::env::temp_dir().join(format!("fim-elf-test-{}-{name}", std::process::id()));
      std::fs::write(&path, content).unwrap();
      TempFile(path)
    }
  }

  impl Drop for TempFile {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }

  #[test]
  fn payload_offset_errors_on_a_missing_file() {
    let missing = std::env::temp_dir().join("fim-elf-test-definitely-missing");
    assert!(Elf::payload_offset(&missing, 0).is_err());
  }

  #[test]
  fn payload_offset_rejects_a_non_elf_file() {
    let file = TempFile::new("not-elf", &[b'n'; 128]);
    let err = Elf::payload_offset(&file.0, 0).unwrap_err();
    assert_eq!(err.to_string(), format!("'{}' is not an ELF file", file.0.display()));
  }

  #[test]
  fn payload_offset_ends_at_the_file_end_for_a_plain_binary() {
    // The running test binary is a real 64-bit ELF with nothing appended,
    // so "where appended data would begin" is exactly the file size — the
    // same invariant relocation asserts against the reserved offset.
    let path_self = std::fs::read_link("/proc/self/exe").unwrap();
    let end = Elf::payload_offset(&path_self, 0).unwrap();
    assert_eq!(end, std::fs::metadata(&path_self).unwrap().len());
  }
}
