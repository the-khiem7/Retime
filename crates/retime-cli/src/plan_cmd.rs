//! `plan`: read every file and show what `apply` would do.

use crate::cli::PlanArgs;
use crate::common::{self, Code, Mode};
use crate::progress::Line;
use crate::render::{
    counters_json, emit, emit_json, note, plan_rows, plan_summary, rows_json, scan_error_lines,
    scan_errors_json, status_counts_json, SCHEMA_VERSION,
};
use anyhow::Result;
use retime_core::report::Report;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// A CSV path whose folder does not exist is an invalid path (exit 2), found before any work.
pub fn check_csv(csv: Option<&Path>) -> Result<()> {
    if let Some(p) = csv {
        let dir = p.parent().filter(|d| !d.as_os_str().is_empty());
        if let Some(d) = dir {
            if !d.is_dir() {
                return Err(common::usage(format!(
                    "the folder of --csv does not exist: {}",
                    d.display()
                )));
            }
        }
    }
    Ok(())
}

pub fn run(mode: &Mode, args: &PlanArgs, cancel: &Arc<AtomicBool>) -> Result<Code> {
    let src = common::source(&args.source)?;
    check_csv(args.opts.csv.as_deref())?;
    let exe = common::require_exiftool()?;
    let progress = Line::new(common::progress_enabled(mode));
    let mut plan = common::make_plan(&src, args.opts.set_file_times(), exe, &progress, cancel)?;
    common::select(&mut plan, args.opts.select);
    let report = Report::from_plan(&plan, &src.zone);

    if mode.json {
        emit_json(&json!({
            "schema": SCHEMA_VERSION,
            "command": "plan",
            "folder": src.folder.to_string_lossy(),
            "zone": plan.zone_name,
            "selection": args.opts.select.name(),
            "file_times": args.opts.set_file_times(),
            "counters": counters_json(&report.counters),
            "status_counts": status_counts_json(&plan),
            "selected": plan.selected_count(),
            "rows": rows_json(&report, &plan),
            "scan_errors": scan_errors_json(&plan.scan_errors),
        }));
    } else {
        if mode.verbose {
            for line in plan_rows(mode, &plan, &report) {
                emit(line);
            }
            emit("");
        }
        for line in scan_error_lines(&plan.scan_errors) {
            note(line);
        }
        let folder = src.folder.display().to_string();
        for line in plan_summary(mode, &plan, &report, &folder, args.opts.select.name()) {
            emit(line);
        }
    }
    if let Some(p) = &args.opts.csv {
        report.write_csv(p)?;
    }
    Ok(Code::Success)
}
