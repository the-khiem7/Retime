//! Undo journal (SAF-4, SAF-5, SAF-9).
//!
//! One run is one file `<run-id>.jsonl` in `%LOCALAPPDATA%\Retime\journal`. Every line is a JSON
//! record:
//!
//! - `run`: the header (run id, start time, zone name, options);
//! - `begin`: one per file, appended and flushed to disk (`sync_data`) **before** the file is
//!   touched. It holds the path, the engine, the old and new value of every field (the
//!   `ops`), the three old file times, the temporary and backup paths;
//! - `end`: the outcome of the file (`done`, `failed` with nothing left changed, `rolled_back`);
//! - `undo`: the result of one undo of a file.
//!
//! A `begin` with no `end` is a file an interrupted run may have changed. `recover` rolls those
//! back at the next start. `undo` restores the old values of a whole run, newest file first,
//! then the old file times (RTM-D31 order: content first, times last). A torn last line, left by
//! a crash while it was written, is ignored: its file was not touched yet.
//!
//! Content is restored from values, not from copies: the tags of an image or audio file are
//! written back through a temporary copy (temp, verify, replace), the QuickTime atoms are written
//! back in place. A file whose current value is neither the old nor the new one has changed since
//! the run and is refused (`Changed`), so an undo never overwrites foreign edits. With the
//! `_original` backup option on, the backup copy is the source of the restore.

use crate::engine::exiftool::{self, Session};
use crate::engine::{audio, qt};
use crate::error::{Error, Result};
use crate::filetimes::{self, FileTimes};
use crate::fsutil;
use crate::job::{JobControl, Stage};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// The journal format revision written in the header.
pub const FORMAT_VERSION: u32 = 1;

/// The state of one journaled file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    /// Begun with no end: an interrupted run may have changed the file.
    Pending,
    /// Written and kept.
    Done,
    /// The write failed and nothing is left changed.
    Failed,
    /// An interrupted write was rolled back at the next start.
    RolledBack,
    /// Restored by an undo.
    Undone,
}

/// One tag edit of an ExifTool write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagChange {
    pub tag: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// One change to the content of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Op {
    /// Image tags written by ExifTool.
    Exif { tags: Vec<TagChange> },
    /// The in-place QuickTime patch with the original values.
    Quicktime { patch: qt::Patch },
    /// The audio tag date written by `lofty`.
    Audio { change: audio::AudioChange },
}

/// The header line of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunHeader {
    pub version: u32,
    pub run_id: String,
    /// Start of the run, Unix seconds.
    pub started: i64,
    pub zone: String,
    pub set_file_times: bool,
    pub backup_original: bool,
}

/// One journal entry as written before the file is touched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub seq: u64,
    pub path: PathBuf,
    /// The engine name of `Engine::as_str`.
    pub engine: String,
    pub ops: Vec<Op>,
    /// The temporary file of a rewriting engine, deleted by the run (listed when a crash left it).
    pub temp: Option<PathBuf>,
    /// The `_original` copy made before the write (SAF-5).
    pub backup: Option<PathBuf>,
    /// The file times before the run, as Windows ticks (created, modified, accessed).
    pub times_old: [u64; 3],
    /// The file times the run sets, when it sets them.
    pub times_new: Option<[u64; 3]>,
}

impl JournalEntry {
    /// The `(field, old, new)` text triples of the entry, the exact set of fields written (WRT-9).
    pub fn fields(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        let none = || "(none)".to_string();
        for op in &self.ops {
            match op {
                Op::Exif { tags } => {
                    for t in tags {
                        out.push((
                            t.tag.clone(),
                            t.old.clone().unwrap_or_else(none),
                            t.new.clone().unwrap_or_else(none),
                        ));
                    }
                }
                Op::Quicktime { patch } => {
                    for f in &patch.fields {
                        out.push((
                            format!("{:?}", f.kind).to_lowercase(),
                            format!("{}/{}", f.old_creation, f.old_modification),
                            patch.new_seconds.to_string(),
                        ));
                    }
                    if let Some(k) = &patch.keys {
                        out.push(("keys:creationdate".to_string(), k.old.clone(), k.new.clone()));
                    }
                }
                Op::Audio { change } => out.push((
                    format!("{}:recordingdate", change.tag_type.to_lowercase()),
                    change.old.clone().unwrap_or_else(none),
                    change.new.clone(),
                )),
            }
        }
        if let Some(n) = self.times_new {
            out.push((
                "file times".to_string(),
                format!(
                    "{}/{}/{}",
                    self.times_old[0], self.times_old[1], self.times_old[2]
                ),
                format!("{}/{}/{}", n[0], n[1], n[2]),
            ));
        }
        out
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Line {
    Run(RunHeader),
    Begin(JournalEntry),
    End {
        seq: u64,
        status: String,
        message: Option<String>,
        /// Extra ExifTool tries of a HEIF write (RTM-D40).
        #[serde(default, skip_serializing_if = "is_zero")]
        retries: u32,
        /// Extra tries of the file replacement after a transient error (RTM-D45).
        #[serde(default, skip_serializing_if = "is_zero")]
        replace_retries: u32,
    },
    Undo {
        seq: u64,
        ok: bool,
        message: Option<String>,
    },
}

/// A journaled file with its folded state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedEntry {
    pub entry: JournalEntry,
    pub status: EntryStatus,
    pub message: Option<String>,
    /// Extra ExifTool tries of a HEIF write (RTM-D40).
    pub retries: u32,
    /// Extra tries of the file replacement after a transient error (RTM-D45).
    pub replace_retries: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// A whole journal file read back.
#[derive(Debug, Clone)]
pub struct RunLog {
    pub header: RunHeader,
    pub entries: Vec<LoggedEntry>,
    pub path: PathBuf,
}

/// The folder that holds the journals: `%LOCALAPPDATA%\Retime\journal`.
pub fn journal_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Retime").join("journal"))
}

fn dir_or_default(dir: Option<&Path>) -> Result<PathBuf> {
    match dir {
        Some(d) => Ok(d.to_path_buf()),
        None => journal_dir().ok_or_else(|| Error::Journal("LOCALAPPDATA is not set".to_string())),
    }
}

fn run_file(dir: &Path, run_id: &str) -> PathBuf {
    dir.join(format!("{run_id}.jsonl"))
}

fn jerr(path: &Path, e: impl std::fmt::Display) -> Error {
    Error::Journal(format!("{}: {e}", path.display()))
}

/// The writer of one run.
#[derive(Debug)]
pub struct Journal {
    file: File,
    path: PathBuf,
}

impl Journal {
    /// Creates the journal file of a run in `dir` and writes the header.
    pub fn create(dir: &Path, header: &RunHeader) -> Result<Journal> {
        std::fs::create_dir_all(dir).map_err(|e| jerr(dir, e))?;
        let path = run_file(dir, &header.run_id);
        let file = OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(&path)
            .map_err(|e| jerr(&path, e))?;
        let mut j = Journal { file, path };
        j.write(&Line::Run(header.clone()), true)?;
        Ok(j)
    }

    /// Opens an existing journal to append records (undo, recovery).
    pub fn open_append(path: &Path) -> Result<Journal> {
        let file = OpenOptions::new()
            .append(true)
            .open(path)
            .map_err(|e| jerr(path, e))?;
        Ok(Journal {
            file,
            path: path.to_path_buf(),
        })
    }

    /// The path of the journal file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn write(&mut self, line: &Line, sync: bool) -> Result<()> {
        let mut text = serde_json::to_string(line).map_err(|e| jerr(&self.path, e))?;
        text.push('\n');
        self.file
            .write_all(text.as_bytes())
            .and_then(|()| self.file.flush())
            .map_err(|e| jerr(&self.path, e))?;
        if sync {
            self.file.sync_data().map_err(|e| jerr(&self.path, e))?;
        }
        Ok(())
    }

    /// Appends the entry of a file and flushes it to disk. Call it before the file is touched.
    pub fn begin(&mut self, entry: &JournalEntry) -> Result<()> {
        self.write(&Line::Begin(entry.clone()), true)
    }

    /// Records how a file ended. Not synced: a lost end record makes the next start roll the file
    /// back, which is the safe direction.
    pub fn end(&mut self, seq: u64, status: EntryStatus, message: Option<&str>) -> Result<()> {
        self.end_with_retries(seq, status, message, 0)
    }

    /// `end` with the number of extra ExifTool tries the write needed (RTM-D40).
    pub fn end_with_retries(
        &mut self,
        seq: u64,
        status: EntryStatus,
        message: Option<&str>,
        retries: u32,
    ) -> Result<()> {
        self.end_with_counts(seq, status, message, retries, 0)
    }

    /// `end_with_retries` with the extra tries of the file replacement (RTM-D45).
    pub fn end_with_counts(
        &mut self,
        seq: u64,
        status: EntryStatus,
        message: Option<&str>,
        retries: u32,
        replace_retries: u32,
    ) -> Result<()> {
        let s = match status {
            EntryStatus::Done => "done",
            EntryStatus::RolledBack => "rolled_back",
            _ => "failed",
        };
        self.write(
            &Line::End {
                seq,
                status: s.to_string(),
                message: message.map(str::to_string),
                retries,
                replace_retries,
            },
            false,
        )
    }

    fn undo_record(&mut self, seq: u64, ok: bool, message: Option<&str>) -> Result<()> {
        self.write(
            &Line::Undo {
                seq,
                ok,
                message: message.map(str::to_string),
            },
            true,
        )
    }
}

/// Reads a journal file and folds its records into one state per file.
pub fn read_log(path: &Path) -> Result<RunLog> {
    let file = File::open(path).map_err(|e| jerr(path, e))?;
    let mut header = None;
    let mut entries: Vec<LoggedEntry> = Vec::new();
    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        // A torn last line from a crash is ignored; nothing was changed for it yet.
        let Ok(rec) = serde_json::from_str::<Line>(&line) else {
            tracing::warn!(target: "retime::journal", path = %path.display(), "ignored an unreadable journal line");
            continue;
        };
        match rec {
            Line::Run(h) => header = Some(h),
            Line::Begin(e) => entries.push(LoggedEntry {
                entry: e,
                status: EntryStatus::Pending,
                message: None,
                retries: 0,
                replace_retries: 0,
            }),
            Line::End {
                seq,
                status,
                message,
                retries,
                replace_retries,
            } => {
                if let Some(l) = entries.iter_mut().rev().find(|l| l.entry.seq == seq) {
                    l.status = match status.as_str() {
                        "done" => EntryStatus::Done,
                        "rolled_back" => EntryStatus::RolledBack,
                        _ => EntryStatus::Failed,
                    };
                    l.message = message;
                    l.retries = retries;
                    l.replace_retries = replace_retries;
                }
            }
            Line::Undo { seq, ok, message } => {
                if let Some(l) = entries.iter_mut().rev().find(|l| l.entry.seq == seq) {
                    if ok {
                        l.status = EntryStatus::Undone;
                    }
                    l.message = message;
                }
            }
        }
    }
    let header = header.ok_or_else(|| Error::Journal(format!("{}: no run header", path.display())))?;
    Ok(RunLog {
        header,
        entries,
        path: path.to_path_buf(),
    })
}

/// A run in the journal folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    pub run_id: String,
    pub started: i64,
    pub files: usize,
    pub pending: usize,
}

/// Lists the runs of a journal folder, oldest first.
pub fn list_runs(dir: &Path) -> Result<Vec<RunSummary>> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Ok(out);
    };
    for item in rd.flatten() {
        let p = item.path();
        if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(log) = read_log(&p) else { continue };
        out.push(RunSummary {
            run_id: log.header.run_id,
            started: log.header.started,
            files: log.entries.len(),
            pending: log
                .entries
                .iter()
                .filter(|e| e.status == EntryStatus::Pending)
                .count(),
        });
    }
    out.sort_by(|a, b| a.started.cmp(&b.started).then(a.run_id.cmp(&b.run_id)));
    Ok(out)
}

/// Options of an undo or a recovery.
#[derive(Debug, Clone, Default)]
pub struct UndoOptions {
    /// The journal folder; `None` is `%LOCALAPPDATA%\Retime\journal`.
    pub journal_dir: Option<PathBuf>,
    /// The bundled `exiftool.exe`; `None` is searched with `exiftool::locate`.
    pub exiftool: Option<PathBuf>,
}

/// What an undo or a recovery did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoReport {
    /// Files put back.
    pub restored: usize,
    /// Files already restored or never changed (entries that failed cleanly, or were undone).
    pub skipped: usize,
    /// Files that could not be put back, with the reason.
    pub failed: Vec<(PathBuf, String)>,
    /// Temporary files an interrupted run left behind (SAF-9); delete them with `remove_stale_temps`
    /// after the user confirms.
    pub stale_temps: Vec<PathBuf>,
}

/// Deletes the stale temporary files listed by a recovery. Call only after the user confirmed.
pub fn remove_stale_temps(paths: &[PathBuf]) -> usize {
    let mut n = 0;
    for p in paths {
        if p.exists() {
            fsutil::remove_quietly(p);
            if !p.exists() {
                n += 1;
            }
        }
    }
    n
}

/// Puts back what an entry changed. Idempotent: a value that already holds the old text stays.
struct Rollback {
    exiftool: Option<PathBuf>,
    session: Option<Session>,
    run_id: String,
}

impl Rollback {
    fn session(&mut self) -> Result<&mut Session> {
        if self.session.is_none() {
            let exe = match &self.exiftool {
                Some(p) => p.clone(),
                None => exiftool::locate()?,
            };
            self.session = Some(Session::start(&exe)?);
        }
        self.session
            .as_mut()
            .ok_or_else(|| Error::ExifToolProcess("no session".to_string()))
    }

    fn entry(&mut self, e: &JournalEntry) -> Result<()> {
        if !e.path.exists() {
            return Err(Error::Io {
                path: e.path.clone(),
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "the file no longer exists"),
            });
        }
        let restored_from_backup = match &e.backup {
            Some(b) if b.is_file() && !e.ops.is_empty() => {
                self.restore_backup(e, b)?;
                true
            }
            _ => false,
        };
        if !restored_from_backup {
            for op in e.ops.iter().rev() {
                match op {
                    Op::Quicktime { patch } => qt::revert_patch(&e.path, patch)?,
                    Op::Exif { tags } => self.exif(e, tags)?,
                    Op::Audio { change } => self.audio(e, change)?,
                }
            }
        }
        // File times last, after the last read and write of the file (RTM-D31).
        filetimes::set(&e.path, &FileTimes::from_ticks(e.times_old))
    }

    fn restore_backup(&mut self, e: &JournalEntry, backup: &Path) -> Result<()> {
        let temp = fsutil::temp_path(&e.path, &self.run_id, e.seq, "undo");
        fsutil::remove_quietly(&temp);
        let result = fsutil::copy_for_edit(backup, &temp).and_then(|()| fsutil::replace(&e.path, &temp));
        if result.is_err() {
            fsutil::remove_quietly(&temp);
        }
        result
    }

    fn exif(&mut self, e: &JournalEntry, tags: &[TagChange]) -> Result<()> {
        let names: Vec<String> = tags.iter().map(|t| t.tag.clone()).collect();
        let current = exiftool::read_tags(self.session()?, &e.path, &names)?;
        let mut revert = Vec::new();
        for (t, (_, cur)) in tags.iter().zip(&current) {
            let eq = |a: &Option<String>, b: &Option<String>| match (a, b) {
                (Some(x), Some(y)) => exiftool::same_date_text(x, y),
                (None, None) => true,
                _ => false,
            };
            if eq(cur, &t.old) {
                continue;
            }
            if eq(cur, &t.new) {
                revert.push((t.tag.clone(), t.old.clone()));
            } else {
                return Err(Error::Changed {
                    path: e.path.clone(),
                    reason: format!("{} holds neither the old nor the new value", t.tag),
                });
            }
        }
        if revert.is_empty() {
            return Ok(());
        }
        let temp = fsutil::temp_path(&e.path, &self.run_id, e.seq, "undo");
        fsutil::remove_quietly(&temp);
        let result = (|| -> Result<()> {
            exiftool::write_copy(self.session()?, &e.path, &temp, &revert)?;
            let names: Vec<String> = revert.iter().map(|(t, _)| t.clone()).collect();
            let back = exiftool::read_tags(self.session()?, &temp, &names)?;
            for ((_, want), (tag, got)) in revert.iter().zip(&back) {
                let ok = match (want, got) {
                    (Some(a), Some(b)) => exiftool::same_date_text(a, b),
                    (None, None) => true,
                    _ => false,
                };
                if !ok {
                    return Err(Error::VerifyFailed {
                        path: e.path.clone(),
                        reason: format!("{tag} did not read back as the original value"),
                    });
                }
            }
            fsutil::replace(&e.path, &temp)
        })();
        if result.is_err() {
            fsutil::remove_quietly(&temp);
        }
        result
    }

    fn audio(&mut self, e: &JournalEntry, change: &audio::AudioChange) -> Result<()> {
        let current = audio::read_date(&e.path, change)?;
        let same = |a: &Option<String>, b: &Option<String>| match (a, b) {
            (Some(x), Some(y)) => exiftool::same_date_text(x, y),
            (None, None) => true,
            _ => false,
        };
        let is_old = change.tag_existed && same(&current, &change.old);
        let is_new = same(&current, &Some(change.new.clone()));
        if is_old && !is_new {
            return Ok(());
        }
        if !is_new && !is_old {
            // A tag the write created and that is already gone also counts as restored.
            if !change.tag_existed && current.is_none() {
                return Ok(());
            }
            return Err(Error::Changed {
                path: e.path.clone(),
                reason: "the recording date holds neither the old nor the new value".to_string(),
            });
        }
        let temp = fsutil::temp_path(&e.path, &self.run_id, e.seq, "undo");
        fsutil::remove_quietly(&temp);
        let result = fsutil::copy_for_edit(&e.path, &temp)
            .and_then(|()| audio::restore_in_copy(&temp, change))
            .and_then(|()| fsutil::replace(&e.path, &temp));
        if result.is_err() {
            fsutil::remove_quietly(&temp);
        }
        result
    }

    fn finish(mut self) {
        if let Some(s) = self.session.take() {
            // The session ends with the work; a failed close only means it already stopped.
            let _ = s.close();
        }
    }
}

/// Rolls one entry back; used by undo, by recovery and by a run that failed after changing a file.
/// Returns `Ok(())` when the file holds its original values afterwards.
pub(crate) fn rollback_entry(
    e: &JournalEntry,
    run_id: &str,
    exiftool_path: Option<&Path>,
    session: Option<Session>,
) -> (Result<()>, Option<Session>) {
    let mut rb = Rollback {
        exiftool: exiftool_path.map(Path::to_path_buf),
        session,
        run_id: run_id.to_string(),
    };
    let r = rb.entry(e);
    (r, rb.session.take())
}

/// Restores the files of a run from its journal, newest entry first (SAF-4).
pub fn undo_with(opts: &UndoOptions, run_id: &str, ctl: &JobControl) -> Result<UndoReport> {
    let dir = dir_or_default(opts.journal_dir.as_deref())?;
    let log = read_log(&run_file(&dir, run_id))?;
    let mut journal = Journal::open_append(&log.path)?;
    let mut rb = Rollback {
        exiftool: opts.exiftool.clone(),
        session: None,
        run_id: format!("{run_id}-u"),
    };
    let mut report = UndoReport::default();
    let total = log.entries.len();
    for (n, l) in log.entries.iter().rev().enumerate() {
        if ctl.is_cancelled() {
            break;
        }
        ctl.report(
            Stage::Apply,
            n,
            total,
            l.entry.path.file_name().and_then(|f| f.to_str()),
        );
        match l.status {
            EntryStatus::Done | EntryStatus::Pending => {}
            _ => {
                report.skipped += 1;
                continue;
            }
        }
        match rb.entry(&l.entry) {
            Ok(()) => {
                journal.undo_record(l.entry.seq, true, None)?;
                report.restored += 1;
            }
            Err(e) => {
                journal.undo_record(l.entry.seq, false, Some(&e.to_string()))?;
                report.failed.push((l.entry.path.clone(), e.to_string()));
            }
        }
    }
    rb.finish();
    Ok(report)
}

/// Restores the files of a run from the default journal folder.
pub fn undo(run_id: &str, ctl: &JobControl) -> Result<UndoReport> {
    undo_with(&UndoOptions::default(), run_id, ctl)
}

/// Rolls back the entries interrupted runs left pending and lists the temporary files they left
/// (SAF-4, SAF-9). Each rolled-back entry gets an `end` record, so a second call finds nothing.
pub fn recover_with(opts: &UndoOptions, ctl: &JobControl) -> Result<UndoReport> {
    let dir = dir_or_default(opts.journal_dir.as_deref())?;
    let mut report = UndoReport::default();
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Ok(report);
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|i| i.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jsonl"))
        .collect();
    files.sort();
    let mut rb = Rollback {
        exiftool: opts.exiftool.clone(),
        session: None,
        run_id: "recover".to_string(),
    };
    for file in files {
        let Ok(log) = read_log(&file) else { continue };
        let mut journal = None;
        for l in log.entries.iter().rev() {
            if let Some(t) = &l.entry.temp {
                if t.exists() && l.status != EntryStatus::Undone {
                    report.stale_temps.push(t.clone());
                }
            }
            if l.status != EntryStatus::Pending {
                continue;
            }
            if ctl.is_cancelled() {
                rb.finish();
                return Ok(report);
            }
            let j = match &mut journal {
                Some(j) => j,
                None => journal.insert(Journal::open_append(&file)?),
            };
            match rb.entry(&l.entry) {
                Ok(()) => {
                    j.end(
                        l.entry.seq,
                        EntryStatus::RolledBack,
                        Some("rolled back after an interrupted run"),
                    )?;
                    report.restored += 1;
                }
                Err(e) => report.failed.push((l.entry.path.clone(), e.to_string())),
            }
        }
    }
    rb.finish();
    Ok(report)
}

/// Rolls back the pending entries of the default journal folder.
pub fn recover(ctl: &JobControl) -> Result<UndoReport> {
    recover_with(&UndoOptions::default(), ctl)
}

/// The journal folder to use for `dir`.
pub(crate) fn resolve_dir(dir: Option<&Path>) -> Result<PathBuf> {
    dir_or_default(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_torn_last_line_is_ignored() {
        let d = std::env::temp_dir().join("retime-journal-unit").join("torn");
        let _ = std::fs::remove_dir_all(&d);
        let header = RunHeader {
            version: FORMAT_VERSION,
            run_id: "r1".into(),
            started: 1,
            zone: "UTC".into(),
            set_file_times: true,
            backup_original: false,
        };
        let j = Journal::create(&d, &header).expect("create");
        let path = j.path().to_path_buf();
        drop(j);
        let mut f = OpenOptions::new().append(true).open(&path).expect("open");
        f.write_all(b"{\"t\":\"begin\",\"seq\":1,\"pa").expect("torn");
        let log = read_log(&path).expect("read");
        assert_eq!(log.header.run_id, "r1");
        assert!(log.entries.is_empty());
    }

    #[test]
    fn the_field_list_names_every_written_field() {
        let e = JournalEntry {
            seq: 1,
            path: PathBuf::from("a.jpg"),
            engine: "exiftool".into(),
            ops: vec![Op::Exif {
                tags: vec![TagChange {
                    tag: "EXIF:DateTimeOriginal".into(),
                    old: None,
                    new: Some("2025:01:05 22:07:23".into()),
                }],
            }],
            temp: None,
            backup: None,
            times_old: [1, 2, 3],
            times_new: Some([4, 5, 6]),
        };
        let f = e.fields();
        assert_eq!(f.len(), 2);
        assert_eq!(
            f[0],
            (
                "EXIF:DateTimeOriginal".into(),
                "(none)".into(),
                "2025:01:05 22:07:23".into()
            )
        );
        assert_eq!(f[1].0, "file times");
    }
}
