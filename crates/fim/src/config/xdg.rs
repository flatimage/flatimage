//! FlatImage's destination layout under `$XDG_DATA_HOME`: where the desktop
//! artifacts live on the host.

use anyhow::{Context, Result};
use std::path::PathBuf;

/// One icon's (mimetype, application) destination pair.
pub struct IconPaths {
  pub path_file_mimetype: PathBuf,
  pub path_file_application: PathBuf,
}

/// FlatImage's destination layout under `$XDG_DATA_HOME`.
pub struct Xdg {
  root: PathBuf,
}

impl Xdg {
  /// PNG target sizes for the hicolor icon tree.
  pub const HICOLOR_SIZES: [u32; 9] = [16, 22, 24, 32, 48, 64, 96, 128, 256];

  /// Resolve the data home from the environment: `$XDG_DATA_HOME`,
  /// falling back to `$HOME/.local/share`.
  pub fn open() -> Result<Xdg> {
    if let Ok(value) = std::env::var("XDG_DATA_HOME") {
      return Ok(Xdg {
        root: PathBuf::from(value),
      });
    }
    let home = std::env::var("HOME").context("HOME is undefined")?;
    Ok(Xdg {
      root: PathBuf::from(home).join(".local/share"),
    })
  }

  /// A layout rooted at an explicit directory (the testable core).
  pub fn at(root: PathBuf) -> Xdg {
    Xdg { root }
  }

  /// `applications/flatimage-{name}.desktop`
  pub fn path_file_entry(&self, name: &str) -> PathBuf {
    self.root.join("applications").join(format!("flatimage-{name}.desktop"))
  }

  /// `mime/packages/flatimage-{name}.xml`
  pub fn path_file_mimetype(&self, name: &str) -> PathBuf {
    self.root.join("mime/packages").join(format!("flatimage-{name}.xml"))
  }

  /// `mime/packages/flatimage.xml`
  pub fn path_file_mimetype_generic(&self) -> PathBuf {
    self.root.join("mime/packages/flatimage.xml")
  }

  /// The `mime/` tree `update-mime-database` operates on.
  pub fn path_dir_mime(&self) -> PathBuf {
    self.root.join("mime")
  }

  /// hicolor `{size}x{size}` PNG pair for one app icon.
  pub fn paths_icon_png(&self, name: &str, size: u32) -> IconPaths {
    let base = self.root.join(format!("icons/hicolor/{size}x{size}"));
    IconPaths {
      path_file_mimetype: base.join("mimetypes").join(format!("application-flatimage_{name}.png")),
      path_file_application: base.join("apps").join(format!("flatimage_{name}.png")),
    }
  }

  /// hicolor scalable SVG pair for one app icon.
  pub fn paths_icon_svg(&self, name: &str) -> IconPaths {
    let base = self.root.join("icons/hicolor/scalable");
    IconPaths {
      path_file_mimetype: base.join("mimetypes").join(format!("application-flatimage_{name}.svg")),
      path_file_application: base.join("apps").join(format!("flatimage_{name}.svg")),
    }
  }

  /// hicolor scalable pair for the generic FlatImage brand icon.
  pub fn paths_icon_brand(&self) -> IconPaths {
    let base = self.root.join("icons/hicolor/scalable");
    IconPaths {
      path_file_mimetype: base.join("mimetypes/application-flatimage.svg"),
      path_file_application: base.join("apps/flatimage.svg"),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn xdg() -> Xdg {
    Xdg::at(PathBuf::from("/home/u/.local/share"))
  }

  #[test]
  fn entry_and_mime_packages_carry_the_flatimage_prefix() {
    assert_eq!(xdg().path_file_entry("app"), PathBuf::from("/home/u/.local/share/applications/flatimage-app.desktop"));
    assert_eq!(xdg().path_file_mimetype("app"), PathBuf::from("/home/u/.local/share/mime/packages/flatimage-app.xml"));
    assert_eq!(xdg().path_file_mimetype_generic(), PathBuf::from("/home/u/.local/share/mime/packages/flatimage.xml"));
    assert_eq!(xdg().path_dir_mime(), PathBuf::from("/home/u/.local/share/mime"));
  }

  #[test]
  fn icon_pairs_split_into_mimetype_and_application_slots() {
    let png = xdg().paths_icon_png("app", 64);
    assert_eq!(
      png.path_file_mimetype,
      PathBuf::from("/home/u/.local/share/icons/hicolor/64x64/mimetypes/application-flatimage_app.png")
    );
    assert_eq!(
      png.path_file_application,
      PathBuf::from("/home/u/.local/share/icons/hicolor/64x64/apps/flatimage_app.png")
    );
    let svg = xdg().paths_icon_svg("app");
    assert_eq!(
      svg.path_file_application,
      PathBuf::from("/home/u/.local/share/icons/hicolor/scalable/apps/flatimage_app.svg")
    );
    let brand = xdg().paths_icon_brand();
    assert_eq!(
      brand.path_file_mimetype,
      PathBuf::from("/home/u/.local/share/icons/hicolor/scalable/mimetypes/application-flatimage.svg")
    );
  }
}
