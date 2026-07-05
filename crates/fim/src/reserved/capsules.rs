//! Host-userspace capsule bitfield (8 bytes). An enabled capsule brings a
//! slice of the host's userspace (the GPU stack, the audio stack) into the
//! sandbox at launch time via flatcapsule. Capsules layer on top of the
//! matching kernel-side
//! permission: `Permission::Gpu` exposes `/dev/dri` while `Capsule::Gpu`
//! brings the host's libGL/libvulkan/ld-linux closure; `Permission::Audio`
//! binds the host's pulse/pipewire sockets while `Capsule::Audio` brings the
//! host's libpulse/libasound/libpipewire client libs and the ALSA bridge
//! plugins.
//!
//! Bits are name-keyed: each capsule owns an explicitly assigned bit, so
//! adding a capsule never moves the existing bits.

use super::bitfield::{FieldLabels, Flag, Role};
use strum::{Display, EnumIter, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Display, EnumString, EnumIter)]
#[strum(ascii_case_insensitive, serialize_all = "snake_case")]
pub enum Capsule {
  All,
  Audio,
  Gpu,
  None,
}

impl Flag for Capsule {
  fn role(self) -> Role {
    match self {
      Capsule::All => Role::All,
      Capsule::None => Role::None,
      Capsule::Gpu => Role::Bit(1 << 0),
      Capsule::Audio => Role::Bit(1 << 1),
    }
  }
}

/// The capsules field's sentinel error wording.
pub(in crate::reserved) const LABELS: FieldLabels = FieldLabels {
  none_err: "Invalid capsule 'NONE'",
  all_err: "Capsule 'all' should not be used with others",
};
