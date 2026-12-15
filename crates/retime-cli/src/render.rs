//! Text and JSON output of the commands (CLI-4). The JSON schema is documented in
//! `docs/baseline/retime/retime.useguide.md`; `SCHEMA_VERSION` changes when it does.

use crate::common::{paint, status_color, Mode};
use retime_core::detect::{Detection, ParsedDate};
use retime_core::patterns::PatternKind;
use retime_core::plan::{Plan, PlanRow, RowStatus};
use retime_core::report::{Counters, Report, ReportRow};
use retime_core::scan::ScanError;
use retime_core::time::{self, Zone};
use serde_json::{json, Value};
use std::io::Write;

/// Revision of the JSON documents; part of every document as `schema`.
pub const SCHEMA_VERSION: u32 = 1;

/// Writes a line to stdout; a closed pipe is not an error of the tool.
pub fn emit(text: impl AsRef<str>) {
    let _ = writeln!(std::io::stdout().lock(), "{}", text.as_ref());
}

/// Writes a line to stderr (notes, prompts, warnings).
pub fn note(text: impl AsRef<str>) {
    let _ = writeln!(std::io::stderr().lock(), "{}", text.as_ref());
}

/// Prints a JSON document with a trailing newline.
pub fn emit_json(doc: &Value) {
    emit(serde_json::to_string_pretty(doc).unwrap_or_else(|_| "{}".to_string()));
}

/// The text of a parsed name date in `zone`.
pub fn parsed_text(d: &ParsedDate, zone: &Zone) -> String {
    match d {
        ParsedDate::Local(w) => time::format_display(*w),
        ParsedDate::Instant(u) => zone
            .local(*u)
            .map_or_else(|_| format!("instant {u}"), |l| time::format_display(l.wall)),
        ParsedDate::DateOnly(d) => format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()),
    }
}

/// The kind of a pattern as a word.
pub fn kind_str(k: PatternKind) -> &'static str {
    match k {
        PatternKind::DateTime => "date-time",
        PatternKind::EpochMillis => "epoch-ms",
        PatternKind::EpochSeconds => "epoch-s",
        PatternKind::EpochAuto => "epoch",
        PatternKind::DateOnly => "date-only",
    }
}

fn opt(s: &str) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        Value::String(s.to_string())
    }
}

pub fn counters_json(c: &Counters) -> Value {
    json!({
        "total": c.total,
        "ok": c.ok,
        "no_match": c.no_match,
        "no_pattern": c.no_pattern,
        "invalid_date": c.invalid_date,
        "out_of_range": c.out_of_range,
        "unchanged": c.unchanged,
        "skipped": c.skipped,
        "unsupported": c.unsupported,
        "failed": c.failed,
        "cancelled": c.cancelled,
        "written": c.written,
        "attempted": c.attempted,
        "scan_errors": c.scan_errors,
    })
}

pub fn scan_errors_json(errors: &[ScanError]) -> Value {
    Value::Array(
        errors
            .iter()
            .map(|e| {
                json!({
                    "path": e.path.to_string_lossy(),
                    "kind": e.kind.as_str(),
                    "message": e.message,
                })
            })
            .collect(),
    )
}

/// One row of the plan and apply documents.
pub fn row_json(r: &ReportRow, p: &PlanRow) -> Value {
    let reason = match p.status {
        RowStatus::NoMatch(reason) => Value::String(reason.as_str().to_string()),
        _ => Value::Null,
    };
    json!({
        "path": r.path.to_string_lossy(),
        "pattern": opt(&r.pattern),
        "name_date": opt(&r.name_date),
        "precision": opt(&r.precision),
        "metadata_date": opt(&r.previous),
        "delta_seconds": p.delta_seconds,
        "status": r.status,
        "reason": reason,
        "selectable": p.selectable,
        "selected": p.will_write(),
        "hidden": p.file.hidden,
        "engine": opt(&r.engine),
        "warning": opt(&r.warning),
        "message": opt(&r.message),
    })
}

/// The rows of a report that belong to plan rows, paired with them.
pub fn rows_json(report: &Report, plan: &Plan) -> Value {
    Value::Array(
        report
            .rows
            .iter()
            .zip(&plan.rows)
            .map(|(r, p)| row_json(r, p))
            .collect(),
    )
}

/// Status labels in the order of the summary line.
const STATUS_ORDER: [&str; 6] = [
    "Ready",
    "Flagged",
    "Unchanged",
    "FileTimesOnly",
    "Unsupported",
    "NoMatch",
];

/// Count of plan rows per status label, in `STATUS_ORDER`, zero counts left out.
pub fn status_counts(plan: &Plan) -> Vec<(&'static str, usize)> {
    STATUS_ORDER
        .iter()
        .map(|s| (*s, plan.rows.iter().filter(|r| r.status.label() == *s).count()))
        .filter(|(_, n)| *n > 0)
        .collect()
}

pub fn status_counts_json(plan: &Plan) -> Value {
    let mut m = serde_json::Map::new();
    for (s, n) in status_counts(plan) {
        m.insert(s.to_string(), json!(n));
    }
    Value::Object(m)
}

/// The summary block of a plan.
pub fn plan_summary(mode: &Mode, plan: &Plan, report: &Report, folder: &str, rule: &str) -> Vec<String> {
    let c = &report.counters;
    let mut out = Vec::new();
    if mode.quiet {
        out.push(format!(
            "{} files, {} selected to write",
            c.total,
            plan.selected_count()
        ));
        return out;
    }
    out.push(format!("Folder:     {folder}"));
    out.push(format!("Time zone:  {}", plan.zone_name));
    out.push(format!("Selection:  {rule}"));
    out.push(format!(
        "Files:      {} ({} with a date in the name, {} without)",
        c.total,
        c.ok,
        c.total.saturating_sub(c.ok)
    ));
    let counts: Vec<String> = status_counts(plan)
        .iter()
        .map(|(s, n)| format!("{} {n}", paint(mode.color, status_color(s), s)))
        .collect();
    if !counts.is_empty() {
        out.push(format!("Status:     {}", counts.join(", ")));
    }
    if c.no_match > 0 {
        out.push(format!(
            "No match:   {} no pattern, {} invalid date, {} out of range",
            c.no_pattern, c.invalid_date, c.out_of_range
        ));
    }
    out.push(format!("Selected:   {} files to write", plan.selected_count()));
    out
}

/// The one-line-per-file table of a plan (verbose).
pub fn plan_rows(mode: &Mode, plan: &Plan, report: &Report) -> Vec<String> {
    let mut out = vec![format!(
        "{:<13} {:<3} {:<19} {:<19} PATH",
        "STATUS", "SEL", "NAME DATE", "METADATA DATE"
    )];
    for (r, p) in report.rows.iter().zip(&plan.rows) {
        let sel = if p.will_write() { "[x]" } else { "[ ]" };
        let name = if r.name_date.is_empty() { "-" } else { &r.name_date };
        let meta = if r.previous.is_empty() {
            "none"
        } else {
            &r.previous
        };
        let status = format!("{:<13}", r.status);
        let mut line = format!(
            "{} {sel} {name:<19} {meta:<19} {}",
            paint(mode.color, status_color(&r.status), &status),
            r.path.display()
        );
        if !r.message.is_empty() {
            line.push_str(&format!("  ({})", r.message));
        }
        for w in &p.warnings {
            line.push_str(&format!("  ! {w}"));
        }
        out.push(line);
    }
    out
}

/// Scan errors as text lines.
pub fn scan_error_lines(errors: &[ScanError]) -> Vec<String> {
    errors
        .iter()
        .map(|e| {
            format!(
                "scan error: {}: {} ({})",
                e.path.display(),
                e.message,
                e.kind.as_str()
            )
        })
        .collect()
}

/// The candidates of a detection as JSON.
pub fn candidates_json(det: &Detection, zone: &Zone) -> Value {
    let winner = det.winner;
    Value::Array(
        det.candidates
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let (date, reason) = match &c.outcome {
                    Ok(d) => (Value::String(parsed_text(d, zone)), Value::Null),
                    Err(r) => (Value::Null, Value::String(r.as_str().to_string())),
                };
                json!({
                    "pattern": c.pattern_id,
                    "matched": c.matched,
                    "date": date,
                    "reason": reason,
                    "winner": winner == Some(i),
                })
            })
            .collect(),
    )
}
