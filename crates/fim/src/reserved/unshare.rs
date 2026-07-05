//! Namespace-unshare bitfield (2 bytes / u16). Options default to zero (no
//! unsharing) and must be explicitly enabled by the user. USER and CGROUP
//! use bwrap's `-try` variants at apply time, for permissiveness.

use super::bitfield::{FieldLabels, Flag, Role};
use strum::{Display, EnumIter, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Display, EnumString, EnumIter)]
#[strum(ascii_case_insensitive, serialize_all = "snake_case")]
pub enum Unshare {
  All,
  User,
  Ipc,
  Pid,
  Net,
  Uts,
  Cgroup,
  None,
}

impl Flag for Unshare {
  fn role(self) -> Role {
    let pos: u32 = match self {
      Unshare::All => return Role::All,
      Unshare::None => return Role::None,
      Unshare::User => 0,
      Unshare::Ipc => 1,
      Unshare::Pid => 2,
      Unshare::Net => 3,
      Unshare::Uts => 4,
      Unshare::Cgroup => 5,
    };
    Role::Bit(1u64 << pos)
  }
}

/// The unshare field's sentinel error wording.
pub(in crate::reserved) const LABELS: FieldLabels = FieldLabels {
  none_err: "Invalid unshare option 'NONE'",
  all_err: "Unshare option 'all' should not be used with others",
};
