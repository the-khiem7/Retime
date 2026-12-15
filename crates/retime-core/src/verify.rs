//! Read-back verification of a written file (SAF-1, SAF-3).
//!
//! After a write, the file is read again with the reader chain of its format (the same readers the
//! plan uses, not the writer) and the parsed date must equal the intended instant within 1 second.
//! The check runs before the original is replaced and before file times are set, because the read
//! moves the access time.

use crate::engine::exiftool::{self, Session};
use crate::error::{Error, Result};
use crate::plan::NameDate;
use crate::read::{self, ReadOutcome};
use crate::time::Zone;
use std::path::Path;

/// Allowed distance between the intended and the read-back instant (SAF-1).
pub const TOLERANCE_SECONDS: i64 = 1;

/// The comparison of a read-back with the intended value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyReport {
    /// Seconds between the intended instant and the read-back one.
    pub difference_seconds: i64,
    pub ok: bool,
}

fn compare(path: &Path, outcome: &ReadOutcome, intended: &NameDate, zone: &Zone) -> Result<VerifyReport> {
    let fail = |reason: String| Error::VerifyFailed {
        path: path.to_path_buf(),
        reason,
    };
    if let Some(e) = &outcome.error {
        return Err(fail(format!("cannot read the file back: {e}")));
    }
    let Some(date) = &outcome.date else {
        return Err(fail("the file holds no date after the write".to_string()));
    };
    let Some(instant) = date.value.instant_in(zone)? else {
        return Err(fail(format!(
            "the date read back ('{}') has no time of day",
            date.raw
        )));
    };
    let difference_seconds = instant - intended.unix;
    Ok(VerifyReport {
        difference_seconds,
        ok: difference_seconds.abs() <= TOLERANCE_SECONDS,
    })
}

/// Reads `path` back and compares its date with `intended` within 1 second. `ext` selects the
/// reader chain; a format whose chain ends at ExifTool uses `session` (one is started when none
/// is given and the bundled ExifTool can be found).
pub fn verify_with(
    path: &Path,
    ext: &str,
    intended: &NameDate,
    zone: &Zone,
    session: Option<&mut Session>,
) -> Result<VerifyReport> {
    let outcome = match read::read_native_only(path, ext) {
        Some(o) => o,
        None => {
            let paths = [path.to_path_buf()];
            let mut own;
            let s = match session {
                Some(s) => s,
                None => {
                    own = Session::start(&exiftool::locate()?)?;
                    &mut own
                }
            };
            read::read_with_exiftool(s, &paths)
                .into_iter()
                .next()
                .unwrap_or_default()
        }
    };
    compare(path, &outcome, intended, zone)
}

/// Reads `path` back and compares its date with `intended` within 1 second.
pub fn verify_file(path: &Path, intended: &NameDate, zone: &Zone) -> Result<VerifyReport> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = crate::kinds::extension_of(&name)
        .unwrap_or_default()
        .to_ascii_lowercase();
    verify_with(path, &ext, intended, zone, None)
}
