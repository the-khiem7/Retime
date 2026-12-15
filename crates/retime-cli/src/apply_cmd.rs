//! `apply`: plan, ask, write with a journal, report.

use crate::cli::ApplyArgs;
use crate::common::{self, paint, status_color, usage, Code, Mode};
use crate::plan_cmd::check_csv;
use crate::progress::Line;
use crate::prompt;
use crate::recover;
use crate::render::{
    counters_json, emit, emit_json, note, plan_rows, plan_summary, rows_json, scan_error_lines,
    scan_errors_json, SCHEMA_VERSION,
};
use anyhow::Result;
use retime_core::apply::{apply_with, ApplyOptions, ApplyReport, FileOutcome, Outcome};
use retime_core::job::JobControl;
use retime_core::plan::Plan;
use retime_core::report::Report;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// What the confirmation step decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Write.
    Go,
    /// The user answered No.
    Declined,
    /// No terminal to ask on and no `--yes`: refuse.
    Refuse,
}

/// The rule of CLI-2: `--yes` and `--dry-run` need no question; otherwise a terminal is asked
/// (default No) and anything else refuses.
pub fn decide(yes: bool, dry_run: bool, interactive: bool, answer: impl FnOnce() -> bool) -> Decision {
    if yes || dry_run {
        Decision::Go
    } else if !interactive {
        Decision::Refuse
    } else if answer() {
        Decision::Go
    } else {
        Decision::Declined
    }
}

fn empty_run(dry_run: bool, cancelled: bool) -> ApplyReport {
    ApplyReport {
        run_id: String::new(),
        dry_run,
        outcomes: Vec::new(),
        warnings: Vec::new(),
        journal: None,
        cancelled,
    }
}

fn file_line(mode: &Mode, dry_run: bool, o: &FileOutcome) -> String {
    let label = match (&o.outcome, dry_run) {
        (Outcome::Written, true) => "WouldWrite",
        (other, _) => other.label(),
    };
    let mut line = format!(
        "{} {}  ({})",
        paint(mode.color, status_color(label), &format!("{label:<12}")),
        o.path.display(),
        o.engine.as_str()
    );
    if let Outcome::Failed(why) = &o.outcome {
        line.push_str(&format!("  {why}"));
    }
    for w in &o.warnings {
        line.push_str(&format!("  ! {w}"));
    }
    line
}

pub fn run(mode: &Mode, args: &ApplyArgs, cancel: &Arc<AtomicBool>) -> Result<Code> {
    let src = common::source(&args.source)?;
    check_csv(args.opts.csv.as_deref())?;
    let exe = common::require_exiftool()?;
    if !args.dry_run {
        recover::offer(mode, &args.journal, &args.recover, &exe, cancel, args.yes)?;
    }
    let progress = Line::new(common::progress_enabled(mode));
    let mut plan: Plan = common::make_plan(&src, args.opts.set_file_times(), exe.clone(), &progress, cancel)?;
    common::select(&mut plan, args.opts.select);
    let n = plan.selected_count();
    let folder = src.folder.display().to_string();

    if !mode.json {
        let preview = Report::from_plan(&plan, &src.zone);
        if mode.verbose {
            for line in plan_rows(mode, &plan, &preview) {
                emit(line);
            }
            emit("");
        }
        for line in scan_error_lines(&plan.scan_errors) {
            note(line);
        }
        if !mode.quiet {
            for line in plan_summary(mode, &plan, &preview, &folder, args.opts.select.name()) {
                emit(line);
            }
        }
    }

    let run = if n == 0 {
        empty_run(args.dry_run, false)
    } else {
        let decision = decide(args.yes, args.dry_run, prompt::interactive(), || {
            let what = if args.keep_original {
                format!("Write {n} files (keeping each original as _original)?")
            } else {
                format!("Write {n} files?")
            };
            prompt::ask(&what)
        });
        match decision {
            Decision::Refuse => {
                return Err(usage(
                    "refusing to write: standard input is not a terminal to ask on. \
                     Pass --yes to write without asking, or --dry-run to preview",
                ))
            }
            Decision::Declined => empty_run(false, true),
            Decision::Go => write_files(mode, args, &src.zone, &plan, &exe, &progress, cancel)?,
        }
    };

    let report = Report::from_run(&plan, &run, &src.zone);
    let declined = run.cancelled && run.outcomes.is_empty();
    print_result(mode, args, &folder, &plan, &run, &report, n, declined);
    if let Some(p) = &args.opts.csv {
        report.write_csv(p)?;
    }
    Ok(if run.cancelled {
        Code::Cancelled
    } else if run.failed() > 0 {
        Code::SomeFailed
    } else {
        Code::Success
    })
}

fn write_files(
    mode: &Mode,
    args: &ApplyArgs,
    zone: &retime_core::time::Zone,
    plan: &Plan,
    exe: &std::path::Path,
    progress: &Arc<Line>,
    cancel: &Arc<AtomicBool>,
) -> Result<ApplyReport> {
    let mut opts = ApplyOptions::new(zone.clone());
    opts.set_file_times = args.opts.set_file_times();
    opts.backup_original = args.keep_original;
    opts.dry_run = args.dry_run;
    opts.journal_dir = args.journal.journal.clone();
    opts.exiftool = Some(exe.to_path_buf());
    let ctl = JobControl::new()
        .with_cancel_flag(Arc::clone(cancel))
        .with_progress(progress.callback());
    let show = mode.verbose && !mode.json;
    let dry = args.dry_run;
    let run = apply_with(plan, &opts, &ctl, &mut |o| {
        if show {
            progress.clear();
            emit(file_line(mode, dry, o));
        }
    });
    progress.clear();
    Ok(run?)
}

#[allow(clippy::too_many_arguments)]
fn print_result(
    mode: &Mode,
    args: &ApplyArgs,
    folder: &str,
    plan: &Plan,
    run: &ApplyReport,
    report: &Report,
    selected: usize,
    declined: bool,
) {
    let undo_hint = (!run.run_id.is_empty() && !run.dry_run).then(|| {
        let mut h = format!("retime-cli undo {}", run.run_id);
        if let Some(j) = &args.journal.journal {
            h.push_str(&format!(" --journal \"{}\"", j.display()));
        }
        h
    });
    if mode.json {
        let failures: Vec<_> = report
            .failures()
            .iter()
            .map(|(p, why)| json!({"path": p.to_string_lossy(), "message": why}))
            .collect();
        emit_json(&json!({
            "schema": SCHEMA_VERSION,
            "command": "apply",
            "folder": folder,
            "zone": report.zone,
            "selection": args.opts.select.name(),
            "file_times": args.opts.set_file_times(),
            "keep_original": args.keep_original,
            "dry_run": run.dry_run,
            "declined": declined,
            "cancelled": run.cancelled,
            "run_id": (!run.run_id.is_empty() && !run.dry_run).then(|| run.run_id.clone()),
            "journal": run.journal.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "selected": selected,
            "updated": report.updated_line(),
            "counters": counters_json(&report.counters),
            "rows": rows_json(report, plan),
            "failures": failures,
            "parse_hint": report.parse_hint(),
            "warnings": report.warnings,
            "scan_errors": scan_errors_json(&plan.scan_errors),
        }));
        return;
    }
    if declined {
        emit("Cancelled, nothing written.");
        return;
    }
    if selected == 0 {
        emit("Nothing to write: no row is selected.");
        return;
    }
    emit(report.updated_line());
    if mode.quiet {
        return;
    }
    let c = &report.counters;
    let verb = if run.dry_run { "WouldWrite" } else { "Written" };
    emit(format!(
        "{verb} {}, Failed {}, Cancelled {}, Skipped {}, Unchanged {}, NoMatch {}, Unsupported {}",
        c.written, c.failed, c.cancelled, c.skipped, c.unchanged, c.no_match, c.unsupported
    ));
    if let Some(h) = report.parse_hint() {
        emit(h);
    }
    let failures = report.failures();
    if !failures.is_empty() {
        emit("Failures:");
        for (p, why) in failures {
            emit(format!("  {}: {why}", p.display()));
        }
    }
    for w in &report.warnings {
        emit(format!("warning: {w}"));
    }
    if run.cancelled {
        emit("Cancelled: the files not yet written were left as they were.");
    }
    if let Some(h) = undo_hint {
        emit(format!("Run {}. To undo: {h}", run.run_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_defaults_to_no_and_refuses_without_a_terminal() {
        assert_eq!(decide(false, false, true, || false), Decision::Declined);
        assert_eq!(decide(false, false, true, || true), Decision::Go);
        assert_eq!(
            decide(false, false, false, || panic!("must not ask")),
            Decision::Refuse
        );
        assert_eq!(decide(true, false, false, || panic!("no question")), Decision::Go);
        assert_eq!(decide(false, true, false, || panic!("no question")), Decision::Go);
    }
}
