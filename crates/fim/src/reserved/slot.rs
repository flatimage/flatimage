//! The two slot engines every record slot is built on: [`TextSlot`] is a
//! NUL-terminated UTF-8 blob over one [`Region`]; [`JsonSlot`] layers the
//! JSON codec and the blank-slot-means-absent rule on top.

use super::Region;
use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::marker::PhantomData;
use std::path::Path;

/// A NUL-terminated text field at a fixed region of the reserved space.
pub(in crate::reserved) struct TextSlot<'a> {
  path: &'a Path,
  region: Region,
}

impl<'a> TextSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path, region: Region) -> TextSlot<'a> {
    TextSlot { path, region }
  }

  /// The stored text (empty when the slot is blank).
  pub(in crate::reserved) fn read(&self) -> Result<String> {
    self.region.read_text(self.path)
  }

  /// Store `text`, requiring room for the NUL terminator.
  pub(in crate::reserved) fn write(&self, text: &str) -> Result<()> {
    self.region.write_text(self.path, text)
  }
}

/// A JSON record over a [`TextSlot`]: a blank slot reads as `None`, and the
/// slot's parse-error context labels which record failed.
pub(in crate::reserved) struct JsonSlot<'a, T> {
  text: TextSlot<'a>,
  context: &'static str,
  _marker: PhantomData<T>,
}

impl<'a, T: Serialize + DeserializeOwned> JsonSlot<'a, T> {
  pub(in crate::reserved) fn new(path: &'a Path, region: Region, context: &'static str) -> JsonSlot<'a, T> {
    JsonSlot {
      text: TextSlot::new(path, region),
      context,
      _marker: PhantomData,
    }
  }

  /// The stored record; `None` when the slot is blank.
  pub(in crate::reserved) fn read(&self) -> Result<Option<T>> {
    let text = self.text.read()?;
    if text.trim().is_empty() {
      return Ok(None);
    }
    Ok(Some(serde_json::from_str(&text).context(self.context)?))
  }

  /// Store `value` as JSON.
  pub(in crate::reserved) fn write(&self, value: &T) -> Result<()> {
    self.text.write(&serde_json::to_string(value)?)
  }
}
