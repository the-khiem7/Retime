//! Apply: write the selected rows (WRT-1 to WRT-9, SAF-1 to SAF-7, JOB-1, JOB-2, JOB-4).
//!
//! For each selected row, in plan order:
//!
//! 1. the engine comes from the row (`PlanRow::engine`) and the exact fields are decided;
//! 2. the journal entry (old and new values, old file times, temp and backup paths) is appended
//!    and flushed before the first byte of the file is touched;
//! 3. a rewriting engine (ExifTool for images, `lofty` for audio) writes a temporary copy in the
//!    same folder, the copy is read back with a reader chain independent of the writer and
//!    compared within 1 second, and only then `ReplaceFileW` swaps it in; the native QuickTime
//!    engine patches the fixed-width fields in place and re-scans them;
//! 4. file times are set last, as the final operation on the file, to the name instant, or set
//!    back to the original times when the option is off (WRT-6, WRT-7, RTM-D31);
//! 5. exactly one `Outcome` per file; the cancel flag is checked between files, so a cancel never
//!    leaves a half-written file.
//!
//! A failed write leaves the original byte-identical: the original is never opened for writing by a
//! rewriting engine, and a failed in-place patch writes the original bytes back before it returns.
//! A dry run (`ApplyOptions::dry_run`) produces the same report and writes nothing, not even a
//! journal.

use crate::engine::exiftool::{self, Session};
use crate::engine::{audio, heif, qt};
use crate::error::{Error, Result};
use crate::filetimes::{self, FileTimes};
use crate::fsutil;
use crate::job::JobControl;
use crate::journal::{self, EntryStatus, Journal, JournalEntry, Op, RunHeader, TagChange};
use crate::kinds::Engine;
use crate::plan::{NameDate, Plan, PlanRow, RowStatus};
use crate::time::{self, Zone};
use crate::verify;
use crate::winfs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What happened to one file (JOB-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Written,
    Skipped,
    Unsupported,
    Failed(String),
    Cancelled,
}

impl Outcome {
    /// The status word of the report (RPT-2).
    pub fn label(&self) -> &'static str {
        match self {
            Outcome::Written => "Written",
            Outcome::Skipped => "Skipped",
            Outcome::Unsupported => "Unsupported",
            Outcome::Failed(_) => "Failed",
            Outcome::Cancelled => "Cancelled",
        }
    }
}

/// Options of an apply run.
#[derive(Debug, Clone)]
pub struct ApplyOptions {
    pub zone: Zone,
    /// Set creation, last-write and last-access times to the name instant (WRT-6, default on).
    /// Off restores the original times after a write (WRT-7).
    pub set_file_times: bool,
    /// Copy the original beside the file as `<name>_original<ext>` first (SAF-5, default off).
    pub backup_original: bool,
    /// Report what would be written and write nothing (PRV-6).
    pub dry_run: bool,
    /// The journal folder; `None` is `%LOCALAPPDATA%\Retime\journal`.
    pub journal_dir: Option<PathBuf>,
    /// The bundled `exiftool.exe`; `None` is searched with `exiftool::locate`.
    pub exiftool: Option<PathBuf>,
}

impl ApplyOptions {
    /// The defaults for `zone`: file times on, no backup copy, a real run, default journal folder.
    pub fn new(zone: Zone) -> Self {
        Self {
            zone,
            set_file_times: true,
            backup_original: false,
            dry_run: false,
            journal_dir: None,
            exiftool: None,
        }
    }
}

/// The outcome of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOutcome {
    /// The row in `Plan::rows`.
    pub index: usize,
    pub path: PathBuf,
    pub outcome: Outcome,
    pub engine: Engine,
    /// The `(field, old, new)` triples written, or to be written in a dry run (WRT-9).
    pub fields: Vec<(String, String, String)>,
    /// Warnings of the write: an unknown `Keys` shape, file times a volume rounded.
    pub warnings: Vec<String>,
    /// Extra ExifTool tries of a HEIF write (RTM-D40); zero for every other file.
    pub retries: u32,
    /// Extra tries of the replacement of the original after a transient error such as an indexer
    /// holding the file (RTM-D45); zero for most files.
    pub replace_retries: u32,
}

/// The result of a run: the run id that names the journal, and one outcome per selected file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    pub run_id: String,
    pub dry_run: bool,
    pub outcomes: Vec<FileOutcome>,
    /// Run-level warnings, for example too little free space on a volume (SAF-6).
    pub warnings: Vec<String>,
    /// The journal file of the run; `None` for a dry run.
    pub journal: Option<PathBuf>,
    /// The run stopped early because the cancel flag was set.
    pub cancelled: bool,
}

impl ApplyReport {
    /// Files written (or that a dry run would write).
    pub fn written(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|o| o.outcome == Outcome::Written)
            .count()
    }

    /// Files that failed.
    pub fn failed(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|o| matches!(o.outcome, Outcome::Failed(_)))
            .count()
    }

    /// Sets the row status of every processed row to its outcome (PRV-2); a dry run changes nothing.
    pub fn apply_to_plan(&self, plan: &mut Plan) {
        if self.dry_run {
            return;
        }
        for o in &self.outcomes {
            if let Some(r) = plan.rows.get_mut(o.index) {
                r.status = match o.outcome {
                    Outcome::Written => RowStatus::Written,
                    Outcome::Skipped => RowStatus::Skipped,
                    Outcome::Unsupported => RowStatus::Unsupported,
                    Outcome::Failed(_) => RowStatus::Failed,
                    Outcome::Cancelled => RowStatus::Cancelled,
                };
            }
        }
    }
}

/// The unique id of a run: UTC start time and 16 bits of the sub-second clock.
fn new_run_id(unix: i64, nanos: u32) -> String {
    match time::utc_wall(unix) {
        Ok(w) => format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z-{:04x}",
            w.year(),
            w.month(),
            w.day(),
            w.hour(),
            w.minute(),
            w.second(),
            nanos & 0xffff
        ),
        Err(_) => format!("run-{unix}-{:04x}", nanos & 0xffff),
    }
}

/// The path of the `_original` copy of `path` (SAF-5): `<stem>_original<.ext>` beside it.
pub fn backup_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match path.extension() {
        Some(e) => format!("{stem}_original.{}", e.to_string_lossy()),
        None => format!("{stem}_original"),
    };
    path.with_file_name(name)
}

fn rewrites(engine: Engine) -> bool {
    matches!(
        engine,
        Engine::ExifTool | Engine::Audio | Engine::AudioAndQuickTime
    )
}

/// The free-space warnings of SAF-6: for each volume, the largest file a rewriting engine has to
/// copy against the free bytes (the backup option doubles the need).
pub fn space_warnings(plan: &Plan, opts: &ApplyOptions) -> Vec<String> {
    use std::collections::BTreeMap;
    let mut need: BTreeMap<String, (u64, PathBuf)> = BTreeMap::new();
    for r in plan.rows.iter().filter(|r| r.will_write() && rewrites(r.engine)) {
        let root = r
            .file
            .path
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_uppercase())
            .unwrap_or_default();
        let size = r.file.size * if opts.backup_original { 2 } else { 1 };
        let e = need.entry(root).or_insert((0, r.file.path.clone()));
        if size > e.0 {
            *e = (size, r.file.path.clone());
        }
    }
    let mut out = Vec::new();
    for (root, (bytes, sample)) in need {
        if let Ok(free) = winfs::free_space(&sample) {
            if free < bytes {
                out.push(format!(
                    "volume {root} has {free} bytes free; the largest file to rewrite needs {bytes} bytes"
                ));
            }
        }
    }
    out
}

struct Run<'a> {
    opts: &'a ApplyOptions,
    run_id: String,
    journal: Option<Journal>,
    session: Option<Session>,
    exiftool_path: Option<PathBuf>,
    seq: u64,
}

/// A failed file: the reason, and whether the file may have changed before the failure.
struct Failure {
    reason: String,
    touched: bool,
}

impl Failure {
    fn clean(e: impl std::fmt::Display) -> Self {
        Self {
            reason: e.to_string(),
            touched: false,
        }
    }
}

struct Done {
    fields: Vec<(String, String, String)>,
    warnings: Vec<String>,
    retries: u32,
    replace_retries: u32,
}

impl Run<'_> {
    fn session(&mut self) -> std::result::Result<&mut Session, Failure> {
        self.session
            .as_mut()
            .ok_or_else(|| Failure::clean("the ExifTool session is not running"))
    }

    fn file(&mut self, idx: usize, row: &PlanRow) -> FileOutcome {
        let base = |outcome: Outcome, done: Option<Done>| {
            let (fields, warnings, retries, replace_retries) = done
                .map_or((Vec::new(), Vec::new(), 0, 0), |d| {
                    (d.fields, d.warnings, d.retries, d.replace_retries)
                });
            FileOutcome {
                index: idx,
                path: row.file.path.clone(),
                outcome,
                engine: row.engine,
                fields,
                warnings,
                retries,
                replace_retries,
            }
        };
        if !row.engine.writes_metadata() && !self.opts.set_file_times {
            return base(Outcome::Unsupported, None);
        }
        match self.write_row(row) {
            Ok(done) => base(Outcome::Written, Some(done)),
            Err(f) => base(Outcome::Failed(f.reason), None),
        }
    }

    fn write_row(&mut self, row: &PlanRow) -> std::result::Result<Done, Failure> {
        let Some(nd) = row.name_date else {
            return Err(Failure::clean("the row has no name date"));
        };
        let path = row.file.path.as_path();
        if !path.is_file() {
            return Err(Failure::clean("the file is missing"));
        }
        let times_old = FileTimes::read(path).map_err(Failure::clean)?;
        let (ops, mut warnings) = self.plan_ops(row, &nd)?;
        let dry = self.opts.dry_run;
        let engine = row.engine;
        let backup = (self.opts.backup_original && engine.writes_metadata()).then(|| backup_path(path));
        if let Some(b) = &backup {
            if b.exists() {
                return Err(Failure::clean(format!(
                    "the backup file {} already exists",
                    b.display()
                )));
            }
        }
        self.seq += 1;
        let entry = JournalEntry {
            seq: self.seq,
            path: path.to_path_buf(),
            engine: engine.as_str().to_string(),
            ops,
            temp: rewrites(engine).then(|| fsutil::temp_path(path, &self.run_id, self.seq, "w")),
            backup,
            times_old: times_old.ticks(),
            times_new: self.opts.set_file_times.then(|| FileTimes::all(nd.unix).ticks()),
        };
        let fields = entry.fields();
        if dry {
            return Ok(Done {
                fields,
                warnings,
                retries: 0,
                replace_retries: 0,
            });
        }
        if let Some(j) = self.journal.as_mut() {
            j.begin(&entry).map_err(Failure::clean)?;
        }
        let (retries, replace_retries) = match self.perform(row, &nd, &entry) {
            Ok(r) => r,
            Err(f) => {
                if let Some(t) = &entry.temp {
                    fsutil::remove_quietly(t);
                }
                if let Some(b) = &entry.backup {
                    fsutil::remove_quietly(b);
                }
                return Err(self.fail_entry(&entry, f));
            }
        };
        // File times are the last operation on the file (RTM-D31).
        let wanted = if self.opts.set_file_times {
            FileTimes::all(nd.unix)
        } else {
            times_old
        };
        warnings.extend(set_times_checked(path, &wanted));
        if let Some(j) = self.journal.as_mut() {
            if let Err(e) = j.end_with_counts(entry.seq, EntryStatus::Done, None, retries, replace_retries) {
                warnings.push(format!(
                    "the journal end record was not written ({e}); the next start rolls this file back"
                ));
            }
        }
        if retries > 0 {
            warnings.push(format!("ExifTool HEIF write retried {retries} times (RTM-D40)"));
        }
        if replace_retries > 0 {
            warnings.push(format!(
                "the file was busy in another program; the replacement was retried {replace_retries} times"
            ));
        }
        Ok(Done {
            fields,
            warnings,
            retries,
            replace_retries,
        })
    }

    /// Records the end of a failed file: rolls the file back when it may have changed, and closes
    /// the journal entry only when the file is known to hold its original values again.
    fn fail_entry(&mut self, entry: &JournalEntry, f: Failure) -> Failure {
        let mut reason = f.reason;
        let mut closed = true;
        if f.touched {
            let (r, session) = journal::rollback_entry(
                entry,
                &self.run_id,
                self.exiftool_path.as_deref(),
                self.session.take(),
            );
            self.session = session;
            if let Err(e) = r {
                reason = format!("{reason}; the rollback also failed: {e}");
                closed = false;
            }
        }
        if closed {
            if let Some(j) = self.journal.as_mut() {
                // A journal that cannot take the end record leaves the entry pending, and the next
                // start rolls it back (a no-op for an untouched file).
                if let Err(e) = j.end(entry.seq, EntryStatus::Failed, Some(&reason)) {
                    tracing::warn!(target: "retime::apply", error = %e, "cannot close a journal entry");
                }
            }
        }
        Failure {
            reason,
            touched: f.touched,
        }
    }

    fn plan_ops(
        &mut self,
        row: &PlanRow,
        nd: &NameDate,
    ) -> std::result::Result<(Vec<Op>, Vec<String>), Failure> {
        let path = row.file.path.as_path();
        let ext = row.file.ext.as_str();
        let mut ops = Vec::new();
        let mut warnings = Vec::new();
        let target = qt::Target {
            unix: nd.unix,
            wall: nd.wall,
            offset_seconds: nd.offset_seconds,
        };
        match row.engine {
            Engine::ExifTool => {
                let edits = exiftool::image_edits(
                    ext,
                    &time::format_exif(nd.wall),
                    &time::format_offset(nd.offset_seconds),
                );
                let names: Vec<String> = edits.iter().map(|(t, _)| t.clone()).collect();
                let olds: Vec<Option<String>> = if self.opts.dry_run {
                    vec![None; names.len()]
                } else {
                    let s = self.session()?;
                    exiftool::read_tags(s, path, &names)
                        .map_err(Failure::clean)?
                        .into_iter()
                        .map(|(_, v)| v)
                        .collect()
                };
                let tags = edits
                    .into_iter()
                    .zip(olds)
                    .map(|((tag, new), old)| TagChange { tag, old, new })
                    .collect();
                ops.push(Op::Exif { tags });
            }
            Engine::QuickTime | Engine::AudioAndQuickTime => {
                if row.engine == Engine::AudioAndQuickTime {
                    let change =
                        audio::plan(path, ext, &audio::date_text(nd.wall)).map_err(Failure::clean)?;
                    ops.push(Op::Audio { change });
                }
                let patch = qt::plan_patch(path, &target).map_err(Failure::clean)?;
                warnings.extend(patch.warnings.iter().cloned());
                ops.push(Op::Quicktime { patch });
            }
            Engine::Audio => {
                let change = audio::plan(path, ext, &audio::date_text(nd.wall)).map_err(Failure::clean)?;
                ops.push(Op::Audio { change });
            }
            Engine::FileTimesOnly => {}
        }
        Ok((ops, warnings))
    }

    fn perform(
        &mut self,
        row: &PlanRow,
        nd: &NameDate,
        entry: &JournalEntry,
    ) -> std::result::Result<(u32, u32), Failure> {
        let path = row.file.path.as_path();
        let ext = row.file.ext.as_str();
        if let Some(b) = &entry.backup {
            std::fs::copy(path, b).map_err(|e| Failure::clean(format!("cannot copy the backup: {e}")))?;
        }
        let opts = self.opts;
        let zone = &opts.zone;
        match row.engine {
            Engine::FileTimesOnly => Ok((0, 0)),
            Engine::QuickTime => {
                let Some(Op::Quicktime { patch }) = entry.ops.first() else {
                    return Err(Failure::clean("internal: the QuickTime patch is missing"));
                };
                qt::write_patch(path, patch).map_err(|e| Failure {
                    reason: e.to_string(),
                    touched: true,
                })?;
                verify::verify_with(path, ext, nd, zone, None).map_err(|e| Failure {
                    reason: e.to_string(),
                    touched: true,
                })?;
                Ok((0, 0))
            }
            Engine::ExifTool => {
                let temp = entry
                    .temp
                    .clone()
                    .ok_or_else(|| Failure::clean("internal: no temporary file"))?;
                let Some(Op::Exif { tags }) = entry.ops.first() else {
                    return Err(Failure::clean("internal: the tag list is missing"));
                };
                let edits: Vec<exiftool::Edit> =
                    tags.iter().map(|t| (t.tag.clone(), t.new.clone())).collect();
                let session = self.session()?;
                let (_, retries) =
                    exiftool::write_copy_retrying(session, path, &temp, &edits).map_err(|e| {
                        let mut f = Failure::clean(e);
                        if f.reason.contains(exiftool::ILOC_ERROR) {
                            f.reason =
                                format!("{} (after {} tries, RTM-D40)", f.reason, exiftool::ILOC_ATTEMPTS);
                        }
                        f
                    })?;
                if matches!(ext, "heic" | "heif" | "avif") {
                    // A write must move the image items without changing a byte of them (RTM-D40).
                    let same = heif::same_image_items(path, &temp).map_err(Failure::clean)?;
                    if !same {
                        return Err(Failure::clean(
                            "the image data of the written copy differs from the original",
                        ));
                    }
                }
                let names: Vec<String> = tags.iter().map(|t| t.tag.clone()).collect();
                let back = exiftool::read_tags(session, &temp, &names).map_err(Failure::clean)?;
                for (t, (_, got)) in tags.iter().zip(&back) {
                    let ok = match (&t.new, got) {
                        (Some(w), Some(g)) => exiftool::same_date_text(w, g),
                        (None, None) => true,
                        _ => false,
                    };
                    if !ok {
                        return Err(Failure::clean(format!(
                            "read-back of {} gave {:?}, expected {:?}",
                            t.tag, got, t.new
                        )));
                    }
                }
                verify::verify_with(&temp, ext, nd, zone, Some(session))
                    .and_then(|r| {
                        if r.ok {
                            Ok(())
                        } else {
                            Err(Error::VerifyFailed {
                                path: path.to_path_buf(),
                                reason: format!("the date read back differs by {} s", r.difference_seconds),
                            })
                        }
                    })
                    .map_err(Failure::clean)?;
                let busy = fsutil::replace_counted(path, &temp).map_err(Failure::clean)?;
                Ok((retries, busy))
            }
            Engine::Audio | Engine::AudioAndQuickTime => {
                let temp = entry
                    .temp
                    .clone()
                    .ok_or_else(|| Failure::clean("internal: no temporary file"))?;
                let Some(Op::Audio { change }) = entry.ops.first() else {
                    return Err(Failure::clean("internal: the audio change is missing"));
                };
                fsutil::copy_for_edit(path, &temp).map_err(Failure::clean)?;
                audio::write_to_copy(&temp, change).map_err(Failure::clean)?;
                if let Some(Op::Quicktime { patch }) = entry.ops.get(1) {
                    qt::write_patch(&temp, patch).map_err(Failure::clean)?;
                }
                let got = audio::read_date(&temp, change).map_err(Failure::clean)?;
                if !got
                    .as_deref()
                    .is_some_and(|g| exiftool::same_date_text(g, &change.new))
                {
                    return Err(Failure::clean(format!(
                        "read-back of the recording date gave {got:?}, expected {:?}",
                        change.new
                    )));
                }
                let r = verify::verify_with(&temp, ext, nd, zone, None).map_err(Failure::clean)?;
                if !r.ok {
                    return Err(Failure::clean(format!(
                        "the date read back differs by {} s",
                        r.difference_seconds
                    )));
                }
                let busy = fsutil::replace_counted(path, &temp).map_err(Failure::clean)?;
                Ok((0, busy))
            }
        }
    }
}

/// Sets the file times and reads them back. Returns warnings: a failure to set them, or values a
/// volume rounded (FAT keeps the last write time with 2-second resolution).
fn set_times_checked(path: &Path, wanted: &FileTimes) -> Vec<String> {
    if let Err(e) = filetimes::set(path, wanted) {
        return vec![format!("file times not set: {e}")];
    }
    match FileTimes::read(path) {
        Ok(got) => {
            let mut off = Vec::new();
            for (name, w, g) in [
                ("created", wanted.created, got.created),
                ("modified", wanted.modified, got.modified),
                ("accessed", wanted.accessed, got.accessed),
            ] {
                if w != g {
                    off.push(name);
                }
            }
            if off.is_empty() {
                Vec::new()
            } else {
                vec![format!("the volume stored the {} time inexactly", off.join(", "))]
            }
        }
        Err(e) => vec![format!("file times could not be read back: {e}")],
    }
}

/// Writes the selected rows of the plan, calling `on_file` after each file (index in the plan and
/// its outcome). Progress goes to `ctl`; cancel stops after the file in hand (JOB-2).
pub fn apply_with(
    plan: &Plan,
    opts: &ApplyOptions,
    ctl: &JobControl,
    on_file: &mut dyn FnMut(&FileOutcome),
) -> Result<ApplyReport> {
    let targets: Vec<usize> = plan
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.will_write())
        .map(|(i, _)| i)
        .collect();
    let started = jiff::Timestamp::now();
    let run_id = new_run_id(started.as_second(), started.subsec_nanosecond().unsigned_abs());
    let needs_exiftool = !opts.dry_run && targets.iter().any(|&i| plan.rows[i].engine == Engine::ExifTool);
    let (session, exiftool_path) = if needs_exiftool {
        let exe = match &opts.exiftool {
            Some(p) => p.clone(),
            None => exiftool::locate()?,
        };
        exiftool::check_version(&exe)?;
        (Some(Session::start(&exe)?), Some(exe))
    } else {
        (None, opts.exiftool.clone())
    };
    let journal = if opts.dry_run {
        None
    } else {
        let dir = journal::resolve_dir(opts.journal_dir.as_deref())?;
        Some(Journal::create(
            &dir,
            &RunHeader {
                version: journal::FORMAT_VERSION,
                run_id: run_id.clone(),
                started: started.as_second(),
                zone: opts.zone.name().to_string(),
                set_file_times: opts.set_file_times,
                backup_original: opts.backup_original,
            },
        )?)
    };
    let journal_path = journal.as_ref().map(|j| j.path().to_path_buf());
    let mut warnings = space_warnings(plan, opts);
    let mut run = Run {
        opts,
        run_id: run_id.clone(),
        journal,
        session,
        exiftool_path,
        seq: 0,
    };
    let total = targets.len();
    let total_bytes: u64 = targets.iter().map(|&i| plan.rows[i].file.size).sum();
    let mut bytes_done = 0u64;
    let clock = Instant::now();
    let mut outcomes = Vec::with_capacity(total);
    let mut cancelled = false;
    for (n, &idx) in targets.iter().enumerate() {
        let row = &plan.rows[idx];
        if ctl.is_cancelled() {
            cancelled = true;
            for &rest in &targets[n..] {
                let r = &plan.rows[rest];
                let o = FileOutcome {
                    index: rest,
                    path: r.file.path.clone(),
                    outcome: Outcome::Cancelled,
                    engine: r.engine,
                    fields: Vec::new(),
                    warnings: Vec::new(),
                    retries: 0,
                    replace_retries: 0,
                };
                on_file(&o);
                outcomes.push(o);
            }
            break;
        }
        ctl.report_apply(
            n,
            total,
            Some(&row.file.name),
            bytes_done,
            total_bytes,
            clock.elapsed(),
        );
        let o = run.file(idx, row);
        bytes_done += row.file.size;
        on_file(&o);
        outcomes.push(o);
    }
    ctl.report_apply(
        outcomes.len(),
        total,
        None,
        bytes_done,
        total_bytes,
        clock.elapsed(),
    );
    if let Some(s) = run.session.take() {
        // The session ends with the run; a failed close only means it already stopped.
        let _ = s.close();
    }
    if opts.dry_run {
        warnings.push("dry run: nothing was written".to_string());
    }
    Ok(ApplyReport {
        run_id,
        dry_run: opts.dry_run,
        outcomes,
        warnings,
        journal: journal_path,
        cancelled,
    })
}

/// Writes the selected rows of the plan (see the module documentation).
pub fn apply(plan: &Plan, opts: &ApplyOptions, ctl: &JobControl) -> Result<ApplyReport> {
    apply_with(plan, opts, ctl, &mut |_| {})
}
