//! The desktop manifest: the JSON the user hands to `fim-desktop manifest
//! set` — name, categories, integrations, and an icon that is a path or a
//! URL. Storing it validates the JSON, resolves the icon and encodes the
//! image into the icon slot, then writes the manifest to its own slot
//! without the icon field.

use super::artifacts::Artifacts;
use super::icon::Icons;
use crate::config::Scratch;
use crate::internal::http::Http;
use crate::reserved::desktop::manifest::Desktop;
use crate::reserved::Store;
use anyhow::{anyhow, ensure, Context, Result};
use std::path::{Path, PathBuf};

/// The icon file `manifest set` encodes: either the user's own file, or a copy
/// this process downloaded into scratch and therefore owns.
#[derive(Debug)]
enum Source {
  Local(PathBuf),
  Downloaded(PathBuf),
}

impl Source {
  fn path(&self) -> &Path {
    match self {
      Source::Local(path) | Source::Downloaded(path) => path,
    }
  }
}

impl Drop for Source {
  fn drop(&mut self) {
    if let Source::Downloaded(path) = self {
      let _ = std::fs::remove_file(path);
    }
  }
}

pub struct Manifest<'a> {
  store: &'a Store,
}

impl<'a> Manifest<'a> {
  pub fn new(store: &'a Store) -> Self {
    Manifest { store }
  }

  /// Validate and store the manifest JSON. The name must not contain
  /// `/`; the icon field is required, and its image lands in the icon
  /// slot while the manifest persists without the icon key.
  pub fn set(&self, path_file_manifest: &Path, artifacts: &Artifacts) -> Result<()> {
    let json = std::fs::read_to_string(path_file_manifest)
      .map_err(|_| anyhow!("Failed to open file '{}' for desktop integration", path_file_manifest.display()))?;
    let desktop: Desktop = serde_json::from_str(&json).context("Failed to deserialize json")?;
    ensure!(!desktop.name.contains('/'), "Application name cannot contain the '/' character");
    let icon_field = desktop
      .icon
      .clone()
      .context("Could not retrieve icon path field from json")?;
    let source = Self::resolve_icon(&icon_field.to_string_lossy(), artifacts.scratch())
      .context("Failed to resolve icon path or URL")?;
    // Storing the image rejects an unusable file before anything comes off the host, and erases the icons it replaces.
    Icons::new(self.store, artifacts.scratch()).set(source.path(), artifacts)?;
    // The remaining files are named after the manifest this one replaces
    if let Some(previous) = self.store.desktop().manifest().read()? {
      artifacts.erase_all(&previous.name)?;
    }
    self.store.desktop().manifest().write(&desktop)
  }

  /// The stored manifest; `None` when the slot is blank.
  pub fn show(&self) -> Result<Option<Desktop>> {
    self.store.desktop().manifest().read()
  }

  /// Take every installed file off the host, then blank the slot.
  pub fn clear(&self, artifacts: &Artifacts) -> Result<()> {
    if let Some(desktop) = self.store.desktop().manifest().read()? {
      artifacts.erase_all(&desktop.name)?;
    }
    self.store.desktop().manifest().clear()
  }

  /// A local path passes through as [`Source::Local`]; an `http(s)://` URL
  /// downloads via the native HTTP client ([`Http::download`]) into the
  /// scratch download location and returns [`Source::Downloaded`], extension
  /// taken from the URL's last dot (error when absent).
  fn resolve_icon(icon_path_or_url: &str, scratch: &Scratch) -> Result<Source> {
    let is_url = icon_path_or_url.starts_with("http://") || icon_path_or_url.starts_with("https://");
    if !is_url {
      log::debug!("Icon is a local file at '{icon_path_or_url}'");
      return Ok(Source::Local(PathBuf::from(icon_path_or_url)));
    }
    log::debug!("Icon is an URL: {icon_path_or_url}");
    let pos = icon_path_or_url
      .rfind('.')
      .context("Could not get icon file extension from url")?;
    let extension = &icon_path_or_url[pos..];
    log::debug!("Resolved extension from URL: '{extension}'");
    let path_file_downloaded = scratch.path_file_icon_download(extension);
    Http::download(icon_path_or_url, &path_file_downloaded).context("Failed to download icon")?;
    log::debug!("Successfully downloaded icon to: {}", path_file_downloaded.display());
    Ok(Source::Downloaded(path_file_downloaded))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn scratch() -> Scratch {
    Scratch::new(Path::new("/data/tmp"), 1)
  }

  #[test]
  fn local_icon_paths_pass_through_unchanged() {
    let source = Manifest::resolve_icon("/some/local/icon.png", &scratch()).unwrap();
    assert!(matches!(source, Source::Local(_)));
    assert_eq!(source.path(), Path::new("/some/local/icon.png"));
  }

  #[test]
  fn url_without_an_extension_is_rejected_before_any_download() {
    let err = Manifest::resolve_icon("http://localhost/icon", &scratch()).unwrap_err();
    assert!(err.to_string().contains("Could not get icon file extension from url"));
  }

  fn file_temp(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("fim-source-{name}-{}", std::process::id()));
    std::fs::write(&path, b"icon bytes").unwrap();
    path
  }

  #[test]
  fn a_downloaded_source_is_removed_on_drop() {
    let path = file_temp("downloaded");
    drop(Source::Downloaded(path.clone()));
    assert!(!path.exists(), "the scratch copy must not outlive the encode");
  }

  #[test]
  fn a_local_source_is_left_on_disk_on_drop() {
    let path = file_temp("local");
    drop(Source::Local(path.clone()));
    assert!(path.exists(), "the icon file the user pointed at is theirs, never removed");
    std::fs::remove_file(&path).unwrap();
  }
}
