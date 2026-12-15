//! `undo`: restore the files of an earlier run from its journal.

use crate::cli::UndoArgs;
use crate::common::{self, usage, Code, Mode};
use crate::prompt;
use crate::recover::journal_dir;
use crate::render::{emit, emit_json, note, SCHEMA_VERSION};
use anyhow::Result;
use retime_core::job::JobControl;
use retime_core::journal::{self, UndoOptions};
use retime_core::time::{self, Zone};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn started_text(unix: i64) -> String {
    Zone::utc().local(unix).map_or_else(
        |_| unix.to_string(),
        |l| format!("{} UTC", time::format_display(l.wall)),
    )
}

pub fn run(mode: &Mode, args: &UndoArgs, cancel: &Arc<AtomicBool>) -> Result<Code> {
    let dir = journal_dir(&args.journal)
        .ok_or_else(|| usage("no journal folder: LOCALAPPDATA is not set, pass --journal"))?;
    let runs = journal::list_runs(&dir)?;

    if args.list {
        if mode.json {
            let items: Vec<_> = runs
                .iter()
                .map(|r| json!({"run_id": r.run_id, "started": r.started, "files": r.files, "pending": r.pending}))
                .collect();
            emit_json(&json!({
                "schema": SCHEMA_VERSION,
                "command": "undo",
                "journal": dir.to_string_lossy(),
                "runs": items,
            }));
        } else if runs.is_empty() {
            emit(format!("No runs in {}", dir.display()));
        } else {
            for r in &runs {
                let pending = if r.pending > 0 {
                    format!(", {} unfinished", r.pending)
                } else {
                    String::new()
                };
                emit(format!(
                    "{}  {}  {} files{pending}",
                    r.run_id,
                    started_text(r.started),
                    r.files
                ));
            }
        }
        return Ok(Code::Success);
    }

    let run_id = match &args.run_id {
        Some(id) => {
            if !runs.iter().any(|r| &r.run_id == id) {
                return Err(usage(format!(
                    "no run '{id}' in {} (see: undo --list)",
                    dir.display()
                )));
            }
            id.clone()
        }
        None => runs
            .last()
            .map(|r| r.run_id.clone())
            .ok_or_else(|| usage(format!("no run to undo in {}", dir.display())))?,
    };

    // ExifTool is needed only for image runs; a missing one then fails that file with its reason.
    let exe = common::require_exiftool().ok();
    let opts = UndoOptions {
        journal_dir: args.journal.journal.clone(),
        exiftool: exe,
    };
    let ctl = JobControl::new().with_cancel_flag(Arc::clone(cancel));
    let report = journal::undo_with(&opts, &run_id, &ctl)?;
    let cancelled = cancel.load(Ordering::Relaxed);
    let delete = !report.stale_temps.is_empty()
        && (args.yes
            || (prompt::interactive() && !mode.json && prompt::ask("Delete the leftover temporary files?")));
    let deleted = if delete {
        journal::remove_stale_temps(&report.stale_temps)
    } else {
        0
    };

    if mode.json {
        emit_json(&json!({
            "schema": SCHEMA_VERSION,
            "command": "undo",
            "run_id": run_id,
            "cancelled": cancelled,
            "restored": report.restored,
            "skipped": report.skipped,
            "failed": report.failed.iter()
                .map(|(p, why)| json!({"path": p.to_string_lossy(), "message": why}))
                .collect::<Vec<_>>(),
            "stale_temps": report.stale_temps.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "stale_temps_deleted": deleted,
        }));
    } else {
        emit(format!(
            "Restored {} files, skipped {}, failed {}",
            report.restored,
            report.skipped,
            report.failed.len()
        ));
        if !mode.quiet {
            for (p, why) in &report.failed {
                emit(format!("  {}: {why}", p.display()));
            }
            if !report.stale_temps.is_empty() {
                note(format!(
                    "{} temporary file(s) left by an interrupted run; {deleted} deleted",
                    report.stale_temps.len()
                ));
            }
            if cancelled {
                emit("Cancelled: the files not yet restored were left as they were.");
            }
        }
    }
    Ok(if cancelled {
        Code::Cancelled
    } else if report.failed.is_empty() {
        Code::Success
    } else {
        Code::SomeFailed
    })
}
