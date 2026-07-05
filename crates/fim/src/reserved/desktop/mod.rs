//! Desktop-integration reserved slots: manifest (JSON), icon (packed bytes),
//! and the `.desktop` / MIME-XML override text slots, vended together as the
//! [`DesktopStore`].

pub mod entry;
pub mod icon;
pub mod manifest;
pub mod mimetype;
pub mod store;

pub use store::DesktopStore;
