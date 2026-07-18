//! Collects the DwarFS layers an image mounts, wherever they come from.
//! Each layer is a `(path, offset, size)` slice.

use super::frames::Frames;
use crate::filesystems::mount::Dwarfs;
use crate::internal::env::Env;
use crate::internal::hash::Sha256;
use crate::reserved::layer_kinds::LayerKind;
use crate::reserved::Store;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// One mountable DwarFS slice: `offset`/`size` locate the image inside
/// `path` — the frame payload position for a layer appended into the
/// binary, byte 0 and the file length for a standalone layer file. Every
/// collected layer starts as `committed` (stacked into the root
/// filesystem) with no mountpoint; [`Layers::annotate`] rewrites `kind`
/// and `mount` from the binary's layer ledger.
#[derive(Clone, Debug)]
pub struct Layer {
  pub path: PathBuf,
  pub offset: u64,
  pub size: u64,
  pub kind: LayerKind,
  pub mount: Option<PathBuf>,
}

#[derive(Clone, Default, Debug)]
pub struct Layers {
  layers: Vec<Layer>,
}

impl Layers {
  /// An empty layer list.
  pub fn new() -> Layers {
    Layers::default()
  }

  /// The collected layers in stacking order.
  pub fn as_slice(&self) -> &[Layer] {
    &self.layers
  }

  /// Record one standalone layer file: the whole file is a single DwarFS
  /// image, so the slice starts at offset 0 and spans the file length.
  fn append_file(&mut self, path: &Path) -> Result<()> {
    // Validate the DWARFS magic up front
    if !Dwarfs::is_image(path, 0) {
      log::warn!("Skipping invalid dwarfs filesystem '{}'", path.display());
      return Ok(());
    }
    let size = std::fs::metadata(path)
      .with_context(|| format!("Failed to stat layer file '{}'", path.display()))?
      .len();
    self.layers.push(Layer {
      path: path.to_path_buf(),
      offset: 0,
      size,
      kind: LayerKind::Committed,
      mount: None,
    });
    Ok(())
  }

  /// Record every regular file directly under `path` as a layer.
  fn append_directory(&mut self, path: &Path) -> Result<()> {
    let mut files = crate::internal::fs::Fs::regular_files(path)?;
    files.sort();
    for file in files {
      self.append_file(&file)?;
    }
    Ok(())
  }

  /// Add layers from a file or (non-recursively, sorted) a directory.
  /// Unlike the binary scan, the path is explicit user input, so a
  /// missing path is a hard error rather than an empty result.
  pub fn push(&mut self, path: &Path) -> Result<()> {
    if path.is_file() {
      self.append_file(path)?;
    } else if path.is_dir() {
      self.append_directory(path)?;
    } else {
      bail!("layer path does not exist: {}", path.display());
    }
    Ok(())
  }

  /// Add layers from a colon-separated env var (`FIM_LAYERS`): an unset
  /// var expands to zero tokens and adds nothing.
  pub fn push_from_var(&mut self, var: &str) -> Result<()> {
    let raw = Env::get(var).unwrap_or_default();
    // Shell-expand the value ($VARS, ~) so users can write
    // FIM_LAYERS="$HOME/layers:~/extra.layer"; if expansion fails the
    // raw text is used as-is.
    let expanded = Env::expand(&raw).unwrap_or(raw);
    // Ignore the empty tokens that leading/trailing/doubled colons
    // produce, instead of erroring on them as missing paths.
    for token in expanded.split(':').filter(|s| !s.is_empty()) {
      self.push(Path::new(token))?;
    }
    Ok(())
  }

  /// Scan the layer region of the FlatImage binary.
  pub fn push_binary(&mut self, path: &Path, offset: u64) {
    for frame in Frames::iter(path, offset) {
      if !Dwarfs::is_image(path, frame.offset) {
        break;
      }
      self.layers.push(Layer {
        path: path.to_path_buf(),
        offset: frame.offset,
        size: frame.size,
        kind: LayerKind::Committed,
        mount: None,
      });
    }
  }

  /// Stamp each layer's `kind` and `mount` from the store's layer ledger.
  pub fn annotate(&mut self, store: &Store) -> Result<()> {
    let entries = store.layers().read()?;
    if entries.is_empty() {
      return Ok(());
    }
    for layer in &mut self.layers {
      // Fast path: a layer inside this binary whose (offset, size) pair
      // is on the ledger. The in-binary chain is append-only, so those
      // coordinates never move, and matching on them skips hashing the
      // layer's bytes.
      let by_offset = layer.path.as_path() == store.path()
        && entries.iter().any(|e| e.offset == layer.offset && e.size == layer.size);
      let entry = if by_offset {
        entries
          .iter()
          .find(|e| e.offset == layer.offset && e.size == layer.size)
      } else {
        // Everything else — an external layer file, or an in-binary
        // layer without a coordinate match — is identified by content:
        // hash the slice and look the digest up. The hash is the
        // identity that survives a layer being copied between files,
        // e.g. a `FIM_LAYERS` file registered with
        // `fim-layer mount set <hash> <dst>`.
        let digest = Sha256::hex_of_slice(&layer.path, layer.offset, layer.size)?;
        entries.iter().find(|e| e.hash == digest)
      };
      // A ledger hit stamps the recorded kind and mountpoint; a miss
      // keeps the layer's starting values.
      if let Some(e) = entry {
        layer.kind = e.kind;
        layer.mount = e.dst.clone();
      }
    }
    Ok(())
  }

  /// Build a `Layers` from ready-made layers — a test hook so sibling
  /// modules can construct an already-annotated stack without going through
  /// the real DwarFS-gathering paths.
  #[cfg(test)]
  pub(crate) fn from_vec(layers: Vec<Layer>) -> Layers {
    Layers { layers }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::reserved::layer_kinds::{Entry, LayerKind};
  use crate::reserved::Store;

  /// A zeroed file large enough to cover the LAYER_KINDS reserved region
  /// (offset() is the unpatched 0 in test builds).
  struct Backing(PathBuf);

  impl Backing {
    fn new(name: &str) -> Backing {
      let path = std::env::temp_dir().join(format!("fim-layers-annotate-{}-{name}", std::process::id()));
      std::fs::write(&path, vec![0u8; 4 * 1024 * 1024]).unwrap();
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

  fn layer(path: &Path, offset: u64, size: u64) -> Layer {
    Layer {
      path: path.to_path_buf(),
      offset,
      size,
      kind: LayerKind::Committed,
      mount: None,
    }
  }

  #[test]
  fn annotate_empty_slot_keeps_defaults() {
    let backing = Backing::new("empty");
    let mut layers = Layers::from_vec(vec![layer(&backing.0, 0, 4)]);
    layers.annotate(&backing.store()).unwrap();
    assert_eq!(layers.as_slice()[0].kind, LayerKind::Committed);
    assert!(layers.as_slice()[0].mount.is_none());
  }

  #[test]
  fn annotate_matches_in_binary_layer_by_offset_without_hashing() {
    // The entry carries the right (offset,size) but a bogus hash: the fast
    // path must match on (offset,size) alone. A hash fallback would fail
    // (the layer's zero bytes never hash to "deadbeef"), so a match proves
    // the big-layer bytes were never hashed.
    let backing = Backing::new("offset");
    backing
      .store()
      .layers()
      .upsert(Entry {
        hash: "deadbeef".into(),
        offset: 100,
        size: 8,
        kind: LayerKind::Included,
        dst: Some(PathBuf::from("/opt/game")),
      })
      .unwrap();
    let mut layers = Layers::from_vec(vec![layer(&backing.0, 100, 8)]);
    layers.annotate(&backing.store()).unwrap();
    assert_eq!(layers.as_slice()[0].kind, LayerKind::Included);
    assert_eq!(layers.as_slice()[0].mount, Some(PathBuf::from("/opt/game")));
  }

  #[test]
  fn annotate_matches_external_layer_by_hash() {
    let backing = Backing::new("hash-bin");
    let ext = std::env::temp_dir().join(format!("fim-layers-ext-{}.layer", std::process::id()));
    std::fs::write(&ext, b"external-bytes").unwrap();
    let size = b"external-bytes".len() as u64;
    let digest = Sha256::hex_of_slice(&ext, 0, size).unwrap();
    backing
      .store()
      .layers()
      .upsert(Entry {
        hash: digest,
        offset: 0,
        size,
        kind: LayerKind::Included,
        dst: Some(PathBuf::from("/opt/x")),
      })
      .unwrap();
    // An external layer (path != the binary) is matched by content hash.
    let mut layers = Layers::from_vec(vec![layer(&ext, 0, size)]);
    layers.annotate(&backing.store()).unwrap();
    assert_eq!(layers.as_slice()[0].mount, Some(PathBuf::from("/opt/x")));
    let _ = std::fs::remove_file(&ext);
  }

  #[test]
  fn annotate_leaves_an_unmatched_layer_committed() {
    let backing = Backing::new("unmatched");
    backing
      .store()
      .layers()
      .upsert(Entry {
        hash: "unrelated".into(),
        offset: 999,
        size: 1,
        kind: LayerKind::Included,
        dst: Some(PathBuf::from("/opt/x")),
      })
      .unwrap();
    let mut layers = Layers::from_vec(vec![layer(&backing.0, 0, 4)]);
    layers.annotate(&backing.store()).unwrap();
    assert_eq!(layers.as_slice()[0].kind, LayerKind::Committed);
    assert!(layers.as_slice()[0].mount.is_none());
  }
}
