//! The single source of truth for the runtime's configuration. All path
//! topology is defined in this module and nowhere else; the tests in
//! `factory.rs` enforce it.

mod exports;
mod factory;
mod flags;
mod fuse;
mod host;
pub mod logs;
mod paths;
mod portal;
mod xdg;

pub use factory::{Config, DaemonPair, FlatImage, Logs};
pub use flags::Flags;
pub use fuse::Fuse;
pub use host::{Guest, Host};
pub use paths::{Bin, Dir, File, Naming, Paths, Scratch};
pub use portal::{CommandFifos, Portal};
pub use xdg::{IconPaths, Xdg};
