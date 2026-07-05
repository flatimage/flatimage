//! XDG desktop integration: keeps the host's desktop state aligned with
//! the slots stored in the binary.

mod artifacts;
mod entry;
mod icon;
mod integrations;
mod manifest;
mod mime;
mod reconciler;

pub use artifacts::Artifacts;
pub use entry::Entry;
pub use icon::Icons;
pub use integrations::Integrations;
pub use manifest::Manifest;
pub use mime::{MimeDatabase, Mimetype};
pub use reconciler::Reconciler;
