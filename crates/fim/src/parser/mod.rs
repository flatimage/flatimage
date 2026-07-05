//! CLI parsing and execution: argv resolves into a typed command, which
//! runs against the image.

pub mod cmd;
pub mod executor;
pub mod flags;
pub mod interface;
pub mod parser;
pub mod tokens;
