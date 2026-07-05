//! JSON string round-trip for payload types passed between processes via
//! environment variables and FIFOs.

use anyhow::Result;
use serde::de::DeserializeOwned;
use serde::Serialize;

/// A payload that travels as a JSON string. The methods are named
/// `to_json`/`from_json` so they never collide with the serde trait
/// methods at call sites that import both.
pub trait Payload: Serialize + DeserializeOwned {
  fn to_json(&self) -> Result<String> {
    Ok(serde_json::to_string(self)?)
  }

  fn from_json(json: &str) -> Result<Self> {
    Ok(serde_json::from_str(json)?)
  }
}
