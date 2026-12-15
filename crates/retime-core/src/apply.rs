//! Apply: write the selected rows (Phase 3).
//!
//! The types are final so the GUI and the command line can be written against them now.
//! `apply` returns `Error::NotImplemented` until Phase 3 adds the engines and the safe-write
//! pipeline. Phase 3 contract (WRT-1 to WRT-9, SAF-1 to SAF-7, JOB-1, JOB-2, JOB-4):
//!
//! 1. For each selected row, pick the engine from the row (`PlanRow::engine`).
//! 2. Append the journal entry before the first byte is touched (`journal`).
//! 3. Write to a temporary file (ExifTool, `lofty`) or patch in place (QuickTime), verify the
//!    result with `verify`, then replace the original.
//! 4. Set the file times last, after the last read of the file.
//! 5. Return exactly one `Outcome` per file; check the cancel flag between files.

use crate::error::{Error, Result};
use crate::job::JobControl;
use crate::plan::Plan;
use crate::time::Zone;
use std::path::PathBuf;

/// What happened to one file (JOB-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Written,
    Skipped,
    Unsupported,
    Failed(String),
    Cancelled,
}

/// Options of an apply run.
#[derive(Debug, Clone)]
pub struct ApplyOptions {
    pub zone: Zone,
    /// Set creation, last-write and last-access times to the name instant (WRT-6, default on).
    pub set_file_times: bool,
    /// Copy the original beside the file as `<name>_original<ext>` first (SAF-5, default off).
    pub backup_original: bool,
}

/// The outcome of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOutcome {
    pub path: PathBuf,
    pub outcome: Outcome,
}

/// The result of a run: the run id that names the journal, and one outcome per selected file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    pub run_id: String,
    pub outcomes: Vec<FileOutcome>,
}

/// Writes the selected rows of the plan. Not implemented before Phase 3.
pub fn apply(_plan: &Plan, _opts: &ApplyOptions, _ctl: &JobControl) -> Result<ApplyReport> {
    Err(Error::NotImplemented {
        what: "apply",
        phase: "Phase 3",
    })
}
