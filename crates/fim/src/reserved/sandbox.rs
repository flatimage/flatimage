//! Sandbox execution-mode selector

use super::layout;
use crate::internal::env::Env;
use anyhow::{anyhow, bail, Result};
use std::path::Path;
use std::str::FromStr;
use strum::{Display, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Display, EnumString)]
#[strum(ascii_case_insensitive, serialize_all = "lowercase")]
pub enum Sandbox {
  None,
  Bwrap,
}

impl Sandbox {
  fn mask(self) -> u8 {
    match self {
      Sandbox::None => 1 << 1,
      Sandbox::Bwrap => 1 << 2,
    }
  }
}

/// The sandbox-selector byte of one binary.
pub struct SandboxSlot<'a> {
  path: &'a Path,
}

impl<'a> SandboxSlot<'a> {
  pub(in crate::reserved) fn new(path: &'a Path) -> SandboxSlot<'a> {
    SandboxSlot { path }
  }

  /// The launch mode this invocation uses, highest priority first:
  /// - `FIM_SANDBOX` (must name a mode, otherwise an error)
  /// - the stored slot
  /// - `Sandbox::Bwrap`
  pub fn resolve(&self) -> Result<Sandbox> {
    if let Some(value) = Env::get_opt("FIM_SANDBOX")? {
      return Sandbox::from_str(&value)
        .map_err(|_| anyhow!("invalid FIM_SANDBOX value {value:?} (expected none or bwrap)"));
    }
    Ok(self.read()?.unwrap_or(Sandbox::Bwrap))
  }

  /// The stored launch mode; `Ok(None)` when the field was never set.
  pub fn read(&self) -> Result<Option<Sandbox>> {
    let byte = layout::SANDBOX.read_bytes(self.path)?[0];
    Ok(match byte {
      0 => None,
      x if x == Sandbox::None.mask() => Some(Sandbox::None),
      x if x == Sandbox::Bwrap.mask() => Some(Sandbox::Bwrap),
      other => bail!("invalid sandbox byte {other:#x}"),
    })
  }

  /// Store the launch mode.
  pub fn write(&self, sandbox: Sandbox) -> Result<()> {
    layout::SANDBOX.write_bytes(self.path, &[sandbox.mask()])
  }
}
