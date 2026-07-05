//! The image's icon: the packed slot is the source of truth the host's
//! hicolor tree is kept aligned with.

use super::artifacts::Artifacts;
use crate::config::{Scratch, Xdg};
use crate::internal::fs::Fs;
use crate::internal::image::Scaler;
use crate::reserved::desktop::icon::{Icon, CAPACITY};
use crate::reserved::desktop::manifest::{Desktop, IntegrationItem};
use crate::reserved::Store;
use anyhow::{anyhow, bail, ensure, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The FlatImage brand SVG, resolved at compile time
const FLATIMAGE_SVG: &str = include_str!("../../assets/flatimage.svg");

/// Removes a scratch file on every exit path.
struct ScratchGuard(Option<PathBuf>);

impl Drop for ScratchGuard {
  fn drop(&mut self) {
    if let Some(path) = self.0.take() {
      let _ = std::fs::remove_file(path);
    }
  }
}

pub struct Icons<'a> {
  /// Slot store.
  store: &'a Store,
  /// Transient files (downscale, launch-time materialization).
  scratch: &'a Scratch,
}

impl<'a> Icons<'a> {
  pub fn new(store: &'a Store, scratch: &'a Scratch) -> Self {
    Icons { store, scratch }
  }

  /// Encode the file and store it in the slot. The icons installed from the
  /// previous image are taken off the host, so that the next launch installs
  /// this one in their place.
  pub fn set(&self, path_file_icon: &Path, artifacts: &Artifacts) -> Result<()> {
    let encoded = self.encode(path_file_icon).context("Failed to encode icon")?;
    if let Some(desktop) = self.store.desktop().manifest().read()? {
      artifacts.erase(IntegrationItem::Icon, &desktop.name)?;
    }
    self
      .store
      .desktop()
      .icon()
      .write(&encoded)
      .context("Could not write image data")
  }

  /// Stream the stored image bytes to stdout.
  pub fn show(&self) -> Result<()> {
    let encoded = self.store.desktop().icon().read()?;
    std::io::stdout().write_all(&encoded.data)?;
    Ok(())
  }

  /// Take the installed icons off the host, then blank the slot. They are
  /// named after the stored manifest, which stays readable until the erasure
  /// succeeds.
  pub fn clear(&self, artifacts: &Artifacts) -> Result<()> {
    if let Some(desktop) = self.store.desktop().manifest().read()? {
      artifacts.erase(IntegrationItem::Icon, &desktop.name)?;
    }
    self.store.desktop().icon().write(&Icon::default())
  }

  /// Read an icon file into an [`Icon`]: svg/png/jpg accepted (jpeg maps
  /// to jpg, anything else rejected); a file at or over the slot capacity
  /// is downscaled into a scratch PNG at the largest hicolor size (SVG
  /// rasterizes in that case), and rejected if still too large.
  fn encode(&self, path_file_icon: &Path) -> Result<Icon> {
    let ext_src = path_file_icon
      .extension()
      .map(|e| e.to_string_lossy().into_owned())
      .unwrap_or_default();
    // Map the source extension to its 3-char tag, rejecting unsupported
    // types.
    let mut ext = match ext_src.as_str() {
      "svg" => "svg".to_string(),
      "png" => "png".to_string(),
      "jpg" | "jpeg" => "jpg".to_string(),
      _ => bail!("Icon extension {ext_src:?} is not supported"),
    };
    // Size check happens before any read so a missing file reports its
    // path.
    let mut size = std::fs::metadata(path_file_icon)
      .map_err(|e| anyhow!("Could not get size of file '{}': {e}", path_file_icon.display()))?
      .len();
    // The file actually encoded into the slot; replaced by a scratch
    // PNG when a resize is needed.
    let mut path_file_data = path_file_icon.to_path_buf();
    let mut guard = ScratchGuard(None);
    if size >= CAPACITY as u64 {
      log::info!("Icon '{}' is {} bytes (slot holds {}); downscaling to fit", path_file_icon.display(), size, CAPACITY);
      let largest = Xdg::HICOLOR_SIZES[Xdg::HICOLOR_SIZES.len() - 1];
      let scratch = self.scratch.path_file_icon_resized();
      guard.0 = Some(scratch.clone());
      Scaler::fit(path_file_icon, &scratch, largest, largest)
        .with_context(|| format!("Could not downscale oversized icon '{}'", path_file_icon.display()))?;
      size = std::fs::metadata(&scratch)
        .map_err(|e| anyhow!("Could not get size of file '{}': {e}", scratch.display()))?
        .len();
      path_file_data = scratch;
      ext = "png".to_string();
    }
    ensure!(size < CAPACITY as u64, "Icon is too large: '{size}' bytes");
    let data = std::fs::read(&path_file_data).with_context(|| format!("read icon '{}'", path_file_data.display()))?;
    Ok(Icon { ext, data })
  }

  /// Install the slot image into the hicolor tree; an empty slot warns
  /// and does nothing; install failures are contained (logged, not
  /// propagated).
  pub fn integrate(&self, xdg: &Xdg, desktop: &Desktop) -> Result<()> {
    let stored = self.store.desktop().icon().read()?;
    if stored.data.is_empty() {
      log::warn!("Icon integration is active but icon slot is empty; skipping");
      return Ok(());
    }
    log::debug!("Integrating desktop icons");
    if let Err(e) = self.install(xdg, &desktop.name, &stored) {
      log::debug!("Could not integrate icons: '{e}'");
    }
    Ok(())
  }

  /// Remove every icon installed for `name`, at each hicolor size and at the
  /// scalable destination. The image's own format decides which of them an
  /// install wrote, and the clear verbs blank the slot that records it, so
  /// removal covers both shapes rather than reading the format back.
  pub fn remove(&self, xdg: &Xdg, name: &str) {
    for size in Xdg::HICOLOR_SIZES {
      let pair = xdg.paths_icon_png(name, size);
      Fs::remove_if_present(&pair.path_file_mimetype);
      Fs::remove_if_present(&pair.path_file_application);
    }
    let pair = xdg.paths_icon_svg(name);
    Fs::remove_if_present(&pair.path_file_mimetype);
    Fs::remove_if_present(&pair.path_file_application);
  }

  /// Install the slot bytes into the hicolor tree, plus the brand icon.
  /// Skips in cases they're already present for speed
  fn install(&self, xdg: &Xdg, name: &str, stored: &Icon) -> Result<()> {
    let png64 = xdg.paths_icon_png(name, 64).path_file_application;
    let svg = xdg.paths_icon_svg(name).path_file_application;
    let installed = if png64.exists() {
      Some(png64)
    } else if svg.exists() {
      Some(svg)
    } else {
      None
    };
    if let Some(found) = installed {
      log::debug!("Icons are integrated, found {}", found.display());
      return Ok(());
    }

    // Materialize the slot bytes for the copy/resize passes.
    let scratch = self.scratch.path_file_icon(&stored.ext);
    std::fs::write(&scratch, &stored.data).context("Could not open temporary icon file for desktop integration")?;
    let _guard = ScratchGuard(Some(scratch.clone()));

    if stored.ext == "svg" {
      Self::install_svg(xdg, name, &scratch)?;
    } else {
      Self::install_png(xdg, name, &scratch)?;
    }
    Self::install_brand(xdg)
  }

  /// Copy the SVG to its pair of scalable destinations (existing files
  /// kept; copy failures logged).
  fn install_svg(xdg: &Xdg, name: &str, path_file_icon: &Path) -> Result<()> {
    let pair = xdg.paths_icon_svg(name);
    for dst in [&pair.path_file_mimetype, &pair.path_file_application] {
      Fs::create_parent(dst)?;
      log::debug!("Copy '{}' to '{}'", path_file_icon.display(), dst.display());
      if !dst.exists() {
        if let Err(e) = std::fs::copy(path_file_icon, dst) {
          log::error!("Could not copy file '{}' to '{}': '{e}'", path_file_icon.display(), dst.display());
        }
      }
    }
    Ok(())
  }

  /// Resize into every hicolor size's mimetype slot
  fn install_png(xdg: &Xdg, name: &str, path_file_icon: &Path) -> Result<()> {
    for size in Xdg::HICOLOR_SIZES {
      let pair = xdg.paths_icon_png(name, size);
      for path in [&pair.path_file_mimetype, &pair.path_file_application] {
        Fs::create_parent(path)?;
      }
      // Avoid overwrite.
      if pair.path_file_mimetype.exists() {
        continue;
      }
      Scaler::fit(path_file_icon, &pair.path_file_mimetype, size, size)?;
      if !pair.path_file_application.exists() {
        if let Err(e) = std::fs::copy(&pair.path_file_mimetype, &pair.path_file_application) {
          log::error!("Could not copy file '{}': '{e}'", pair.path_file_application.display());
        }
      }
    }
    Ok(())
  }

  /// Write [`FLATIMAGE_SVG`] to the brand pair.
  fn install_brand(xdg: &Xdg) -> Result<()> {
    let pair = xdg.paths_icon_brand();
    for path in [pair.path_file_mimetype, pair.path_file_application] {
      Fs::create_parent(&path)?;
      std::fs::write(&path, FLATIMAGE_SVG).map_err(|_| anyhow!("Failed to open file '{}'", path.display()))?;
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn brand_svg_asset_is_a_real_svg_document() {
    assert!(FLATIMAGE_SVG.contains("<svg"), "asset must be the verbatim brand SVG");
    assert!(FLATIMAGE_SVG.trim_end().ends_with("</svg>"));
  }

  /// An icon file named by `ext`, small enough to be stored without a resize.
  fn file_icon(ext: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("fim-icon-encode-{}.{ext}", std::process::id()));
    std::fs::write(&path, b"image bytes").unwrap();
    path
  }

  fn encode(path_file_icon: &Path) -> Result<Icon> {
    let store = Store::new(&PathBuf::from("/nonexistent/app.flatimage"));
    let scratch = Scratch::new(Path::new("/tmp"), 1);
    Icons::new(&store, &scratch).encode(path_file_icon)
  }

  #[test]
  fn jpeg_and_jpg_share_the_jpg_tag() {
    for ext in ["jpg", "jpeg"] {
      let path = file_icon(ext);
      let icon = encode(&path).unwrap();
      assert_eq!(icon.ext, "jpg", "source '{ext}' must store under the jpg tag");
      assert_eq!(icon.data, b"image bytes".to_vec());
      std::fs::remove_file(&path).unwrap();
    }
  }

  #[test]
  fn png_and_svg_keep_their_own_tag() {
    for ext in ["png", "svg"] {
      let path = file_icon(ext);
      assert_eq!(encode(&path).unwrap().ext, ext);
      std::fs::remove_file(&path).unwrap();
    }
  }

  #[test]
  fn an_unsupported_extension_is_rejected() {
    let path = file_icon("tiff");
    let err = encode(&path).unwrap_err();
    assert!(err.to_string().contains("is not supported"), "got: {err}");
    std::fs::remove_file(&path).unwrap();
  }

  #[test]
  fn removal_covers_both_the_sized_and_the_scalable_icons() {
    let path_dir_xdg = std::env::temp_dir().join(format!("fim-icon-remove-{}", std::process::id()));
    let xdg = Xdg::at(path_dir_xdg.clone());
    let mut paths = Vec::new();
    for size in Xdg::HICOLOR_SIZES {
      let pair = xdg.paths_icon_png("MyApp", size);
      paths.extend([pair.path_file_application, pair.path_file_mimetype]);
    }
    let pair = xdg.paths_icon_svg("MyApp");
    paths.extend([pair.path_file_application, pair.path_file_mimetype]);
    for path in &paths {
      Fs::create_parent(path).unwrap();
      std::fs::write(path, b"icon").unwrap();
    }

    // The store points at no image, so the slot carries no format to read:
    // removal that depended on one would leave the sized icons behind.
    let store = Store::new(&PathBuf::from("/nonexistent/app.flatimage"));
    let scratch = Scratch::new(Path::new("/tmp"), 1);
    Icons::new(&store, &scratch).remove(&xdg, "MyApp");

    for path in &paths {
      assert!(!path.exists(), "left behind: {}", path.display());
    }
    let _ = std::fs::remove_dir_all(&path_dir_xdg);
  }
}
