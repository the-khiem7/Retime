//! `scan`: list the media files of a folder with the date found in each name.

use crate::cli::ScanArgs;
use crate::common::{self, Code, Mode};
use crate::progress::Line;
use crate::render::{emit, emit_json, note, parsed_text, scan_error_lines, scan_errors_json, SCHEMA_VERSION};
use anyhow::Result;
use retime_core::detect::{detect, DetectContext};
use retime_core::job::JobControl;
use retime_core::scan::scan;
use retime_core::Error as CoreError;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub fn run(mode: &Mode, args: &ScanArgs, cancel: &Arc<AtomicBool>) -> Result<Code> {
    let src = common::source(&args.source)?;
    let progress = Line::new(common::progress_enabled(mode));
    let ctl = JobControl::new()
        .with_cancel_flag(Arc::clone(cancel))
        .with_progress(progress.callback());
    let result = scan(&src.folder, &src.scan, &ctl);
    progress.clear();
    let result = result?;
    if result.cancelled {
        return Err(CoreError::Cancelled.into());
    }
    let ctx = DetectContext::default();
    let detections: Vec<_> = result
        .files
        .iter()
        .map(|f| detect(&src.patterns, &f.name, &ctx))
        .collect();
    let detected = detections.iter().filter(|d| d.date().is_some()).count();
    let mut by_reason = [0usize; 3];
    for d in &detections {
        match d.reason() {
            Some(retime_core::detect::FailReason::NoPattern) => by_reason[0] += 1,
            Some(retime_core::detect::FailReason::InvalidDate) => by_reason[1] += 1,
            Some(retime_core::detect::FailReason::OutOfRange) => by_reason[2] += 1,
            None => {}
        }
    }
    let no_match = result.files.len() - detected;

    if mode.json {
        let rows: Vec<_> = result
            .files
            .iter()
            .zip(&detections)
            .map(|(f, d)| {
                json!({
                    "path": f.path.to_string_lossy(),
                    "kind": f.capability.kind.as_str(),
                    "extension": f.ext,
                    "hidden": f.hidden,
                    "size": f.size,
                    "pattern": d.winner().map(|c| c.pattern_id.clone()),
                    "name_date": d.date().map(|x| parsed_text(&x, &src.zone)),
                    "precision": d.precision().map(|p| p.label()),
                    "reason": d.reason().map(|r| r.as_str()),
                })
            })
            .collect();
        emit_json(&json!({
            "schema": SCHEMA_VERSION,
            "command": "scan",
            "folder": src.folder.to_string_lossy(),
            "zone": src.zone.name(),
            "counters": {
                "files": result.files.len(),
                "detected": detected,
                "no_match": no_match,
                "no_pattern": by_reason[0],
                "invalid_date": by_reason[1],
                "out_of_range": by_reason[2],
                "skipped_unsupported": result.skipped_unsupported,
                "skipped_hidden": result.skipped_hidden,
                "scan_errors": result.errors.len(),
            },
            "rows": rows,
            "scan_errors": scan_errors_json(&result.errors),
        }));
        return Ok(Code::Success);
    }

    if mode.verbose {
        for (f, d) in result.files.iter().zip(&detections) {
            let date = match (d.date(), d.reason()) {
                (Some(x), _) => parsed_text(&x, &src.zone),
                (None, Some(r)) => format!("NoMatch ({})", r.as_str()),
                (None, None) => "-".to_string(),
            };
            let hidden = if f.hidden { "  [hidden]" } else { "" };
            emit(format!("{date:<30} {}{hidden}", f.path.display()));
        }
    }
    for line in scan_error_lines(&result.errors) {
        note(line);
    }
    if mode.quiet {
        emit(format!(
            "{} files, {detected} with a date in the name",
            result.files.len()
        ));
        return Ok(Code::Success);
    }
    emit(format!("Folder:     {}", src.folder.display()));
    emit(format!("Time zone:  {}", src.zone.name()));
    emit(format!(
        "Files:      {} ({detected} with a date in the name, {no_match} without)",
        result.files.len()
    ));
    if no_match > 0 {
        emit(format!(
            "No match:   {} no pattern, {} invalid date, {} out of range",
            by_reason[0], by_reason[1], by_reason[2]
        ));
    }
    emit(format!(
        "Skipped:    {} unsupported extensions, {} hidden",
        result.skipped_unsupported, result.skipped_hidden
    ));
    emit(format!("Scan errors: {}", result.errors.len()));
    Ok(Code::Success)
}
