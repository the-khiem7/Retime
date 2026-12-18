//! The table behind the window: the plan, the filtered and sorted view of it, and the text of every
//! cell. No Slint types here, so every rule is a plain unit test.
//!
//! Design of RTM-D28: a Rust-owned `Vec` of rows, a `Vec<u32>` view of row indices after filter and
//! sort, and an inverse position map. Filter and sort rebuild the view; a toggle or a finished file
//! touches one row. Sort keys are computed once when the plan arrives.

use retime_core::detect::{FailReason, ParsedDate};
use retime_core::plan::{Plan, PlanRow, RowStatus, SelectionRule};
use retime_core::read::MetaValue;
use retime_core::time::{format_display, format_offset, Zone};

/// The columns that can be sorted (the number is the header index of the window).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Name = 1,
    Pattern,
    NameDate,
    MetaDate,
    Delta,
    Precision,
    Status,
}

impl Column {
    pub fn from_index(i: i32) -> Option<Column> {
        Some(match i {
            1 => Column::Name,
            2 => Column::Pattern,
            3 => Column::NameDate,
            4 => Column::MetaDate,
            5 => Column::Delta,
            6 => Column::Precision,
            7 => Column::Status,
            _ => return None,
        })
    }
}

/// The entries of the status filter, in the order of the combo box.
pub const STATUS_FILTER_LABELS: [&str; 11] = [
    "All statuses",
    "Ready",
    "Flagged",
    "Unchanged",
    "No match",
    "Unsupported",
    "File times only",
    "Written",
    "Skipped",
    "Failed",
    "Cancelled",
];

/// True when `status` passes the status filter entry `index` of `STATUS_FILTER_LABELS`.
pub fn status_passes(index: usize, status: RowStatus) -> bool {
    match index {
        0 => true,
        1 => status == RowStatus::Ready,
        2 => status == RowStatus::Flagged,
        3 => status == RowStatus::Unchanged,
        4 => matches!(status, RowStatus::NoMatch(_)),
        5 => status == RowStatus::Unsupported,
        6 => status == RowStatus::FileTimesOnly,
        7 => status == RowStatus::Written,
        8 => status == RowStatus::Skipped,
        9 => status == RowStatus::Failed,
        10 => status == RowStatus::Cancelled,
        _ => true,
    }
}

/// The text of a status for the table.
pub fn status_label(status: RowStatus) -> &'static str {
    match status {
        RowStatus::Ready => "Ready",
        RowStatus::Flagged => "Flagged",
        RowStatus::Unchanged => "Unchanged",
        RowStatus::NoMatch(FailReason::NoPattern) => "No pattern",
        RowStatus::NoMatch(FailReason::InvalidDate) => "Invalid date",
        RowStatus::NoMatch(FailReason::OutOfRange) => "Out of range",
        RowStatus::Unsupported => "Unsupported",
        RowStatus::FileTimesOnly => "File times",
        RowStatus::Written => "Written",
        RowStatus::Skipped => "Skipped",
        RowStatus::Failed => "Failed",
        RowStatus::Cancelled => "Cancelled",
    }
}

/// The colour class of a status: 0 neutral, 1 ready, 2 flagged, 3 muted, 4 success, 5 error, 6 info.
pub fn status_kind(status: RowStatus) -> i32 {
    match status {
        RowStatus::Unchanged | RowStatus::Skipped | RowStatus::Cancelled => 0,
        RowStatus::Ready => 1,
        RowStatus::Flagged => 2,
        RowStatus::NoMatch(_) | RowStatus::Unsupported => 3,
        RowStatus::Written => 4,
        RowStatus::Failed => 5,
        RowStatus::FileTimesOnly => 6,
    }
}

fn status_order(status: RowStatus) -> u8 {
    match status {
        RowStatus::Ready => 0,
        RowStatus::Flagged => 1,
        RowStatus::FileTimesOnly => 2,
        RowStatus::Unchanged => 3,
        RowStatus::Unsupported => 4,
        RowStatus::NoMatch(_) => 5,
        RowStatus::Written => 6,
        RowStatus::Skipped => 7,
        RowStatus::Failed => 8,
        RowStatus::Cancelled => 9,
    }
}

/// A time difference as a short signed text: `+3d 4h`, `-1h 05m`, `+42s`, `0s`.
pub fn format_delta(seconds: i64) -> String {
    if seconds == 0 {
        return "0s".to_string();
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let s = seconds.unsigned_abs();
    let (d, h, m, sec) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60, s % 60);
    let body = if d >= 100 {
        // Hours add nothing to a gap of months or years and would not fit the column.
        format!("{d}d")
    } else if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    };
    format!("{sign}{body}")
}

/// The metadata date of a row as the table shows it (`unknown` when the read failed, SEL-5).
pub fn meta_text(row: &PlanRow, zone: &Zone) -> String {
    match &row.current {
        Some(c) => match &c.value {
            MetaValue::Day(d) => d.to_string(),
            MetaValue::Year(y) => y.to_string(),
            v => match v.wall_in(zone) {
                Ok(Some(w)) => format_display(w),
                _ => c.raw.clone(),
            },
        },
        None if row.read_error.is_some() => "unknown".to_string(),
        None => "none".to_string(),
    }
}

/// The name date of a row as the table shows it.
pub fn name_date_text(row: &PlanRow) -> String {
    match &row.name_date {
        Some(nd) => format_display(nd.wall),
        None => "-".to_string(),
    }
}

/// The plain text of one table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowText {
    pub name: String,
    pub pattern: String,
    pub name_date: String,
    pub meta_date: String,
    pub delta: String,
    pub precision: String,
    pub status: String,
    pub status_kind: i32,
    pub selected: bool,
    pub selectable: bool,
    pub warn: bool,
    pub hidden: bool,
}

/// One detection candidate for the detail panel (PRV-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateText {
    pub pattern: String,
    pub matched: String,
    pub result: String,
    pub winner: bool,
}

/// Everything the detail panel shows for one row (PRV-5, SEL reasons, WRT-9).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetailText {
    pub name: String,
    pub folder: String,
    pub reason: String,
    pub engine: String,
    pub warnings: String,
    pub candidates: Vec<CandidateText>,
}

fn parsed_text(p: ParsedDate, zone: &Zone) -> String {
    match p {
        ParsedDate::Local(w) => format_display(w),
        ParsedDate::Instant(t) => match zone.local(t) {
            Ok(l) => format!(
                "{} (epoch, {})",
                format_display(l.wall),
                format_offset(l.offset_seconds)
            ),
            Err(_) => format!("epoch {t}"),
        },
        ParsedDate::DateOnly(d) => format!("{d} (date only)"),
    }
}

fn reason_text(r: FailReason) -> &'static str {
    match r {
        FailReason::NoPattern => "no pattern matched",
        FailReason::InvalidDate => "matched, but the date is not valid",
        FailReason::OutOfRange => "matched, but the year or epoch is out of range",
    }
}

/// Why a row is, or is not, selected (the reason of the SEL rules).
pub fn selection_reason(row: &PlanRow) -> String {
    use retime_core::plan::BogusReason;
    let base = match row.rule {
        SelectionRule::NoMatch => match row.status {
            RowStatus::NoMatch(r) => format!(
                "The name holds no usable date ({}). Not selectable.",
                reason_text(r)
            ),
            _ => "The name holds no usable date. Not selectable.".to_string(),
        },
        SelectionRule::Unsupported => {
            "This format has no metadata writer and file times are off. Not selectable.".to_string()
        }
        SelectionRule::Unchanged => {
            "The stored date already equals the name date. Not selectable.".to_string()
        }
        SelectionRule::ValidDiffers => {
            "A valid, different date is stored. Not selected by default; tick it to replace that date."
                .to_string()
        }
        SelectionRule::Missing => "The file holds no date. Selected.".to_string(),
        SelectionRule::Unknown => format!(
            "The date could not be read{}. Selected like a missing date.",
            row.read_error
                .as_ref()
                .map_or_else(String::new, |e| format!(" ({e})"))
        ),
        SelectionRule::Bogus(b) => {
            let why = match b {
                BogusReason::OldYear => "its year is 1971 or earlier",
                BogusReason::QuickTimeZero => "it is the QuickTime zero 1904-01-01 00:00:00",
                BogusReason::UnixZero => "it is the Unix zero 1970-01-01 00:00:00",
                BogusReason::CopyStamp => "it is a copy stamp within 2 minutes of the file time",
            };
            format!("The stored date looks wrong: {why}. Selected.")
        }
    };
    if row.file.hidden {
        format!("{base} Hidden or system file: never preselected.")
    } else {
        base
    }
}

#[derive(Debug, Clone)]
struct Keys {
    hay: String,
    name: String,
    pattern: String,
    name_unix: i64,
    meta_unix: i64,
    delta: i64,
    precision: u8,
    status: u8,
}

/// The plan with its filter, sort and view.
#[derive(Debug)]
pub struct TableData {
    pub plan: Plan,
    zone: Zone,
    keys: Vec<Keys>,
    view: Vec<u32>,
    pos: Vec<u32>,
    text: String,
    mismatched_only: bool,
    status_filter: usize,
    sort: Option<(Column, bool)>,
}

impl TableData {
    pub fn empty() -> TableData {
        TableData {
            plan: Plan {
                rows: Vec::new(),
                scan_errors: Vec::new(),
                zone_name: String::new(),
            },
            zone: Zone::utc(),
            keys: Vec::new(),
            view: Vec::new(),
            pos: Vec::new(),
            text: String::new(),
            mismatched_only: false,
            status_filter: 0,
            sort: None,
        }
    }

    /// Installs a new plan and rebuilds the view with the current filter and sort.
    pub fn set_plan(&mut self, plan: Plan, zone: Zone) {
        self.zone = zone;
        self.keys = plan.rows.iter().map(|r| self.keys_of(r)).collect();
        self.plan = plan;
        self.rebuild();
    }

    fn keys_of(&self, r: &PlanRow) -> Keys {
        let folder = r
            .file
            .path
            .parent()
            .map(|p| p.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        Keys {
            hay: format!("{}\n{folder}", r.file.name.to_lowercase()),
            name: r.file.name.to_lowercase(),
            pattern: r
                .detection
                .winner()
                .map(|c| c.pattern_id.clone())
                .unwrap_or_default(),
            name_unix: r.name_date.map_or(i64::MIN, |n| n.unix),
            meta_unix: r
                .current
                .as_ref()
                .and_then(|c| c.value.instant_in(&self.zone).ok().flatten())
                .unwrap_or(i64::MIN),
            delta: r.delta_seconds.unwrap_or(i64::MIN),
            precision: r.name_date.map_or(2, |n| match n.precision {
                retime_core::patterns::Precision::Second => 0,
                retime_core::patterns::Precision::DateOnly => 1,
            }),
            status: status_order(r.status),
        }
    }

    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    /// Sets the text filter (name or folder), the mismatched-only switch and the status filter.
    pub fn set_filter(&mut self, text: &str, mismatched_only: bool, status_filter: usize) {
        self.text = text.trim().to_lowercase();
        self.mismatched_only = mismatched_only;
        self.status_filter = status_filter;
        self.rebuild();
    }

    /// Sorts by a column; `None` restores the scan order.
    pub fn set_sort(&mut self, sort: Option<(Column, bool)>) {
        self.sort = sort;
        self.rebuild();
    }

    pub fn sort(&self) -> Option<(Column, bool)> {
        self.sort
    }

    fn passes(&self, i: usize) -> bool {
        let r = &self.plan.rows[i];
        (self.text.is_empty() || self.keys[i].hay.contains(&self.text))
            && (!self.mismatched_only || r.is_mismatched())
            && status_passes(self.status_filter, r.status)
    }

    /// Recomputes the view and the position map.
    pub fn rebuild(&mut self) {
        let mut view: Vec<u32> = (0..self.plan.rows.len())
            .filter(|&i| self.passes(i))
            .map(|i| i as u32)
            .collect();
        if let Some((col, asc)) = self.sort {
            let k = &self.keys;
            view.sort_by(|&a, &b| {
                let (ka, kb) = (&k[a as usize], &k[b as usize]);
                let o = match col {
                    Column::Name => ka.name.cmp(&kb.name),
                    Column::Pattern => ka.pattern.cmp(&kb.pattern),
                    Column::NameDate => ka.name_unix.cmp(&kb.name_unix),
                    Column::MetaDate => ka.meta_unix.cmp(&kb.meta_unix),
                    Column::Delta => ka.delta.cmp(&kb.delta),
                    Column::Precision => ka.precision.cmp(&kb.precision),
                    Column::Status => ka.status.cmp(&kb.status),
                };
                // The scan order breaks ties, so the sort is stable and reversible.
                let o = o.then(a.cmp(&b));
                if asc {
                    o
                } else {
                    o.reverse()
                }
            });
        }
        self.pos = vec![u32::MAX; self.plan.rows.len()];
        for (p, &i) in view.iter().enumerate() {
            self.pos[i as usize] = p as u32;
        }
        self.view = view;
    }

    pub fn view_len(&self) -> usize {
        self.view.len()
    }

    /// The plan index of a view row.
    pub fn plan_index(&self, view_row: usize) -> Option<usize> {
        self.view.get(view_row).map(|&i| i as usize)
    }

    /// The view row of a plan index, when the row is shown.
    pub fn view_position(&self, plan_index: usize) -> Option<usize> {
        self.pos
            .get(plan_index)
            .filter(|&&p| p != u32::MAX)
            .map(|&p| p as usize)
    }

    /// The text of a view row.
    pub fn row_text(&self, view_row: usize) -> Option<RowText> {
        let i = self.plan_index(view_row)?;
        let r = &self.plan.rows[i];
        Some(RowText {
            name: r.file.name.clone(),
            pattern: r
                .detection
                .winner()
                .map_or_else(|| "-".to_string(), |c| c.pattern_id.clone()),
            name_date: name_date_text(r),
            meta_date: meta_text(r, &self.zone),
            delta: r.delta_seconds.map_or_else(|| "-".to_string(), format_delta),
            precision: r
                .name_date
                .map_or_else(|| "-".to_string(), |n| n.precision.label().to_string()),
            status: status_label(r.status).to_string(),
            status_kind: status_kind(r.status),
            selected: r.selected,
            selectable: r.selectable,
            warn: !r.warnings.is_empty(),
            hidden: r.file.hidden,
        })
    }

    /// The detail panel text of a view row.
    pub fn detail(&self, view_row: usize) -> Option<DetailText> {
        let i = self.plan_index(view_row)?;
        let r = &self.plan.rows[i];
        let winner = r.detection.winner;
        let candidates = r
            .detection
            .candidates
            .iter()
            .enumerate()
            .map(|(n, c)| CandidateText {
                pattern: c.pattern_id.clone(),
                matched: c.matched.clone(),
                result: match &c.outcome {
                    Ok(p) => parsed_text(*p, &self.zone),
                    Err(e) => reason_text(*e).to_string(),
                },
                winner: winner == Some(n),
            })
            .collect();
        Some(DetailText {
            name: r.file.name.clone(),
            folder: r
                .file
                .path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            reason: selection_reason(r),
            engine: r.engine.as_str().to_string(),
            warnings: r.warnings.join("\n"),
            candidates,
        })
    }

    /// Flips the selection of a view row. Returns the new state, or `None` for a missing row.
    pub fn toggle(&mut self, view_row: usize) -> Option<bool> {
        let i = self.plan_index(view_row)?;
        Some(self.plan.toggle(i))
    }

    /// Sets the selection of one view row; a row that is not selectable stays unselected.
    pub fn set_selected(&mut self, view_row: usize, on: bool) {
        if let Some(i) = self.plan_index(view_row) {
            let r = &mut self.plan.rows[i];
            r.selected = on && r.selectable;
        }
    }

    /// Selects every selectable row that is shown (SEL-4).
    pub fn select_shown(&mut self) {
        for &i in &self.view {
            let r = &mut self.plan.rows[i as usize];
            r.selected = r.selectable;
        }
    }

    /// Clears the selection of every row that is shown (SEL-4).
    pub fn clear_shown(&mut self) {
        for &i in &self.view {
            self.plan.rows[i as usize].selected = false;
        }
    }

    /// Inverts the selection of every selectable row that is shown (SEL-4).
    pub fn invert_shown(&mut self) {
        for &i in &self.view {
            let r = &mut self.plan.rows[i as usize];
            if r.selectable {
                r.selected = !r.selected;
            }
        }
    }

    /// Selects the flagged rows and clears the others (SEL-4).
    pub fn select_flagged(&mut self) {
        self.plan.select_flagged();
    }

    /// Selected, writable rows of the whole plan: the number on the Apply button (SEL-4).
    pub fn selected_count(&self) -> usize {
        self.plan.selected_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retime_core::job::JobControl;
    use retime_core::pipeline::{plan_folder, PipelineOptions};
    use std::path::PathBuf;

    /// A scratch folder of empty files; their dates are unreadable, so every row is `unknown`.
    fn plan_of(names: &[&str], tag: &str) -> (PathBuf, Plan) {
        let dir = std::env::temp_dir().join(format!("retime-table-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        for n in names {
            std::fs::write(dir.join(n), b"").expect("file");
        }
        let mut opts = PipelineOptions::new(Zone::named("Asia/Bangkok").expect("zone"));
        opts.exiftool = None;
        let plan = plan_folder(&dir, &opts, &JobControl::new()).expect("plan");
        (dir, plan)
    }

    fn table(names: &[&str], tag: &str) -> (PathBuf, TableData) {
        let (dir, plan) = plan_of(names, tag);
        let mut t = TableData::empty();
        t.set_plan(plan, Zone::named("Asia/Bangkok").expect("zone"));
        (dir, t)
    }

    const NAMES: [&str; 6] = [
        "IMG_20250105_220723.jpg",
        "VID_20240301_101500.mp4",
        "holiday.jpg",
        "Screenshot_20250629-020900.png",
        "voice_20240102_030405.mp3",
        "IMG-20250105-WA0001.jpg",
    ];

    #[test]
    fn delta_text_is_short_and_signed() {
        assert_eq!(format_delta(0), "0s");
        assert_eq!(format_delta(42), "+42s");
        assert_eq!(format_delta(-125), "-2m 05s");
        assert_eq!(format_delta(3 * 3600 + 5 * 60), "+3h 05m");
        assert_eq!(format_delta(-(2 * 86_400 + 5 * 3600)), "-2d 5h");
        assert_eq!(format_delta(99 * 86_400 + 23 * 3600), "+99d 23h");
        assert_eq!(format_delta(1798 * 86_400 + 10 * 3600), "+1798d");
        assert_eq!(format_delta(-(36_500 * 86_400)), "-36500d");
        // The longest text of a realistic gap fits the Delta column (Cols.delta, 96 px):
        // 10 characters of 13 px Consolas take about 72 px plus the cell padding.
        let longest = ["+99d 23h", "-99h 59m", "+1798d", "-36500d", "-59m 59s"]
            .iter()
            .map(|s| s.chars().count())
            .max()
            .unwrap_or(0);
        assert!(longest <= 10, "{longest} characters");
    }

    #[test]
    fn rows_carry_name_date_pattern_precision_and_status_text() {
        let (dir, t) = table(&NAMES, "text");
        assert_eq!(t.view_len(), 6);
        let find = |name: &str| (0..t.view_len()).find(|&i| t.row_text(i).is_some_and(|r| r.name == name));
        let a = t
            .row_text(find("IMG_20250105_220723.jpg").expect("row"))
            .expect("text");
        assert_eq!(a.pattern, "prefixed-underscore");
        assert_eq!(a.name_date, "2025-01-05 22:07:23");
        assert_eq!(a.precision, "exact");
        assert_eq!(a.meta_date, "unknown");
        assert_eq!(a.status, "Ready");
        assert!(a.selected, "an unreadable date is selected like a missing one");
        let h = t.row_text(find("holiday.jpg").expect("row")).expect("text");
        assert_eq!(h.status, "No pattern");
        assert_eq!(h.name_date, "-");
        assert!(!h.selected && !h.selectable);
        let w = t
            .row_text(find("IMG-20250105-WA0001.jpg").expect("row"))
            .expect("text");
        assert_eq!(w.precision, "date only");
        assert_eq!(w.name_date, "2025-01-05 12:00:00");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn text_filter_matches_name_or_folder_case_insensitively() {
        let (dir, mut t) = table(&NAMES, "filter");
        t.set_filter("IMG", false, 0);
        assert_eq!(t.view_len(), 2);
        t.set_filter("retime-table-filter", false, 0);
        assert_eq!(t.view_len(), 6, "the folder name matches every row");
        t.set_filter("zzz", false, 0);
        assert_eq!(t.view_len(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn mismatched_only_and_status_filters_follow_the_plan() {
        let (dir, mut t) = table(&NAMES, "mism");
        t.set_filter("", true, 0);
        // 5 rows have a date; holiday.jpg has none. Unreadable files count as mismatched.
        assert_eq!(t.view_len(), 5);
        t.set_filter("", false, 4);
        assert_eq!(t.view_len(), 1, "No match");
        t.set_filter("", false, 1);
        assert_eq!(t.view_len(), 5, "Ready");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sorting_by_name_date_and_status_in_both_directions() {
        let (dir, mut t) = table(&NAMES, "sort");
        t.set_sort(Some((Column::Name, true)));
        let names: Vec<_> = (0..t.view_len())
            .map(|i| t.row_text(i).expect("r").name)
            .collect();
        let mut expect = names.clone();
        expect.sort_by_key(|n| n.to_lowercase());
        assert_eq!(names, expect);
        t.set_sort(Some((Column::NameDate, false)));
        let first = t.row_text(0).expect("row");
        assert_eq!(
            first.name, "Screenshot_20250629-020900.png",
            "newest name date first"
        );
        t.set_sort(Some((Column::Status, true)));
        assert_eq!(t.row_text(t.view_len() - 1).expect("row").status, "No pattern");
        t.set_sort(None);
        assert_eq!(t.view_len(), 6);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn select_all_none_invert_and_flagged_follow_sel_4_on_the_shown_rows() {
        let (dir, mut t) = table(&NAMES, "sel");
        assert_eq!(t.selected_count(), 5);
        t.clear_shown();
        assert_eq!(t.selected_count(), 0);
        t.select_shown();
        assert_eq!(t.selected_count(), 5, "the unselectable row stays out");
        t.set_filter("IMG", false, 0);
        t.clear_shown();
        assert_eq!(t.selected_count(), 3, "only the two shown rows were cleared");
        t.invert_shown();
        assert_eq!(t.selected_count(), 5);
        t.select_flagged();
        assert_eq!(
            t.selected_count(),
            0,
            "no row is flagged when no valid date differs"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn toggling_a_row_that_is_not_selectable_keeps_it_unselected() {
        let (dir, mut t) = table(&NAMES, "tog");
        let row = (0..t.view_len())
            .find(|&i| t.row_text(i).is_some_and(|r| r.name == "holiday.jpg"))
            .expect("row");
        assert_eq!(t.toggle(row), Some(false));
        let ok = (0..t.view_len())
            .find(|&i| {
                t.row_text(i)
                    .is_some_and(|r| r.name == "voice_20240102_030405.mp3")
            })
            .expect("row");
        assert_eq!(t.toggle(ok), Some(false), "was selected, now cleared");
        assert_eq!(t.toggle(ok), Some(true));
        assert_eq!(t.toggle(999), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_detail_lists_every_candidate_marks_the_winner_and_gives_the_reason() {
        let (dir, t) = table(&["Screenshot_20250629-020900.png", "holiday.jpg"], "det");
        let shot = (0..t.view_len())
            .find(|&i| t.row_text(i).is_some_and(|r| r.name.starts_with("Screenshot")))
            .expect("row");
        let d = t.detail(shot).expect("detail");
        assert!(
            d.candidates.len() >= 2,
            "compact-underscore and screenshot-compact both match"
        );
        assert_eq!(d.candidates.iter().filter(|c| c.winner).count(), 1);
        let w = d.candidates.iter().find(|c| c.winner).expect("winner");
        assert_eq!(w.pattern, "screenshot-compact");
        assert_eq!(w.result, "2025-06-29 02:09:00");
        assert!(d.reason.contains("could not be read"), "{}", d.reason);
        let none = (0..t.view_len())
            .find(|&i| t.row_text(i).is_some_and(|r| r.name == "holiday.jpg"))
            .expect("row");
        let d = t.detail(none).expect("detail");
        assert!(d.candidates.is_empty());
        assert!(d.reason.contains("no pattern matched"), "{}", d.reason);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn view_positions_map_back_to_plan_rows() {
        let (dir, mut t) = table(&NAMES, "pos");
        t.set_sort(Some((Column::Name, false)));
        for v in 0..t.view_len() {
            let p = t.plan_index(v).expect("index");
            assert_eq!(t.view_position(p), Some(v));
        }
        t.set_filter("voice", false, 0);
        let p = (0..NAMES.len())
            .find(|&i| t.plan.rows[i].file.name == "IMG_20250105_220723.jpg")
            .expect("row");
        assert_eq!(t.view_position(p), None, "a filtered-out row has no position");
        let _ = std::fs::remove_dir_all(dir);
    }
}
