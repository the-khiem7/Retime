//! Detection of the date in a file name (DET-1 to DET-8, DET-12).
//!
//! `detect` runs once per file. It tries every pattern, keeps every candidate with its parsed
//! date or its failure reason, and picks the winner by specificity (DET-4).

use crate::error::Result;
use crate::kinds::stem_of;
use crate::patterns::{CustomPattern, Pattern, PatternKind, PatternSet, Precision};
use crate::time::{self, Wall};
use jiff::civil::Date;
use regex::Captures;

/// Why no date was found in a name (DET-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailReason {
    /// No pattern matched.
    NoPattern,
    /// A pattern matched but the calendar or clock check failed.
    InvalidDate,
    /// A pattern matched but the year or epoch range check failed.
    OutOfRange,
}

impl FailReason {
    pub fn as_str(self) -> &'static str {
        match self {
            FailReason::NoPattern => "NoPattern",
            FailReason::InvalidDate => "InvalidDate",
            FailReason::OutOfRange => "OutOfRange",
        }
    }
}

/// A date read from a name, before any time zone is applied (DET-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParsedDate {
    /// A naive local wall clock.
    Local(Wall),
    /// An instant, Unix seconds (epoch patterns).
    Instant(i64),
    /// A date with no time of day.
    DateOnly(Date),
}

/// One pattern hit.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub pattern_id: String,
    /// Position of the pattern in the set (the table order).
    pub pattern_index: usize,
    pub kind: PatternKind,
    /// Byte offset of the matched text in the stem.
    pub start: usize,
    /// The matched text (the `span` group).
    pub matched: String,
    pub outcome: std::result::Result<ParsedDate, FailReason>,
}

impl Candidate {
    /// Length of the matched text in characters, the specificity measure of DET-4.
    pub fn span_chars(&self) -> usize {
        self.matched.chars().count()
    }

    pub fn precision(&self) -> Precision {
        self.kind.precision()
    }
}

/// The detection result of one file name.
#[derive(Debug, Clone)]
pub struct Detection {
    /// Every pattern hit, in table order then position (DET-3).
    pub candidates: Vec<Candidate>,
    /// Index into `candidates` of the winner, when a valid candidate exists.
    pub winner: Option<usize>,
    /// The winner's date, or the reason no candidate is valid.
    pub result: std::result::Result<ParsedDate, FailReason>,
}

impl Detection {
    /// The winning candidate.
    pub fn winner(&self) -> Option<&Candidate> {
        self.winner.and_then(|i| self.candidates.get(i))
    }

    /// The failure reason, when there is no winner.
    pub fn reason(&self) -> Option<FailReason> {
        self.result.as_ref().err().copied()
    }

    /// The parsed date, when there is a winner.
    pub fn date(&self) -> Option<ParsedDate> {
        self.result.as_ref().ok().copied()
    }

    /// Precision of the winner.
    pub fn precision(&self) -> Option<Precision> {
        self.winner().map(Candidate::precision)
    }
}

/// Parameters of a detection run.
#[derive(Debug, Clone, Copy)]
pub struct DetectContext {
    /// Newest accepted year (RTM-D22): the current year plus 1 by default.
    pub max_year: i32,
}

impl Default for DetectContext {
    fn default() -> Self {
        Self {
            max_year: time::max_accepted_year(),
        }
    }
}

const MIN_YEAR: i32 = 1970;
/// 2001-09-09 01:46:40 UTC, the first accepted epoch value (DET-12).
const MIN_EPOCH: i64 = 1_000_000_000;

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Strict calendar and clock check first, year range second (DET-5).
fn validate(
    y: i32,
    mo: u32,
    d: u32,
    h: u32,
    mi: u32,
    s: u32,
    max_year: i32,
) -> std::result::Result<(), FailReason> {
    if y == 0 || !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) || h > 23 || mi > 59 || s > 59 {
        return Err(FailReason::InvalidDate);
    }
    if y < MIN_YEAR || y > max_year {
        return Err(FailReason::OutOfRange);
    }
    Ok(())
}

fn group_num(c: &Captures<'_>, name: &str) -> Option<i64> {
    c.name(name).and_then(|m| m.as_str().parse::<i64>().ok())
}

fn parse(kind: PatternKind, c: &Captures<'_>, max_year: i32) -> std::result::Result<ParsedDate, FailReason> {
    let field = |n: &str| group_num(c, n).ok_or(FailReason::InvalidDate);
    match kind {
        PatternKind::DateTime => {
            let (y, mo, d) = (field("year")? as i32, field("mon")? as u32, field("day")? as u32);
            let (h, mi, s) = (
                field("hour")? as u32,
                field("minute")? as u32,
                field("second")? as u32,
            );
            validate(y, mo, d, h, mi, s, max_year)?;
            time::wall(y, mo, d, h, mi, s)
                .map(ParsedDate::Local)
                .ok_or(FailReason::InvalidDate)
        }
        PatternKind::DateOnly => {
            let (y, mo, d) = (field("year")? as i32, field("mon")? as u32, field("day")? as u32);
            validate(y, mo, d, 0, 0, 0, max_year)?;
            let date = i16::try_from(y)
                .ok()
                .zip(i8::try_from(mo).ok())
                .zip(i8::try_from(d).ok())
                .and_then(|((y, m), d)| Date::new(y, m, d).ok());
            date.map(ParsedDate::DateOnly).ok_or(FailReason::InvalidDate)
        }
        PatternKind::EpochMillis | PatternKind::EpochSeconds | PatternKind::EpochAuto => {
            let text = c.name("epoch").map_or("", |m| m.as_str());
            let raw = group_num(c, "epoch").ok_or(FailReason::InvalidDate)?;
            let secs = match kind {
                PatternKind::EpochMillis => raw / 1000,
                PatternKind::EpochSeconds => raw,
                _ => match text.len() {
                    13 => raw / 1000,
                    10 => raw,
                    _ => return Err(FailReason::OutOfRange),
                },
            };
            // Up to the end of the newest accepted year (DET-12).
            let end = time::wall(max_year + 1, 1, 1, 0, 0, 0)
                .and_then(|w| time::instant_with_offset(w, 0).ok())
                .unwrap_or(i64::MAX);
            if secs < MIN_EPOCH || secs >= end {
                return Err(FailReason::OutOfRange);
            }
            Ok(ParsedDate::Instant(secs))
        }
    }
}

fn collect(p: &Pattern, index: usize, stem: &str, max_year: i32, out: &mut Vec<Candidate>) {
    let mut from = 0usize;
    while from <= stem.len() {
        let Some(c) = p.regex().captures_at(stem, from) else {
            break;
        };
        let (Some(whole), Some(span)) = (c.get(0), c.name("span")) else {
            break;
        };
        let duplicate = out
            .iter()
            .any(|o| o.pattern_index == index && o.start == span.start());
        if !duplicate {
            let outcome = parse(p.kind, &c, max_year);
            tracing::trace!(
                target: "retime::detect",
                pattern = %p.id,
                matched = span.as_str(),
                ok = outcome.is_ok(),
                "pattern matched"
            );
            out.push(Candidate {
                pattern_id: p.id.clone(),
                pattern_index: index,
                kind: p.kind,
                start: span.start(),
                matched: span.as_str().to_string(),
                outcome,
            });
        }
        // Search again from one character after the start of this match, so adjacent tokens
        // that share a boundary character are all found (DET-1).
        let step = stem[whole.start()..].chars().next().map_or(1, char::len_utf8);
        from = whole.start() + step;
    }
}

/// Runs every pattern of the set on the stem of `file_name` and picks the winner.
pub fn detect(set: &PatternSet, file_name: &str, ctx: &DetectContext) -> Detection {
    let stem = stem_of(file_name);
    let mut candidates = Vec::new();
    for (index, p) in set.patterns().iter().enumerate() {
        collect(p, index, stem, ctx.max_year, &mut candidates);
    }
    // DET-4: longest span in characters; ties by table order, then by earlier position.
    let mut winner: Option<usize> = None;
    for (i, c) in candidates.iter().enumerate() {
        if c.outcome.is_err() {
            continue;
        }
        let better = match winner.and_then(|w| candidates.get(w)) {
            None => true,
            Some(w) => {
                let (lc, lw) = (c.span_chars(), w.span_chars());
                lc > lw || (lc == lw && (c.pattern_index, c.start) < (w.pattern_index, w.start))
            }
        };
        if better {
            winner = Some(i);
        }
    }
    let result = match winner.and_then(|w| candidates.get(w)) {
        Some(w) => w.outcome,
        None => {
            // DET-6: the reason of the failed candidate with the longest span.
            let reason = candidates
                .iter()
                .filter_map(|c| c.outcome.err().map(|r| (c.span_chars(), c.pattern_index, r)))
                .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
                .map(|x| x.2)
                .unwrap_or(FailReason::NoPattern);
            Err(reason)
        }
    };
    Detection {
        candidates,
        winner,
        result,
    }
}

/// The result of one sample name in the live test of a custom pattern (DET-9).
#[derive(Debug, Clone)]
pub struct SampleResult {
    pub name: String,
    /// The text the pattern matched, when it matched.
    pub matched: Option<String>,
    pub outcome: std::result::Result<ParsedDate, FailReason>,
}

/// Compiles a custom pattern and runs it alone on each sample name. A compile error or a
/// group-contract violation is returned as `Err`; a sample that does not match is `NoPattern`.
pub fn test_custom_pattern(
    custom: &CustomPattern,
    samples: &[&str],
    ctx: &DetectContext,
) -> Result<Vec<SampleResult>> {
    let set = PatternSet::from_patterns(vec![custom.compile()?]);
    Ok(samples
        .iter()
        .map(|name| {
            let d = detect(&set, name, ctx);
            SampleResult {
                name: (*name).to_string(),
                matched: d.candidates.first().map(|c| c.matched.clone()),
                outcome: d.result,
            }
        })
        .collect())
}
