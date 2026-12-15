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
//! | `empty` | the start screen |
//! | `progress` | scan, select every selectable row, apply; the screenshot is taken while it runs |
//!
//! With `RETIME_SCREENSHOT=<file.png>` the window renders itself with `take_snapshot` once the
//! state is on screen, saves the PNG and exits; no screen capture and no window in front is needed.
//! While the hook is set the window opens off-screen and is not activated, so it never takes the
//! focus of the person using the machine.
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
    Empty,
    Progress,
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
    /// Where the window saves its own picture once the state is reached.
    pub screenshot: Option<PathBuf>,
    pub shot_taken: bool,
}

/// True when a script drives the window (the hook variable is set).
pub fn hook_is_set() -> bool {
    std::env::var_os("RETIME_AUTOTEST").is_some_and(|v| !v.is_empty())
}

/// Encodes an RGBA buffer as PNG.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::High);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(rgba).map_err(|e| e.to_string())?;
        w.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Reads the mode from the text of `RETIME_AUTOTEST`.
pub fn parse_mode(text: &str) -> Option<Mode> {
    Some(match text.trim() {
        "apply-undo" => Mode::ApplyUndo,
        "apply" => Mode::Apply,
        "preview" => Mode::Preview,
        "confirm" => Mode::Confirm,
        "empty" => Mode::Empty,
        "progress" => Mode::Progress,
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
            screenshot: std::env::var_os("RETIME_SCREENSHOT")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
            shot_taken: false,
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
        assert_eq!(parse_mode("empty"), Some(Mode::Empty));
        assert_eq!(parse_mode("progress"), Some(Mode::Progress));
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
            screenshot: None,
            shot_taken: false,
        };
        a.put("rows", 3);
        assert_eq!(a.document()["ok"], json!(true));
        assert_eq!(a.document()["rows"], json!(3));
        a.error = Some("boom".into());
        assert_eq!(a.document()["ok"], json!(false));
        assert_eq!(a.document()["error"], json!("boom"));
    }

    #[test]
    fn a_png_round_trips_its_size_and_pixels() {
        let px: Vec<u8> = (0..4 * 3 * 2).map(|i| (i * 10) as u8).collect();
        let bytes = encode_png(3, 2, &px).expect("encode");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let dec = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut r = dec.read_info().expect("info");
        let mut buf = vec![0; r.output_buffer_size().expect("size")];
        let info = r.next_frame(&mut buf).expect("frame");
        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(&buf[..info.buffer_size()], &px[..]);
    }
}
