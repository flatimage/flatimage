//! The layered filesystem stack: assembles the container's root from the
//! DwarFS layers and the writable upper.

pub mod controller;
pub mod mount;
pub mod registry;
pub mod roots;
