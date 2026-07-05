//! In-process, Rust-native icon scaling.
//!
//! Raster inputs (PNG/JPEG) decode with the `image` crate and downscale with a
//! Lanczos3 filter, preserving aspect ratio inside the `width x height` box —
//! matching ImageMagick's `-resize WxH`. SVG inputs rasterize through `resvg`
//! at the exact target size (vector to pixels, no resampling), always encoding
//! PNG. The raster output format is inferred from the destination extension
//! (always PNG for the hicolor icon tree and the reserved-slot downscale).

use anyhow::{bail, ensure, Context, Result};
use image::imageops::FilterType;
use std::path::Path;

/// Aspect-preserving image scaling into a fixed box.
pub struct Scaler;

impl Scaler {
  /// Resize `src` to fit within `width x height` (aspect-preserving) and
  /// write it to `dst`. An `.svg` source is rasterized to PNG; anything else
  /// goes through the raster decode/resize path.
  pub fn fit(src: &Path, dst: &Path, width: u32, height: u32) -> Result<()> {
    ensure!(src.is_file(), "File '{}' does not exist or is not a regular file", src.display());
    if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
      return rasterize_svg(src, dst, width, height);
    }
    let img = image::open(src).with_context(|| format!("decode image '{}'", src.display()))?;
    let resized = img.resize(width, height, FilterType::Lanczos3);
    resized
      .save(dst)
      .with_context(|| format!("write resized image '{}'", dst.display()))?;
    Ok(())
  }
}

/// Render an SVG into a PNG that fits the `width x height` box, preserving
/// aspect ratio. The render happens directly at the target scale, so the
/// output is as sharp as the vector source allows.
fn rasterize_svg(src: &Path, dst: &Path, width: u32, height: u32) -> Result<()> {
  let data = std::fs::read(src).with_context(|| format!("read svg '{}'", src.display()))?;
  let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default())
    .with_context(|| format!("parse svg '{}'", src.display()))?;
  let size = tree.size();
  if size.width() <= 0.0 || size.height() <= 0.0 {
    bail!("svg '{}' has a degenerate size", src.display());
  }
  let scale = (width as f32 / size.width()).min(height as f32 / size.height());
  let out_w = (size.width() * scale).round().max(1.0) as u32;
  let out_h = (size.height() * scale).round().max(1.0) as u32;
  let mut pixmap = resvg::tiny_skia::Pixmap::new(out_w, out_h)
    .with_context(|| format!("allocate {out_w}x{out_h} pixmap for '{}'", src.display()))?;
  resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
  pixmap
    .save_png(dst)
    .with_context(|| format!("write rasterized svg '{}'", dst.display()))?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  // A real minimal vector source: a 100x50 canvas with one red rectangle —
  // enough to verify scaling math, aspect preservation, and PNG encoding.
  const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="#ff0000"/></svg>"##;

  fn tmp(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("fim-image-test-{}-{}", std::process::id(), name))
  }

  #[test]
  fn rasterize_svg_fits_the_box_preserving_aspect() {
    let src = tmp("aspect.svg");
    let dst = tmp("aspect.png");
    std::fs::write(&src, SVG).unwrap();
    Scaler::fit(&src, &dst, 64, 64).unwrap();
    let img = image::open(&dst).unwrap();
    // 100x50 into a 64x64 box -> scale 0.64 -> 64x32.
    assert_eq!((img.width(), img.height()), (64, 32));
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&dst);
  }

  #[test]
  fn raster_resize_downscales_within_the_box() {
    let src = tmp("raster.png");
    let dst = tmp("raster-small.png");
    image::RgbaImage::new(100, 50).save(&src).unwrap();
    Scaler::fit(&src, &dst, 16, 16).unwrap();
    let img = image::open(&dst).unwrap();
    assert_eq!((img.width(), img.height()), (16, 8));
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&dst);
  }

  #[test]
  fn missing_source_is_rejected_before_decoding() {
    let err = Scaler::fit(Path::new("/nonexistent/icon.png"), &tmp("out.png"), 16, 16).unwrap_err();
    assert!(err.to_string().contains("does not exist or is not a regular file"));
  }
}
