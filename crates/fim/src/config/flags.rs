//! Runtime feature flags, immutable after creation.

use crate::internal::env::Env;
use crate::reserved::options::Option_;
use crate::reserved::Store;
use anyhow::Result;

/// Runtime feature flags, immutable after creation.
pub struct Flags {
  /// Debug logging, set via `FIM_DEBUG=1`.
  pub is_debug: bool,
  /// Case-insensitive filesystem layer.
  pub is_casefold: bool,
  /// Desktop notifications.
  pub is_notify: bool,
}

impl Flags {
  pub(super) fn new(store: &Store) -> Result<Flags> {
    Ok(Flags {
      is_casefold: store.option_enabled(Option_::Casefold)?,
      is_notify: store.option_enabled(Option_::Notify)?,
      is_debug: Env::exists("FIM_DEBUG", "1"),
    })
  }
}
