//! Retime core library: scan, detect, read, plan, apply, journal. No UI and no console output.

pub mod apply;
pub mod detect;
pub mod engine;
pub mod error;
pub mod job;
pub mod journal;
pub mod kinds;
pub mod patterns;
pub mod pipeline;
pub mod plan;
pub mod read;
pub mod scan;
pub mod time;
pub mod verify;

pub use error::{Error, Result};

/// The crate version, shown by the window and the command line.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
