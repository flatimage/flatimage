//! Sandbox permission bitfield (8 bytes). Permissions default to zero (no
//! access) and must be explicitly granted by the user. Bit positions are
//! name-keyed; `All` and `None` are the CLI sentinels the [`Field`]
//! validates (never stored).
//!
//! [`Field`]: super::bitfield::Field

use super::bitfield::{FieldLabels, Flag, Role};
use strum::{Display, EnumIter, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Display, EnumString, EnumIter)]
#[strum(ascii_case_insensitive, serialize_all = "snake_case")]
pub enum Permission {
  All,
  Home,
  Media,
  Audio,
  Wayland,
  Xorg,
  DbusUser,
  DbusSystem,
  Udev,
  Usb,
  Input,
  Gpu,
  Network,
  Dev,
  Shm,
  Optical,
  None,
}

impl Flag for Permission {
  fn role(self) -> Role {
    let pos: u32 = match self {
      Permission::All => return Role::All,
      Permission::None => return Role::None,
      Permission::Home => 0,
      Permission::Media => 1,
      Permission::Audio => 2,
      Permission::Wayland => 3,
      Permission::Xorg => 4,
      Permission::DbusUser => 5,
      Permission::DbusSystem => 6,
      Permission::Udev => 7,
      Permission::Usb => 8,
      Permission::Input => 9,
      Permission::Gpu => 10,
      Permission::Network => 11,
      Permission::Dev => 12,
      Permission::Shm => 13,
      Permission::Optical => 14,
    };
    Role::Bit(1u64 << pos)
  }
}

/// The permissions field's sentinel error wording.
pub(in crate::reserved) const LABELS: FieldLabels = FieldLabels {
  none_err: "Invalid permission 'NONE'",
  all_err: "Permission 'all' should not be used with others",
};
