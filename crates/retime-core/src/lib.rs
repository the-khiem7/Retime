//! Retime core library: scan, detect, read, plan, apply, journal. No UI and no console output.

pub mod detect;
pub mod error;
pub mod kinds;
pub mod patterns;
pub mod time;

pub use error::{Error, Result};

/// The crate version, shown by the window and the command line.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
