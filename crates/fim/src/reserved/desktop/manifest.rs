//! Desktop manifest (name, icon, integrations, categories), stored as JSON in
//! the 4 KiB slot. `name` and `categories` are required on read; `icon` is
//! accepted on read but never written back — the `manifest set` flow consumes
//! it into the icon slot and stores the manifest without it.

use crate::reserved::layout;
use crate::reserved::slot::JsonSlot;
use anyhow::Result;
use serde::de::{Deserializer, Error as DeError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use strum::{Display, EnumIter, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Display, EnumString, EnumIter, Serialize)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum IntegrationItem {
  Entry,
  Mimetype,
  Icon,
}

// Case-insensitive on read, so manifest JSON carrying "ICON"/"Entry" loads;
// serialization stays lowercase.
impl<'de> Deserialize<'de> for IntegrationItem {
  fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
    let s = String::deserialize(d)?;
    IntegrationItem::from_str(&s).map_err(|_| D::Error::custom(format!("unknown variant '{s}'")))
  }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Desktop {
  pub name: String,
  /// Source icon path/URL from the user's manifest JSON. Consumed by
  /// `manifest set` (encoded into the icon slot) and never stored: the
  /// written manifest carries no `icon` key.
  #[serde(default, skip_serializing)]
  pub icon: Option<PathBuf>,
  #[serde(default)]
  pub integrations: BTreeSet<IntegrationItem>,
  pub categories: BTreeSet<String>,
}

/// The desktop-manifest slot of one binary. The view keeps its own path
/// handle beside the JSON engine because the clear verb blanks the slot
/// rather than writing a JSON default.
pub struct ManifestSlot<'a> {
  path: &'a Path,
  slot: JsonSlot<'a, Desktop>,
}

impl<'a> ManifestSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> ManifestSlot<'a> {
    ManifestSlot {
      path,
      slot: JsonSlot::new(path, layout::DESKTOP_MANIFEST, "parse desktop manifest"),
    }
  }

  /// The desktop manifest (`None` if the slot is blank).
  pub fn read(&self) -> Result<Option<Desktop>> {
    self.slot.read()
  }

  /// Store the desktop manifest.
  pub fn write(&self, desktop: &Desktop) -> Result<()> {
    self.slot.write(desktop)
  }

  /// Blank the manifest slot.
  pub fn clear(&self) -> Result<()> {
    layout::DESKTOP_MANIFEST.write_text(self.path, "")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn integration_items_deserialize_case_insensitively() {
    let d: Desktop =
      serde_json::from_str(r#"{"name":"app","integrations":["ICON","Entry","mimetype"],"categories":["System"]}"#)
        .unwrap();
    let items: Vec<IntegrationItem> = d.integrations.into_iter().collect();
    assert_eq!(items, [IntegrationItem::Entry, IntegrationItem::Mimetype, IntegrationItem::Icon]);
  }

  #[test]
  fn unknown_integration_item_is_rejected() {
    let err =
      serde_json::from_str::<Desktop>(r#"{"name":"app","integrations":["desktop"],"categories":[]}"#).unwrap_err();
    assert!(err.to_string().contains("unknown variant 'desktop'"));
  }

  #[test]
  fn icon_is_read_but_never_serialized() {
    let d: Desktop =
      serde_json::from_str(r#"{"name":"app","icon":"/tmp/x.png","integrations":[],"categories":[]}"#).unwrap();
    assert_eq!(d.icon.as_deref(), Some(std::path::Path::new("/tmp/x.png")));
    let stored = serde_json::to_string(&d).unwrap();
    assert!(!stored.contains("icon"));
  }

  #[test]
  fn categories_are_required() {
    assert!(serde_json::from_str::<Desktop>(r#"{"name":"app"}"#).is_err());
  }

  #[test]
  fn integrations_serialize_lowercase() {
    let mut d = Desktop {
      name: "app".into(),
      ..Default::default()
    };
    d.integrations.insert(IntegrationItem::Icon);
    let stored = serde_json::to_string(&d).unwrap();
    assert!(stored.contains(r#""integrations":["icon"]"#), "got: {stored}");
  }
}
