//! The plan: one row per file with its detection, current metadata date, status and selection
//! (PRV-2, SEL-1 to SEL-6, DET-13, RTM-D11, RTM-D12, RTM-D19, RTM-D27).

use crate::detect::{Detection, FailReason, ParsedDate};
use crate::error::Result;
use crate::kinds::Engine;
use crate::patterns::Precision;
use crate::read::{MetaDate, MetaValue, ReadOutcome};
use crate::scan::{ScanError, ScannedFile};
use crate::time::{DstWarning, Wall, Zone};

/// Seconds around a file system time inside which a metadata date counts as a copy stamp (SEL-2).
pub const COPY_STAMP_WINDOW: i64 = 120;
/// Seconds in one day, the distance beyond which a copy stamp is bogus (SEL-2).
const DAY: i64 = 86_400;

/// The status of a row (PRV-2). The last four values are set by `apply`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStatus {
    /// Metadata is missing or bogus and will be written.
    Ready,
    /// A valid metadata date differs from the name date; not selected by default.
    Flagged,
    /// Metadata already equals the name date to the second.
    Unchanged,
    /// No usable date in the name.
    NoMatch(FailReason),
    /// No writer exists and file times are off.
    Unsupported,
    /// No metadata writer exists; only file times are written.
    FileTimesOnly,
    Written,
    Skipped,
    Failed,
    Cancelled,
}

impl RowStatus {
    pub fn label(self) -> &'static str {
        match self {
            RowStatus::Ready => "Ready",
            RowStatus::Flagged => "Flagged",
            RowStatus::Unchanged => "Unchanged",
            RowStatus::NoMatch(_) => "NoMatch",
            RowStatus::Unsupported => "Unsupported",
            RowStatus::FileTimesOnly => "FileTimesOnly",
            RowStatus::Written => "Written",
            RowStatus::Skipped => "Skipped",
            RowStatus::Failed => "Failed",
            RowStatus::Cancelled => "Cancelled",
        }
    }
}

/// Why a metadata date counts as bogus (SEL-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BogusReason {
    /// Year 1971 or earlier.
    OldYear,
    /// Exactly 1904-01-01 00:00:00, the QuickTime zero.
    QuickTimeZero,
    /// Exactly 1970-01-01 00:00:00, the Unix zero.
    UnixZero,
    /// Within 120 seconds of the file's created or modified time and more than a day from the name date.
    CopyStamp,
}

/// The rule that decided the selection of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionRule {
    /// No date in the name (SEL-3).
    NoMatch,
    /// No writer and file times off (SEL-3).
    Unsupported,
    /// Metadata equals the name date (SEL-3, SEL-6).
    Unchanged,
    /// A valid metadata date differs (SEL-1): flagged, not selected.
    ValidDiffers,
    /// The file holds no date (SEL-2): selected.
    Missing,
    /// The file could not be read, shown as `unknown` (SEL-5): selected like a missing date.
    Unknown,
    /// The metadata date is bogus (SEL-2): selected.
    Bogus(BogusReason),
}

/// How the time of a name date was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSource {
    /// The name holds the time.
    Name,
    /// The name holds a date only and the metadata time of day on that day was kept (DET-13).
    KeptMetadataTime,
    /// The name holds a date only; 12:00:00 local was used (DET-13).
    Noon,
}

/// The date of a name in the chosen zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameDate {
    /// The instant, Unix seconds.
    pub unix: i64,
    /// The wall clock in the chosen zone.
    pub wall: Wall,
    /// The zone offset at that instant, seconds east of UTC.
    pub offset_seconds: i32,
    pub precision: Precision,
    pub time_source: TimeSource,
    /// Set when the local time fell in a daylight saving gap or fold (TZ-4).
    pub dst: Option<DstWarning>,
}

/// One row of the plan.
#[derive(Debug, Clone)]
pub struct PlanRow {
    pub file: ScannedFile,
    pub detection: Detection,
    /// The name date in the chosen zone; `None` when the name holds no valid date.
    pub name_date: Option<NameDate>,
    /// The current metadata date; `None` when missing or unreadable.
    pub current: Option<MetaDate>,
    /// Why the file could not be read (the `unknown` case of SEL-5).
    pub read_error: Option<String>,
    /// The name date minus the metadata date in seconds, when both are instants.
    pub delta_seconds: Option<i64>,
    pub status: RowStatus,
    pub rule: SelectionRule,
    /// The row may be selected for writing.
    pub selectable: bool,
    pub selected: bool,
    pub engine: Engine,
    /// Warnings shown in the row and written to the report (PRV-2).
    pub warnings: Vec<String>,
}

impl PlanRow {
    /// True when the metadata date differs from the name date, including missing and bogus
    /// (the "mismatched only" filter of PRV-3).
    pub fn is_mismatched(&self) -> bool {
        self.name_date.is_some()
            && !matches!(
                self.status,
                RowStatus::Unchanged | RowStatus::NoMatch(_) | RowStatus::Unsupported
            )
            && self.rule != SelectionRule::Unchanged
    }

    /// True when the row will be written: selected and selectable.
    pub fn will_write(&self) -> bool {
        self.selected && self.selectable
    }
}

/// Counters of PRV-4.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanSummary {
    pub total: usize,
    /// Files with a valid detection.
    pub ok: usize,
    pub no_match: usize,
    pub no_pattern: usize,
    pub invalid_date: usize,
    pub out_of_range: usize,
    pub skipped: usize,
    pub unsupported: usize,
    pub failed: usize,
}

/// The whole plan of a run.
#[derive(Debug, Clone)]
pub struct Plan {
    pub rows: Vec<PlanRow>,
    /// Enumeration errors of the scan (SCN-6, RPT-3).
    pub scan_errors: Vec<ScanError>,
    pub zone_name: String,
}

/// Parameters of a plan.
#[derive(Debug, Clone)]
pub struct PlanOptions {
    pub zone: Zone,
    /// Write file times (WRT-6); decides `FileTimesOnly` against `Unsupported` (WRT-8).
    pub set_file_times: bool,
}

impl Plan {
    /// The counters of PRV-4.
    pub fn summary(&self) -> PlanSummary {
        let mut s = PlanSummary {
            total: self.rows.len(),
            ..PlanSummary::default()
        };
        for r in &self.rows {
            match r.status {
                RowStatus::NoMatch(reason) => {
                    s.no_match += 1;
                    match reason {
                        FailReason::NoPattern => s.no_pattern += 1,
                        FailReason::InvalidDate => s.invalid_date += 1,
                        FailReason::OutOfRange => s.out_of_range += 1,
                    }
                }
                RowStatus::Unsupported => {
                    s.ok += 1;
                    s.unsupported += 1;
                }
                RowStatus::Skipped => {
                    s.ok += 1;
                    s.skipped += 1;
                }
                RowStatus::Failed => {
                    s.ok += 1;
                    s.failed += 1;
                }
                _ => s.ok += 1,
            }
        }
        s
    }

    /// The count on the "Apply N files" button (SEL-4).
    pub fn selected_count(&self) -> usize {
        self.rows.iter().filter(|r| r.will_write()).count()
    }

    /// Selects every selectable row.
    pub fn select_all(&mut self) {
        for r in &mut self.rows {
            r.selected = r.selectable;
        }
    }

    /// Clears every selection.
    pub fn select_none(&mut self) {
        for r in &mut self.rows {
            r.selected = false;
        }
    }

    /// Inverts the selection of every selectable row.
    pub fn invert_selection(&mut self) {
        for r in &mut self.rows {
            if r.selectable {
                r.selected = !r.selected;
            }
        }
    }

    /// Selects the flagged rows (a valid metadata date that differs) and clears the others.
    pub fn select_flagged(&mut self) {
        for r in &mut self.rows {
            r.selected = r.selectable && r.rule == SelectionRule::ValidDiffers;
        }
    }

    /// Toggles one row; a row that is not selectable stays unselected. Returns the new state.
    pub fn toggle(&mut self, index: usize) -> bool {
        match self.rows.get_mut(index) {
            Some(r) if r.selectable => {
                r.selected = !r.selected;
                r.selected
            }
            _ => false,
        }
    }
}

/// The metadata value compared to a name date: instant when it has one.
fn current_instant(cur: Option<&MetaDate>, zone: &Zone) -> Result<Option<i64>> {
    match cur {
        Some(c) => c.value.instant_in(zone),
        None => Ok(None),
    }
}

/// The name date of a detection in the chosen zone, plus whether the current metadata already
/// equals it (SEL-6, DET-13).
fn name_date(det: &ParsedDate, cur: Option<&MetaDate>, zone: &Zone) -> Result<(NameDate, bool)> {
    match *det {
        ParsedDate::Local(w) => {
            let r = zone.resolve_local(w)?;
            let nd = NameDate {
                unix: r.unix,
                wall: r.wall,
                offset_seconds: r.offset_seconds,
                precision: Precision::Second,
                time_source: TimeSource::Name,
                dst: r.warning,
            };
            let equal = current_instant(cur, zone)? == Some(r.unix);
            Ok((nd, equal))
        }
        ParsedDate::Instant(t) => {
            let l = zone.local(t)?;
            let nd = NameDate {
                unix: t,
                wall: l.wall,
                offset_seconds: l.offset_seconds,
                precision: Precision::Second,
                time_source: TimeSource::Name,
                dst: None,
            };
            let equal = current_instant(cur, zone)? == Some(t);
            Ok((nd, equal))
        }
        ParsedDate::DateOnly(d) => {
            if let Some(c) = cur {
                match c.value {
                    // A day-precision metadata value on the same day already matches.
                    MetaValue::Day(cd) if cd == d => {
                        let noon = zone.resolve_local(d.at(12, 0, 0, 0))?;
                        let nd = NameDate {
                            unix: noon.unix,
                            wall: noon.wall,
                            offset_seconds: noon.offset_seconds,
                            precision: Precision::DateOnly,
                            time_source: TimeSource::Noon,
                            dst: noon.warning,
                        };
                        return Ok((nd, true));
                    }
                    _ => {
                        if let Some(t) = c.value.instant_in(zone)? {
                            let l = zone.local(t)?;
                            if l.wall.date() == d {
                                let nd = NameDate {
                                    unix: t,
                                    wall: l.wall,
                                    offset_seconds: l.offset_seconds,
                                    precision: Precision::DateOnly,
                                    time_source: TimeSource::KeptMetadataTime,
                                    dst: None,
                                };
                                return Ok((nd, true));
                            }
                        }
                    }
                }
            }
            let noon = zone.resolve_local(d.at(12, 0, 0, 0))?;
            let nd = NameDate {
                unix: noon.unix,
                wall: noon.wall,
                offset_seconds: noon.offset_seconds,
                precision: Precision::DateOnly,
                time_source: TimeSource::Noon,
                dst: noon.warning,
            };
            Ok((nd, false))
        }
    }
}

/// The bogus-date rule of SEL-2 for a metadata date that differs from the name date.
fn bogus_reason(
    cur: &MetaDate,
    name_unix: i64,
    file: &ScannedFile,
    zone: &Zone,
) -> Result<Option<BogusReason>> {
    let v = &cur.value;
    let stored_wall = match *v {
        MetaValue::Instant(t) => crate::time::utc_wall(t).ok(),
        MetaValue::Wall { wall, .. } => Some(wall),
        _ => None,
    };
    if let Some(w) = stored_wall {
        let zero = |y: i16, mo: i8, d: i8| {
            w.year() == y
                && w.month() == mo
                && w.day() == d
                && w.hour() == 0
                && w.minute() == 0
                && w.second() == 0
        };
        if zero(1904, 1, 1) {
            return Ok(Some(BogusReason::QuickTimeZero));
        }
        if zero(1970, 1, 1) {
            return Ok(Some(BogusReason::UnixZero));
        }
    }
    if v.stored_year() <= 1971 {
        return Ok(Some(BogusReason::OldYear));
    }
    if let Some(t) = v.instant_in(zone)? {
        let near_fs = [file.created, file.modified]
            .into_iter()
            .flatten()
            .any(|f| (t - f).abs() <= COPY_STAMP_WINDOW);
        if near_fs && (name_unix - t).abs() > DAY {
            return Ok(Some(BogusReason::CopyStamp));
        }
    }
    Ok(None)
}

/// Builds the row of one file.
pub fn plan_row(
    file: &ScannedFile,
    detection: Detection,
    read: &ReadOutcome,
    opts: &PlanOptions,
) -> Result<PlanRow> {
    let engine = file.capability.engine;
    let mut warnings = Vec::new();
    let current = read.date.clone();
    let mut row = PlanRow {
        file: file.clone(),
        name_date: None,
        read_error: read.error.clone(),
        delta_seconds: None,
        status: RowStatus::Ready,
        rule: SelectionRule::Missing,
        selectable: false,
        selected: false,
        engine,
        warnings: Vec::new(),
        current,
        detection,
    };
    if let Some(e) = &row.read_error {
        warnings.push(format!("metadata date unknown: {e}"));
    }
    if let Some(named) = &file.named_ext {
        warnings.push(format!(
            "the file is a {} named .{named}; it is written as a {}",
            file.ext.to_ascii_uppercase(),
            file.ext.to_ascii_uppercase()
        ));
    }
    let Some(parsed) = row.detection.date() else {
        let reason = row.detection.reason().unwrap_or(FailReason::NoPattern);
        row.status = RowStatus::NoMatch(reason);
        row.rule = SelectionRule::NoMatch;
        row.warnings = warnings;
        return Ok(row);
    };
    let (nd, equal) = name_date(&parsed, row.current.as_ref(), &opts.zone)?;
    if let Some(w) = nd.dst {
        warnings.push(w.message().to_string());
    }
    if nd.time_source == TimeSource::Noon {
        warnings.push("name holds a date only; 12:00:00 local time used".to_string());
    }
    row.name_date = Some(nd);
    row.delta_seconds = current_instant(row.current.as_ref(), &opts.zone)?.map(|t| nd.unix - t);
    let no_writer = !engine.writes_metadata();
    if no_writer && !opts.set_file_times {
        row.status = RowStatus::Unsupported;
        row.rule = SelectionRule::Unsupported;
        row.warnings = warnings;
        return Ok(row);
    }
    row.selectable = true;
    if equal {
        row.status = RowStatus::Unchanged;
        row.rule = SelectionRule::Unchanged;
        row.selectable = false;
        row.warnings = warnings;
        return Ok(row);
    }
    let base_status = if no_writer {
        RowStatus::FileTimesOnly
    } else {
        RowStatus::Ready
    };
    match &row.current {
        None if row.read_error.is_some() => {
            row.rule = SelectionRule::Unknown;
            row.status = base_status;
        }
        None => {
            row.rule = SelectionRule::Missing;
            row.status = base_status;
        }
        Some(cur) => match bogus_reason(cur, nd.unix, file, &opts.zone)? {
            Some(b) => {
                row.rule = SelectionRule::Bogus(b);
                row.status = base_status;
            }
            None => {
                row.rule = SelectionRule::ValidDiffers;
                row.status = if no_writer {
                    RowStatus::FileTimesOnly
                } else {
                    RowStatus::Flagged
                };
            }
        },
    }
    // SEL-1 and SEL-2; a hidden row is never preselected (SCN-7).
    let preselect = matches!(
        row.rule,
        SelectionRule::Missing | SelectionRule::Unknown | SelectionRule::Bogus(_)
    );
    row.selected = preselect && !file.hidden;
    row.warnings = warnings;
    Ok(row)
}

/// Builds the plan from the scan, the detections and the reads. The three lists are parallel.
pub fn build_plan(
    files: &[ScannedFile],
    detections: Vec<Detection>,
    reads: &[ReadOutcome],
    scan_errors: Vec<ScanError>,
    opts: &PlanOptions,
) -> Result<Plan> {
    let mut rows = Vec::with_capacity(files.len());
    let default_read = ReadOutcome::default();
    for (i, (file, det)) in files.iter().zip(detections).enumerate() {
        rows.push(plan_row(file, det, reads.get(i).unwrap_or(&default_read), opts)?);
    }
    Ok(Plan {
        rows,
        scan_errors,
        zone_name: opts.zone.name().to_string(),
    })
}
