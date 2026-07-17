//! Stable content hashing for layer identity. The reserved LAYER_KINDS slot
//! keys each layer by the lowercase-hex sha256 of its DwarFS bytes, so a
//! layer's kind and mountpoint survive being reordered or copied into
//! another binary.

use anyhow::{Context, Result};
use sha2::{Digest, Sha256 as Sha256Impl};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Streamed sha256 digests.
pub struct Sha256;

impl Sha256 {
  /// Lowercase-hex sha256 of `size` bytes starting at `offset` in `path`,
  /// streamed in 1 MiB chunks so a multi-GiB layer never lands in memory whole.
  pub fn hex_of_slice(path: &Path, offset: u64, size: u64) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("open '{}'", path.display()))?;
    file.seek(SeekFrom::Start(offset))?;
    let mut hasher = Sha256Impl::new();
    let mut remaining = size;
    let mut buf = vec![0u8; 1024 * 1024];
    while remaining > 0 {
      let want = remaining.min(buf.len() as u64) as usize;
      file
        .read_exact(&mut buf[..want])
        .with_context(|| format!("read {want} bytes at offset {offset} of '{}'", path.display()))?;
      hasher.update(&buf[..want]);
      remaining -= want as u64;
    }
    Ok(hex::encode(hasher.finalize()))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::PathBuf;

  struct Store(PathBuf);

  impl Store {
    fn new(name: &str, bytes: &[u8]) -> Store {
      let path = std::env::temp_dir().join(format!("fim-hash-test-{}-{name}", std::process::id()));
      std::fs::write(&path, bytes).unwrap();
      Store(path)
    }
  }

  impl Drop for Store {
    fn drop(&mut self) {
      let _ = std::fs::remove_file(&self.0);
    }
  }

  // The reference sha256 of the empty input.
  const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

  #[test]
  fn hashes_a_known_empty_slice() {
    let store = Store::new("empty", b"payload");
    assert_eq!(Sha256::hex_of_slice(&store.0, 0, 0).unwrap(), EMPTY_SHA256);
  }

  #[test]
  fn hashes_only_the_requested_sub_slice() {
    // Bytes surrounding [offset, offset+size) must not affect the digest.
    let store_full = Store::new("full", b"AAAApayloadBBBB");
    let store_bare = Store::new("bare", b"payload");
    let sub = Sha256::hex_of_slice(&store_full.0, 4, 7).unwrap();
    let bare = Sha256::hex_of_slice(&store_bare.0, 0, 7).unwrap();
    assert_eq!(sub, bare);
  }

  #[test]
  fn streams_a_multi_megabyte_slice() {
    // Larger than the 1 MiB internal buffer so the chunked loop is exercised.
    let payload: Vec<u8> = (0..3 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
    let store = Store::new("stream", &payload);
    let streamed = Sha256::hex_of_slice(&store.0, 0, payload.len() as u64).unwrap();
    let whole = hex::encode(Sha256Impl::digest(&payload));
    assert_eq!(streamed, whole);
  }
}
