//! Read-back verification of a written file (SAF-1, SAF-3). Implemented in Phase 3.
//!
//! After a write, the file is read again and the parsed date must equal the intended instant
//! within 1 second. The check runs before the original is replaced and before file times are
//! set, because the read moves the access time.

use crate::error::{Error, Result};
use crate::plan::NameDate;
use crate::time::Zone;
use std::path::Path;

/// The comparison of a read-back with the intended value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyReport {
    /// Seconds between the intended instant and the read-back one.
    pub difference_seconds: i64,
    pub ok: bool,
}

/// Reads `path` back and compares its date with `intended` within 1 second.
pub fn verify_file(_path: &Path, _intended: &NameDate, _zone: &Zone) -> Result<VerifyReport> {
    Err(Error::NotImplemented {
        what: "verify",
        phase: "Phase 3",
    })
}
