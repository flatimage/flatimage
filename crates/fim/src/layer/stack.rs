//! Collects the DwarFS layers an image mounts, wherever they come from.
//! Each layer is a `(path, offset, size)` slice.

use super::frames::Frames;
use crate::filesystems::mount::Dwarfs;
use crate::internal::env::Env;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// One mountable DwarFS slice: `offset`/`size` locate the image inside
/// `path` — the frame payload position for a layer appended into the
/// binary, byte 0 and the file length for a standalone layer file.
#[derive(Clone, Debug)]
pub struct Layer {
  pub path: PathBuf,
  pub offset: u64,
  pub size: u64,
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
      });
    }
  }

  /// Build a `Layers` from ready-made layers — a test hook so sibling
  /// modules can construct a stack without going through the real
  /// DwarFS-gathering paths.
  #[cfg(test)]
  pub(crate) fn from_vec(layers: Vec<Layer>) -> Layers {
    Layers { layers }
  }
}

