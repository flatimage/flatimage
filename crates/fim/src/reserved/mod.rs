//! The 4 MiB reserved region embedded in the FlatImage binary: post-build
//! reconfiguration without rebuilding — every field (see [`layout`]) is
//! edited in place through a typed view from the [`Store`].

pub mod bindings;
pub mod bitfield;
pub mod boot;
pub mod capsules;
pub mod desktop;
pub mod environment;
pub mod layer_kinds;
pub mod options;
pub mod overlay;
pub mod permissions;
pub mod region;
pub mod root;
pub mod sandbox;
pub mod slot;
pub mod store;
pub mod unshare;

pub(in crate::reserved) use region::offset;
pub use region::{layout, Region, FIM_RESERVED_OFFSET};
pub use store::Store;
