//! Report model and CSV export (RPT-1 to RPT-3), shared by the window and the command line.
//!
//! A `Report` has one row per scanned file (not only the selected ones), the counters of PRV-4, the
//! scan errors (RPT-3) and the run warnings. `Report::from_plan` describes the preview, and
//! `Report::from_run` the result of an apply or a dry run. The CSV has the columns of RPT-2 in a
//! UTF-8 file with a byte order mark, so a spreadsheet opens it correctly.

use crate::apply::{ApplyReport, Outcome};
use crate::detect::FailReason;
use crate::error::{Error, Result};
use crate::plan::{Plan, PlanRow, RowStatus};
use crate::read::MetaValue;
use crate::time::{self, Zone};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The CSV columns of RPT-2.
pub const CSV_HEADER: [&str; 10] = [
    "path",
    "pattern",
    "name date",
    "precision",
    "previous metadata date",
    "new date",
    "engine",
    "status",
    "warning",
    "message",
];

/// One row of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportRow {
    pub path: PathBuf,
    pub pattern: String,
    pub name_date: String,
    pub precision: String,
    pub previous: String,
    pub new_date: String,
    pub engine: String,
    /// `Ready`, `Flagged`, `Unchanged`, `NoMatch`, `Unsupported`, `FileTimesOnly`, `Written`,
    /// `WouldWrite` (dry run), `Skipped`, `Failed`, `Cancelled`, or `ScanError`.
    pub status: String,
    pub warning: String,
    pub message: String,
    /// Extra ExifTool tries of a HEIF write (RTM-D40), also named in `message`.
    pub retries: u32,
}

/// The counters of PRV-4 and of the result screen (RPT-1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub total: usize,
    /// Files with a valid detection.
    pub ok: usize,
    pub no_match: usize,
    pub no_pattern: usize,
    pub invalid_date: usize,
    pub out_of_range: usize,
    pub unchanged: usize,
    pub skipped: usize,
    pub unsupported: usize,
    pub failed: usize,
    pub cancelled: usize,
    /// Files written, or that a dry run would write.
    pub written: usize,
    /// Files the run tried to write (the selected rows).
    pub attempted: usize,
    pub scan_errors: usize,
}

/// A report of a plan or of a run.
#[derive(Debug, Clone)]
pub struct Report {
    pub run_id: Option<String>,
    pub dry_run: bool,
    pub zone: String,
    pub rows: Vec<ReportRow>,
    pub counters: Counters,
    pub warnings: Vec<String>,
}

fn previous_text(row: &PlanRow, zone: &Zone) -> String {
    match &row.current {
        Some(c) => match c.value {
            MetaValue::Day(d) => format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()),
            MetaValue::Year(y) => format!("{y:04}"),
            ref v => match v.wall_in(zone) {
                Ok(Some(w)) => time::format_display(w),
                _ => c.raw.clone(),
            },
        },
        None if row.read_error.is_some() => "unknown".to_string(),
        None => String::new(),
    }
}

fn base_row(row: &PlanRow, zone: &Zone) -> ReportRow {
    let (name_date, precision) = match &row.name_date {
        Some(n) => (time::format_display(n.wall), n.precision.label().to_string()),
        None => (String::new(), String::new()),
    };
    let message = match row.status {
        RowStatus::NoMatch(r) => r.as_str().to_string(),
        _ => String::new(),
    };
    ReportRow {
        path: row.file.path.clone(),
        pattern: row
            .detection
            .winner()
            .map(|c| c.pattern_id.clone())
            .unwrap_or_default(),
        name_date,
        precision,
        previous: previous_text(row, zone),
        new_date: String::new(),
        engine: row.engine.as_str().to_string(),
        status: row.status.label().to_string(),
        warning: row.warnings.join("; "),
        message,
        retries: 0,
    }
}

fn count(rows: &[ReportRow], plan: &Plan, attempted: usize) -> Counters {
    let mut c = Counters {
        total: rows.len().saturating_sub(plan.scan_errors.len()),
        attempted,
        scan_errors: plan.scan_errors.len(),
        ..Counters::default()
    };
    for (row, r) in plan.rows.iter().zip(rows) {
        if row.name_date.is_some() {
            c.ok += 1;
        }
        match r.status.as_str() {
            "NoMatch" => {
                c.no_match += 1;
                match row.status {
                    RowStatus::NoMatch(FailReason::InvalidDate) => c.invalid_date += 1,
                    RowStatus::NoMatch(FailReason::OutOfRange) => c.out_of_range += 1,
                    _ => c.no_pattern += 1,
                }
            }
            "Unchanged" => c.unchanged += 1,
            "Skipped" => c.skipped += 1,
            "Unsupported" => c.unsupported += 1,
            "Failed" => c.failed += 1,
            "Cancelled" => c.cancelled += 1,
            "Written" | "WouldWrite" => c.written += 1,
            _ => {}
        }
    }
    c
}

fn scan_error_rows(plan: &Plan) -> Vec<ReportRow> {
    plan.scan_errors
        .iter()
        .map(|e| ReportRow {
            path: e.path.clone(),
            pattern: String::new(),
            name_date: String::new(),
            precision: String::new(),
            previous: String::new(),
            new_date: String::new(),
            engine: String::new(),
            status: "ScanError".to_string(),
            warning: String::new(),
            message: format!("{:?}: {}", e.kind, e.message),
            retries: 0,
        })
        .collect()
}

impl Report {
    /// The report of a plan before apply: the status of every row as the preview shows it.
    pub fn from_plan(plan: &Plan, zone: &Zone) -> Report {
        let mut rows: Vec<ReportRow> = plan.rows.iter().map(|r| base_row(r, zone)).collect();
        let counters = count(&rows, plan, plan.selected_count());
        rows.extend(scan_error_rows(plan));
        Report {
            run_id: None,
            dry_run: false,
            zone: plan.zone_name.clone(),
            rows,
            counters,
            warnings: Vec::new(),
        }
    }

    /// The report of a run: every file of the plan, with the outcome of the selected ones. Rows
    /// that were not selected are `Skipped` (`message` says why), except the ones the plan already
    /// ruled out (`NoMatch`, `Unchanged`, `Unsupported`).
    pub fn from_run(plan: &Plan, run: &ApplyReport, zone: &Zone) -> Report {
        let by_index: HashMap<usize, &crate::apply::FileOutcome> =
            run.outcomes.iter().map(|o| (o.index, o)).collect();
        let mut rows = Vec::with_capacity(plan.rows.len());
        for (i, row) in plan.rows.iter().enumerate() {
            let mut r = base_row(row, zone);
            match by_index.get(&i) {
                Some(o) => {
                    let wrote = o.outcome == Outcome::Written;
                    r.status = match (&o.outcome, run.dry_run) {
                        (Outcome::Written, true) => "WouldWrite".to_string(),
                        (other, _) => other.label().to_string(),
                    };
                    if wrote {
                        r.new_date = r.name_date.clone();
                    }
                    if let Outcome::Failed(reason) = &o.outcome {
                        r.message.clone_from(reason);
                    }
                    r.retries = o.retries;
                    if o.retries > 0 && r.message.is_empty() {
                        r.message = format!("ExifTool retried {} times", o.retries);
                    }
                    if o.replace_retries > 0 && r.message.is_empty() {
                        r.message = format!(
                            "the file was busy; replacement retried {} times",
                            o.replace_retries
                        );
                    }
                    let mut w: Vec<String> = row.warnings.clone();
                    w.extend(
                        o.warnings
                            .iter()
                            .filter(|x| !w.contains(x))
                            .cloned()
                            .collect::<Vec<_>>(),
                    );
                    r.warning = w.join("; ");
                }
                None => {
                    if matches!(
                        row.status,
                        RowStatus::Ready | RowStatus::Flagged | RowStatus::FileTimesOnly
                    ) {
                        r.status = "Skipped".to_string();
                        r.message = if run.cancelled {
                            "not written".to_string()
                        } else {
                            "not selected".to_string()
                        };
                    }
                }
            }
            rows.push(r);
        }
        let counters = count(&rows, plan, run.outcomes.len());
        rows.extend(scan_error_rows(plan));
        Report {
            run_id: Some(run.run_id.clone()),
            dry_run: run.dry_run,
            zone: plan.zone_name.clone(),
            rows,
            counters,
            warnings: run.warnings.clone(),
        }
    }

    /// The ratio line of RPT-1: `Updated X of Y` (`Would update X of Y` for a dry run).
    pub fn updated_line(&self) -> String {
        let verb = if self.dry_run { "Would update" } else { "Updated" };
        format!("{verb} {} of {}", self.counters.written, self.counters.attempted)
    }

    /// The hint for files whose name holds no usable date (RPT-1), split by reason.
    pub fn parse_hint(&self) -> Option<String> {
        let c = &self.counters;
        (c.no_match > 0).then(|| {
            format!(
                "{} files did not parse: {} with no date pattern, {} with an invalid date, {} out of range",
                c.no_match, c.no_pattern, c.invalid_date, c.out_of_range
            )
        })
    }

    /// The failed files with their reasons (RPT-1).
    pub fn failures(&self) -> Vec<(&Path, &str)> {
        self.rows
            .iter()
            .filter(|r| r.status == "Failed")
            .map(|r| (r.path.as_path(), r.message.as_str()))
            .collect()
    }

    /// The CSV text of RPT-2 without the byte order mark: a header line, one line per row, and
    /// the scan errors as rows with status `ScanError`. Fields are quoted when they hold a comma, a
    /// quote or a line break; lines end with CRLF.
    pub fn to_csv_text(&self) -> String {
        let mut out = String::new();
        let mut line = |fields: &[&str]| {
            let cells: Vec<String> = fields.iter().map(|f| csv_cell(f)).collect();
            out.push_str(&cells.join(","));
            out.push_str("\r\n");
        };
        line(&CSV_HEADER);
        for r in &self.rows {
            let path = r.path.to_string_lossy();
            line(&[
                &path,
                &r.pattern,
                &r.name_date,
                &r.precision,
                &r.previous,
                &r.new_date,
                &r.engine,
                &r.status,
                &r.warning,
                &r.message,
            ]);
        }
        out
    }

    /// The CSV bytes: a UTF-8 byte order mark, then the text.
    pub fn to_csv(&self) -> Vec<u8> {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice(self.to_csv_text().as_bytes());
        b
    }

    /// Writes the CSV file.
    pub fn write_csv(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.to_csv()).map_err(|e| Error::io(path, e))
    }
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_with_commas_quotes_and_line_breaks_are_quoted() {
        assert_eq!(csv_cell("plain"), "plain");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_cell("a\nb"), "\"a\nb\"");
    }
}
