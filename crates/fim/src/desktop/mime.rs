//! The host's shared-mime-info registration: teaches the host to recognize
//! FlatImage binaries and this image's own file type.

use super::artifacts::Artifacts;
use crate::config::Xdg;
use crate::internal::env::Env;
use crate::internal::fs::Fs;
use crate::internal::process::Subprocess;
use crate::reserved::desktop::manifest::{Desktop, IntegrationItem};
use crate::reserved::Store;
use anyhow::{anyhow, Result};
use std::path::Path;
use std::process::{Command, Stdio};

/// The `fim-desktop mimetype` slot: XML supplied by the user with
/// `fim-desktop mimetype set file.xml`. When it holds content, launch-time
/// integration installs those bytes as this image's shared-mime-info file
/// instead of the XML [`MimeDatabase::xml_app`] would generate; blank means
/// the generated one is used.
pub struct Mimetype<'a> {
  store: &'a Store,
}

impl<'a> Mimetype<'a> {
  pub fn new(store: &'a Store) -> Self {
    Mimetype { store }
  }

  /// Store user-provided MIME XML as the override.
  pub fn set(&self, path_file_xml: &Path) -> Result<()> {
    let content =
      std::fs::read_to_string(path_file_xml).map_err(|_| anyhow!("Could not open '{}'", path_file_xml.display()))?;
    self.store.desktop().mimetype().write(&content)
  }

  /// The override XML; empty when unset.
  pub fn show(&self) -> Result<String> {
    self.store.desktop().mimetype().read()
  }

  /// Take this image's package off the host, then blank the override slot.
  /// The package is named after the stored manifest, which stays readable until the erasure succeeds.
  pub fn clear(&self, artifacts: &Artifacts) -> Result<()> {
    if let Some(desktop) = self.store.desktop().manifest().read()? {
      artifacts.erase(IntegrationItem::Mimetype, &desktop.name)?;
    }
    self.store.desktop().mimetype().write("")
  }
}

pub struct MimeDatabase<'a> {
  store: &'a Store,
}

impl<'a> MimeDatabase<'a> {
  pub fn new(store: &'a Store) -> Self {
    MimeDatabase { store }
  }

  /// The app-specific package: matches the binary's exact file name at
  /// weight 100 (no trailing newline).
  pub fn xml_app(&self, desktop: &Desktop) -> String {
    let filename = self.store.path().file_name().unwrap_or_default().to_string_lossy();
    format!(
      r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/flatimage_{name}">
    <comment>FlatImage Application</comment>
    <glob weight="100" pattern="{filename}"/>
    <sub-class-of type="application/x-executable"/>
    <generic-icon name="application-flatimage"/>
  </mime-type>
</mime-info>"#,
      name = desktop.name,
    )
  }

  /// The generic FlatImage package: FI magic tree + `*.flatimage` glob.
  pub fn xml_generic() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/flatimage">
    <comment>FlatImage Application</comment>
    <magic>
      <match value="ELF" type="string" offset="1">
        <match value="0x46" type="byte" offset="8">
          <match value="0x49" type="byte" offset="9">
            <match value="0x01" type="byte" offset="10"/>
          </match>
        </match>
      </match>
    </magic>
    <glob weight="50" pattern="*.flatimage"/>
    <sub-class-of type="application/x-executable"/>
    <generic-icon name="application-flatimage"/>
  </mime-type>
</mime-info>
"#
    .to_string()
  }

  /// Install this image's mime packages (parents created) and refresh the
  /// host database when either changed. The [`Mimetype`] override is this
  /// image's package when it holds content, otherwise
  /// [`xml_app`](Self::xml_app) is.
  pub fn integrate(&self, xdg: &Xdg, desktop: &Desktop) -> Result<()> {
    let override_mime = Mimetype::new(self.store).show()?;
    let xml_app = if override_mime.is_empty() {
      self.xml_app(desktop)
    } else {
      override_mime
    };
    let is_app_written = Self::write_changed(&xdg.path_file_mimetype(&desktop.name), &xml_app)?;
    let is_generic_written = Self::write_changed(&xdg.path_file_mimetype_generic(), &Self::xml_generic())?;
    // update-mime-database forks a process and rewrites the host mime
    // cache, so it runs only when a package actually changed.
    if is_app_written || is_generic_written {
      Self::refresh(xdg)?;
    }
    Ok(())
  }

  /// Write `content` unless the file already holds exactly it (parents
  /// created); reports whether it wrote. A missing or unreadable file is a
  /// write.
  fn write_changed(path_file: &Path, content: &str) -> Result<bool> {
    if std::fs::read_to_string(path_file).ok().as_deref() == Some(content) {
      log::debug!("Mime package '{}' is current", path_file.display());
      return Ok(false);
    }
    Fs::create_parent(path_file)?;
    std::fs::write(path_file, content).map_err(|_| anyhow!("Could not open '{}'", path_file.display()))?;
    Ok(true)
  }

  /// Remove the app package; refresh the database only when a file was
  /// actually removed.
  pub fn remove(&self, xdg: &Xdg, name: &str) -> Result<()> {
    if Fs::remove_if_present(&xdg.path_file_mimetype(name)) {
      Self::refresh(xdg)?;
    }
    Ok(())
  }

  /// Run `update-mime-database` on xdg's mime tree (stdout/stderr
  /// inherited).
  fn refresh(xdg: &Xdg) -> Result<()> {
    let bin = Env::search_path("update-mime-database")?;
    let path_dir_mime = xdg.path_dir_mime();
    log::debug!("Updating mime database '{}'", path_dir_mime.display());
    Subprocess::run(Command::new(bin).arg(&path_dir_mime).stdin(Stdio::null()))?;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::BTreeSet;
  use std::path::PathBuf;

  fn desktop(name: &str, categories: &[&str]) -> Desktop {
    Desktop {
      name: name.to_string(),
      icon: None,
      integrations: BTreeSet::new(),
      categories: categories.iter().map(|c| c.to_string()).collect(),
    }
  }

  #[test]
  fn app_package_names_the_binary_file() {
    let d = desktop("MyApp", &[]);
    let store = Store::new(&PathBuf::from("/dir/app.flatimage"));
    let xml = MimeDatabase::new(&store).xml_app(&d);
    assert!(xml.contains(r#"<mime-type type="application/flatimage_MyApp">"#));
    assert!(xml.contains(r#"<glob weight="100" pattern="app.flatimage"/>"#));
    assert!(xml.contains(r#"<sub-class-of type="application/x-executable"/>"#));
    assert!(xml.contains(r#"<generic-icon name="application-flatimage"/>"#));
    assert!(!xml.ends_with('\n'));
  }

  #[test]
  fn generic_package_carries_the_fi_magic_tree() {
    let xml = MimeDatabase::xml_generic();
    assert!(xml.contains(r#"<match value="ELF" type="string" offset="1">"#));
    assert!(xml.contains(r#"<match value="0x46" type="byte" offset="8">"#));
    assert!(xml.contains(r#"<match value="0x49" type="byte" offset="9">"#));
    assert!(xml.contains(r#"<match value="0x01" type="byte" offset="10"/>"#));
    assert!(xml.contains(r#"<glob weight="50" pattern="*.flatimage"/>"#));
    assert!(xml.ends_with("</mime-info>\n"));
  }

  #[test]
  fn write_changed_writes_only_when_content_differs() {
    let dir = std::env::temp_dir().join(format!("fim-mime-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let xml = dir.join("flatimage-app.xml");
    let _ = std::fs::remove_file(&xml);

    // A missing file is a difference, so it is written.
    assert!(MimeDatabase::write_changed(&xml, "<mime/>").unwrap());
    assert!(!MimeDatabase::write_changed(&xml, "<mime/>").unwrap());
    assert!(MimeDatabase::write_changed(&xml, "<mime changed/>").unwrap());
    assert_eq!(std::fs::read_to_string(&xml).unwrap(), "<mime changed/>");

    let _ = std::fs::remove_file(&xml);
    let _ = std::fs::remove_dir(&dir);
  }
}
