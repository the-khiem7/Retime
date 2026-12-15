//! A test hook for scripts: `RETIME_AUTOTEST` drives the window through a flow and, for the modes
//! that end by themselves, writes a JSON result to `RETIME_AUTOTEST_OUT` and exits.
//!
//! | Value | Flow |
//! |---|---|
//! | `apply-undo` | scan, select every selectable row, apply, export CSV, undo, rescan, write the result, exit |
//! | `apply` | scan, select every selectable row, apply, stay on the result screen |
//! | `preview` | scan, show the first ready row in the detail panel, stay on the table |
//! | `confirm` | scan, select every selectable row, show the confirmation summary |
//! | `about`, `settings`, `patterns` | show that dialog (after the scan when a folder is given) |
//!
//! The flow runs on the same code paths as the buttons (`start_scan`, `start_apply`, `start_undo`)
//! without the confirmation dialogs, because a script has no one to click them.

use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::time::Instant;

/// The flow a script asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    ApplyUndo,
    Apply,
    Preview,
    Confirm,
    Dialog(&'static str),
}

/// Where a flow is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Scan,
    Apply,
    Undo,
    Rescan,
    Done,
}

pub struct AutoTest {
    pub mode: Mode,
    pub step: Step,
    pub out: Option<PathBuf>,
    pub started: Instant,
    pub result: Map<String, Value>,
    pub error: Option<String>,
    /// Rows selected by the plan before the flow selected everything selectable.
    pub preselected: usize,
}

/// Reads the mode from the text of `RETIME_AUTOTEST`.
pub fn parse_mode(text: &str) -> Option<Mode> {
    Some(match text.trim() {
        "apply-undo" => Mode::ApplyUndo,
        "apply" => Mode::Apply,
        "preview" => Mode::Preview,
        "confirm" => Mode::Confirm,
        "about" => Mode::Dialog("about"),
        "settings" => Mode::Dialog("settings"),
        "patterns" => Mode::Dialog("patterns"),
        _ => return None,
    })
}

impl AutoTest {
    /// The hook of the environment, when it is set.
    pub fn from_env() -> Option<AutoTest> {
        let mode = parse_mode(&std::env::var("RETIME_AUTOTEST").ok()?)?;
        Some(AutoTest {
            mode,
            step: Step::Scan,
            out: std::env::var_os("RETIME_AUTOTEST_OUT").map(PathBuf::from),
            started: Instant::now(),
            result: Map::new(),
            error: None,
            preselected: 0,
        })
    }

    pub fn put(&mut self, key: &str, value: impl Into<Value>) {
        self.result.insert(key.to_string(), value.into());
    }

    /// The result document.
    pub fn document(&self) -> Value {
        let mut m = self.result.clone();
        m.insert("ok".into(), json!(self.error.is_none()));
        if let Some(e) = &self.error {
            m.insert("error".into(), json!(e));
        }
        m.insert(
            "total_ms".into(),
            json!(self.started.elapsed().as_millis() as u64),
        );
        Value::Object(m)
    }

    /// Writes the result file when a path was given.
    pub fn write(&self) {
        if let Some(p) = &self.out {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let text = serde_json::to_string_pretty(&self.document()).unwrap_or_default();
            let _ = std::fs::write(p, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_are_parsed_and_unknown_ones_ignored() {
        assert_eq!(parse_mode("apply-undo"), Some(Mode::ApplyUndo));
        assert_eq!(parse_mode(" apply "), Some(Mode::Apply));
        assert_eq!(parse_mode("about"), Some(Mode::Dialog("about")));
        assert_eq!(parse_mode("nothing"), None);
    }

    #[test]
    fn the_document_reports_ok_and_the_error() {
        let mut a = AutoTest {
            mode: Mode::Preview,
            step: Step::Scan,
            out: None,
            started: Instant::now(),
            result: Map::new(),
            error: None,
            preselected: 0,
        };
        a.put("rows", 3);
        assert_eq!(a.document()["ok"], json!(true));
        assert_eq!(a.document()["rows"], json!(3));
        a.error = Some("boom".into());
        assert_eq!(a.document()["ok"], json!(false));
        assert_eq!(a.document()["error"], json!("boom"));
    }
}
