//! Runtime-options bitfield (8 bytes): casefold, notify — read at boot to
//! populate the runtime flags. Reads are env-aware through
//! [`Store::option_enabled`](super::store::Store::option_enabled):
//! `FIM_OPTIONS` (colon-separated; empty string = explicit empty set; an
//! unknown token is an error) overrides the stored slot for the current
//! invocation.

use super::bitfield::{FieldLabels, Flag, Role};
use strum::{Display, EnumIter, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Display, EnumString, EnumIter)]
#[strum(ascii_case_insensitive, serialize_all = "snake_case")]
pub enum Option_ {
  All,
  Casefold,
  Notify,
  None,
}

// Public alias: `Option` would shadow the prelude type, so the enum is `Option_`
// internally and re-exported under the domain name.
pub use Option_ as RuntimeOption;

impl Flag for Option_ {
  fn role(self) -> Role {
    match self {
      Option_::All => Role::All,
      Option_::None => Role::None,
      Option_::Casefold => Role::Bit(1 << 0),
      Option_::Notify => Role::Bit(1 << 1),
    }
  }
}

/// The options field's sentinel error wording.
pub(in crate::reserved) const LABELS: FieldLabels = FieldLabels {
  none_err: "Invalid option 'NONE'",
  all_err: "Option 'all' should not be used with others",
};
