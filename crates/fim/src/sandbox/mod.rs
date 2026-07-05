//! The bubblewrap-backed sandbox: one isolated launch of the configured
//! program, from stored settings to a running bwrap.

pub mod args;
pub mod capsule;
pub mod host;
pub mod launch;
pub mod runtime;
pub mod types;
pub mod user;

pub use launch::Launch;
