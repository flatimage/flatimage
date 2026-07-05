//! flatimage runtime library — shared by the `boot` binary and the portal /
//! janitor helpers.

pub mod common;
pub mod config;
pub mod desktop;
pub mod filesystems;
pub mod internal;
pub mod layer;
pub mod parser;
pub mod portal;
pub mod relocate;
pub mod reserved;
pub mod sandbox;
