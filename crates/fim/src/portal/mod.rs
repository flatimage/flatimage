//! Host↔guest portal IPC: runs a command on the other side of the
//! PID-namespace boundary as if it were local. The portal binaries are
//! thin entrypoints over these modules.

pub mod child;
pub mod daemon;
pub mod dispatcher;
pub mod heartbeat;
pub mod listener;
pub mod message;
