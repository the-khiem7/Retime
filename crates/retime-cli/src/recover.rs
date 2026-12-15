//! Offer to roll back an interrupted run at the start of `apply` (SAF-4, SAF-9), like the window.

use crate::cli::{JournalArgs, RecoverArgs};
use crate::common::Mode;
use crate::prompt;
use crate::render::note;
use anyhow::Result;
use retime_core::job::JobControl;
use retime_core::journal::{self, UndoOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// The journal folder of the arguments, or the default one.
pub fn journal_dir(args: &JournalArgs) -> Option<PathBuf> {
    args.journal.clone().or_else(journal::journal_dir)
}

/// Looks for runs with unfinished files. With `--recover` it rolls them back, with `--no-recover`
/// it does nothing, on a terminal it asks (default No), otherwise it prints a note and leaves them.
/// Stale temporary files are deleted only after a yes, or with `assume_yes`.
pub fn offer(
    mode: &Mode,
    journal_args: &JournalArgs,
    recover: &RecoverArgs,
    exe: &Path,
    cancel: &Arc<AtomicBool>,
    assume_yes: bool,
) -> Result<()> {
    if recover.no_recover {
        return Ok(());
    }
    let Some(dir) = journal_dir(journal_args) else {
        return Ok(());
    };
    let pending: Vec<_> = journal::list_runs(&dir)?
        .into_iter()
        .filter(|r| r.pending > 0)
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let files: usize = pending.iter().map(|r| r.pending).sum();
    let interactive = prompt::interactive();
    let go = if recover.recover {
        true
    } else if interactive && !mode.json {
        prompt::ask(&format!(
            "{} interrupted run(s) left {files} file(s) unfinished. Roll them back now?",
            pending.len()
        ))
    } else {
        note(format!(
            "note: {} interrupted run(s) left {files} file(s) unfinished; run again with --recover to roll them back, or --no-recover to hide this note",
            pending.len()
        ));
        false
    };
    if !go {
        return Ok(());
    }
    let ctl = JobControl::new().with_cancel_flag(Arc::clone(cancel));
    let opts = UndoOptions {
        journal_dir: journal_args.journal.clone(),
        exiftool: Some(exe.to_path_buf()),
    };
    let report = journal::recover_with(&opts, &ctl)?;
    note(format!(
        "Rolled back {} file(s) of interrupted runs; {} could not be rolled back.",
        report.restored,
        report.failed.len()
    ));
    for (p, why) in &report.failed {
        note(format!("  {}: {why}", p.display()));
    }
    if !report.stale_temps.is_empty() {
        note(format!(
            "{} temporary file(s) were left by an interrupted run:",
            report.stale_temps.len()
        ));
        for t in &report.stale_temps {
            note(format!("  {}", t.display()));
        }
        let delete = assume_yes || (interactive && !mode.json && prompt::ask("Delete them?"));
        if delete {
            let n = journal::remove_stale_temps(&report.stale_temps);
            note(format!("Deleted {n} temporary file(s)."));
        }
    }
    Ok(())
}
