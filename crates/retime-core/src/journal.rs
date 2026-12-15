//! Undo journal (Phase 3).
//!
//! One JSON line per file is appended to `%LOCALAPPDATA%\Retime\journal\<run-id>.jsonl` before the
//! file is touched, with the path, the engine, the old and new values of every field and of the
//! three file times, and a status updated to `done` or `failed` (SAF-4). `undo` restores the old
//! values newest first; `recover` rolls back or reports the entries a crash left pending.
//! These functions return `Error::NotImplemented` until Phase 3.

use crate::error::{Error, Result};
use crate::job::JobControl;
use crate::kinds::Engine;
use std::path::PathBuf;

/// The state of one journal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    Pending,
    Done,
    Failed,
}

/// One journal line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub path: PathBuf,
    pub engine: Engine,
    pub status: EntryStatus,
    /// Old and new values per field, as `(field, old, new)` text triples.
    pub fields: Vec<(String, String, String)>,
}

/// What an undo did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoReport {
    pub restored: usize,
    pub failed: Vec<(PathBuf, String)>,
}

/// Restores the files of a run from its journal, newest entry first.
pub fn undo(_run_id: &str, _ctl: &JobControl) -> Result<UndoReport> {
    Err(Error::NotImplemented {
        what: "undo",
        phase: "Phase 3",
    })
}

/// Rolls back or reports the pending entries of interrupted runs (SAF-4, SAF-9).
pub fn recover(_ctl: &JobControl) -> Result<UndoReport> {
    Err(Error::NotImplemented {
        what: "journal recovery",
        phase: "Phase 3",
    })
}

/// The folder that holds the journals: `%LOCALAPPDATA%\Retime\journal`.
pub fn journal_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Retime").join("journal"))
}
