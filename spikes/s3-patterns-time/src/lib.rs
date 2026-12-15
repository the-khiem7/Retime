//! Spike S3 prototype: the 17 built-in name patterns of the Retime pack,
//! token-bounded, strict calendar validation, specificity winner, date-only class.

use regex::Regex;

const Y: &str = "(?P<year>[0-9]{4})";
const MO: &str = "(?P<mon>[0-9]{2})";
const D: &str = "(?P<day>[0-9]{2})";
const H: &str = "(?P<hour>[0-9]{2})";
const MI: &str = "(?P<minute>[0-9]{2})";
const S: &str = "(?P<second>[0-9]{2})";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    DateTime,
    EpochMs,
    EpochS,
    DateOnly,
}

pub struct PatternDef {
    pub name: &'static str,
    pub body: String,
    pub kind: Kind,
    pub re: Regex,
}

fn def(name: &'static str, body: String, kind: Kind, ascii_words: bool) -> PatternDef {
    // Proposed fix: ASCII-only case folding for the literal words, so U+017F (long s)
    // and U+212A (Kelvin sign) cannot satisfy `Screenshot`, `WhatsApp`, `Snapchat` ...
    let body = if ascii_words { body.replace("(?i:", "(?i-u:") } else { body };
    let full = format!("(?:^|[^0-9])(?P<span>{body})(?:$|[^0-9])");
    let re = Regex::new(&full).unwrap_or_else(|e| panic!("pattern {name}: {e}"));
    PatternDef { name, body, kind, re }
}

/// The pattern table of the pack, in tie-break order. `proposed` applies the fixes
/// recommended by this spike (none change the 17 bodies; see the report).
pub fn table(proposed: bool) -> Vec<PatternDef> {
    let ascii_words = proposed;
    let ymd_hms_compact = format!("{Y}{MO}{D}{H}{MI}{S}");
    vec![
        def("prefixed-compact", format!("(?i:IMG|VID|PXL){ymd_hms_compact}"), Kind::DateTime, ascii_words),
        def(
            "prefixed-underscore",
            format!("(?i:IMG|VID|PXL)[_-]{Y}{MO}{D}[_-]{H}{MI}{S}(?:[0-9]{{3}})?"),
            Kind::DateTime, ascii_words,
        ),
        def("compact-underscore", format!("{Y}{MO}{D}[_-]{H}{MI}{S}"), Kind::DateTime, ascii_words),
        def("compact-14", ymd_hms_compact.clone(), Kind::DateTime, ascii_words),
        def(
            "dashed-dot",
            format!("{Y}[-_]{MO}[-_]{D}[_ ]{H}\\.{MI}\\.{S}"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "screenshot-space",
            format!("(?i:Screenshot) {Y}-{MO}-{D} {H}{MI}{S}"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "screenshot-dashed",
            format!("(?i:Screenshot)[_ ]{Y}-{MO}-{D}-{H}-{MI}-{S}(?:-[0-9]{{3}})?"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "screenshot-compact",
            format!("(?i:Screenshot)[_ ]{Y}{MO}{D}[-_]{H}{MI}{S}"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "whatsapp-image",
            format!("(?i:WhatsApp (?:Image|Video)) {Y}-{MO}-{D} at {H}\\.{MI}\\.{S}"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "retouch",
            format!("(?i:retouch_){Y}{MO}{D}{H}{MI}{S}[0-9]{{2}}"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "telegram",
            format!("(?i:photo|video)_{Y}-{MO}-{D}_{H}-{MI}-{S}"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "dji",
            format!("(?i:DJI)_{ymd_hms_compact}_[0-9]{{4}}(?:_[A-Za-z])?"),
            Kind::DateTime, ascii_words,
        ),
        def(
            "epoch-ms-prefixed",
            "(?i:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{13})".to_string(),
            Kind::EpochMs, ascii_words,
        ),
        def(
            "epoch-s-prefixed",
            "(?i:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{10})".to_string(),
            Kind::EpochS, ascii_words,
        ),
        def("epoch-ms-bare", "(?P<epoch>[0-9]{13})".to_string(), Kind::EpochMs, ascii_words),
        def(
            "whatsapp-classic",
            format!("(?i:IMG|VID)-{Y}{MO}{D}-WA[0-9]{{4}}"),
            Kind::DateOnly, ascii_words,
        ),
        def(
            "whatsapp-image-date",
            format!("(?i:WhatsApp (?:Image|Video)) {Y}-{MO}-{D}"),
            Kind::DateOnly, ascii_words,
        ),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NoPattern,
    InvalidDate,
    OutOfRange,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::NoPattern => "NoPattern",
            Reason::InvalidDate => "InvalidDate",
            Reason::OutOfRange => "OutOfRange",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Naive local wall-clock time.
    Local { y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32 },
    /// Epoch instant in whole seconds.
    Instant(i64),
    /// Date only, time unknown.
    DateOnly { y: i32, mo: u32, d: u32 },
}

impl Parsed {
    pub fn display(&self) -> String {
        match self {
            Parsed::Local { y, mo, d, h, mi, s } => {
                format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
            }
            Parsed::Instant(t) => {
                let (y, mo, d, h, mi, s) = civil_from_epoch(*t);
                format!("epoch {t} = {y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}Z")
            }
            Parsed::DateOnly { y, mo, d } => format!("date-only {y:04}-{mo:02}-{d:02}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub pattern: &'static str,
    pub order: usize,
    pub start: usize,
    pub span: String,
    pub outcome: Result<Parsed, Reason>,
}

#[derive(Debug)]
pub struct Detection {
    pub candidates: Vec<Candidate>,
    pub winner: Option<usize>,
    pub result: Result<Parsed, Reason>,
}

impl Detection {
    pub fn winner_name(&self) -> &'static str {
        self.winner.map(|i| self.candidates[i].pattern).unwrap_or("-")
    }
    pub fn result_text(&self) -> String {
        match &self.result {
            Ok(p) => p.display(),
            Err(r) => r.as_str().to_string(),
        }
    }
    pub fn candidates_text(&self) -> String {
        if self.candidates.is_empty() {
            return "-".into();
        }
        self.candidates
            .iter()
            .map(|c| {
                let o = match &c.outcome {
                    Ok(_) => "ok".to_string(),
                    Err(r) => r.as_str().to_string(),
                };
                format!("{}:`{}`:{}", c.pattern, c.span, o)
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// SCN-9: the stem is the name without the last extension only.
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_epoch(t: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = t.div_euclid(86400);
    let rem = t.rem_euclid(86400);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        y as i32,
        m as u32,
        d as u32,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
        (rem % 60) as u32,
    )
}

pub fn epoch_from_civil(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
    days_from_civil(y as i64, mo as i64, d as i64) * 86400 + (h * 3600 + mi * 60 + s) as i64
}

/// Current calendar year from the system clock (UTC).
pub fn current_year() -> i32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_epoch(now).0
}

/// Strict validation (DET-5). Year 0000 and impossible calendar values are
/// `InvalidDate`; a valid calendar date outside the year range is `OutOfRange`.
pub fn validate(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32, max_year: i32) -> Result<(), Reason> {
    if y == 0 || !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) || h > 23 || mi > 59 || s > 59 {
        return Err(Reason::InvalidDate);
    }
    if y < 1970 || y > max_year {
        return Err(Reason::OutOfRange);
    }
    Ok(())
}

fn num<T: std::str::FromStr>(c: &regex::Captures, g: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    c.name(g).unwrap().as_str().parse().unwrap()
}

fn parse(kind: Kind, c: &regex::Captures, max_year: i32) -> Result<Parsed, Reason> {
    match kind {
        Kind::DateTime => {
            let (y, mo, d, h, mi, s): (i32, u32, u32, u32, u32, u32) = (
                num(c, "year"),
                num(c, "mon"),
                num(c, "day"),
                num(c, "hour"),
                num(c, "minute"),
                num(c, "second"),
            );
            validate(y, mo, d, h, mi, s, max_year)?;
            Ok(Parsed::Local { y, mo, d, h, mi, s })
        }
        Kind::DateOnly => {
            let (y, mo, d): (i32, u32, u32) = (num(c, "year"), num(c, "mon"), num(c, "day"));
            validate(y, mo, d, 0, 0, 0, max_year)?;
            Ok(Parsed::DateOnly { y, mo, d })
        }
        Kind::EpochMs | Kind::EpochS => {
            let raw: i64 = num(c, "epoch");
            let secs = if kind == Kind::EpochMs { raw / 1000 } else { raw };
            // DET-12: 1_000_000_000 s up to the end of the current year plus 1.
            let end = epoch_from_civil(max_year + 1, 1, 1, 0, 0, 0);
            if secs < 1_000_000_000 || secs >= end {
                return Err(Reason::OutOfRange);
            }
            Ok(Parsed::Instant(secs))
        }
    }
}

/// DET-3: every pattern that matches, in every position, with parsed date or reason.
pub fn detect(table: &[PatternDef], file_name: &str, max_year: i32) -> Detection {
    let st = stem(file_name);
    let mut candidates = Vec::new();
    for (order, p) in table.iter().enumerate() {
        let mut from = 0usize;
        while from <= st.len() {
            let Some(c) = p.re.captures_at(st, from) else { break };
            let whole = c.get(0).unwrap();
            let span = c.name("span").unwrap();
            candidates.push(Candidate {
                pattern: p.name,
                order,
                start: span.start(),
                span: span.as_str().to_string(),
                outcome: parse(p.kind, &c, max_year),
            });
            // Step one char past the start of the whole match (boundary chars are
            // consumed by the regex, so adjacent tokens need this manual stepping).
            let step = st[whole.start()..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1);
            from = whole.start() + step;
        }
    }
    // DET-4: longest span in characters among valid candidates; ties by table order, then position.
    let mut winner: Option<usize> = None;
    for (i, c) in candidates.iter().enumerate() {
        if c.outcome.is_err() {
            continue;
        }
        let better = match winner {
            None => true,
            Some(w) => {
                let cw = &candidates[w];
                let (lc, lw) = (c.span.chars().count(), cw.span.chars().count());
                lc > lw || (lc == lw && (c.order, c.start) < (cw.order, cw.start))
            }
        };
        if better {
            winner = Some(i);
        }
    }
    let result = match winner {
        Some(w) => candidates[w].outcome.clone(),
        None => {
            // DET-6: the failure reason of the most specific (longest span) failed candidate.
            let reason = candidates
                .iter()
                .filter_map(|c| c.outcome.as_ref().err().map(|r| (c.span.chars().count(), c.order, *r)))
                .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
                .map(|x| x.2)
                .unwrap_or(Reason::NoPattern);
            Err(reason)
        }
    };
    Detection { candidates, winner, result }
}


/// Shared time zone test cases, so both time libraries run the same inputs.
pub mod tzcases {
    pub type Civil = (i32, u32, u32, u32, u32, u32);

    /// (zone, label, naive local time)
    pub const LOCAL: &[(&str, &str, Civil)] = &[
        ("Asia/Ho_Chi_Minh", "hcm winter name 2025", (2025, 1, 5, 22, 7, 23)),
        ("Asia/Ho_Chi_Minh", "hcm summer name 2025", (2025, 7, 1, 12, 0, 0)),
        ("Asia/Ho_Chi_Minh", "hcm historic 1970-06-01", (1970, 6, 1, 12, 0, 0)),
        ("Asia/Bangkok", "bangkok historic 1970-06-01", (1970, 6, 1, 12, 0, 0)),
        ("Europe/Berlin", "ber winter", (2025, 1, 5, 22, 7, 23)),
        ("Europe/Berlin", "ber summer", (2025, 7, 1, 12, 0, 0)),
        ("Europe/Berlin", "ber gap 02:00 (first skipped second)", (2025, 3, 30, 2, 0, 0)),
        ("Europe/Berlin", "ber gap 02:30", (2025, 3, 30, 2, 30, 0)),
        ("Europe/Berlin", "ber gap end 03:00 (valid)", (2025, 3, 30, 3, 0, 0)),
        ("Europe/Berlin", "ber fold 02:00 (first repeated second)", (2025, 10, 26, 2, 0, 0)),
        ("Europe/Berlin", "ber fold 02:30", (2025, 10, 26, 2, 30, 0)),
        ("Europe/Berlin", "ber fold end 03:00 (valid)", (2025, 10, 26, 3, 0, 0)),
        ("America/New_York", "ny winter", (2025, 1, 5, 22, 7, 23)),
        ("America/New_York", "ny gap 02:30", (2025, 3, 9, 2, 30, 0)),
        ("America/New_York", "ny fold 01:30", (2025, 11, 2, 1, 30, 0)),
        ("Australia/Lord_Howe", "lord-howe gap 02:15 (30 min gap)", (2025, 10, 5, 2, 15, 0)),
        ("Australia/Lord_Howe", "lord-howe fold 01:45 (30 min fold)", (2025, 4, 6, 1, 45, 0)),
    ];

    /// (zone, epoch seconds)
    pub const EPOCH: &[(&str, i64)] = &[
        ("Asia/Ho_Chi_Minh", 1736114843),
        ("Asia/Tokyo", 1736114843),
        ("Europe/Berlin", 1736114843),
        ("America/New_York", 1736114843),
        // 2025-10-26 00:30:00Z and 01:30:00Z are both 02:30 local in Berlin.
        ("Europe/Berlin", 1761438600),
        ("Europe/Berlin", 1761442200),
        ("America/New_York", 1762061400),
        ("America/New_York", 1762065000),
        // earliest accepted epoch (DET-12)
        ("Asia/Ho_Chi_Minh", 1_000_000_000),
    ];
}

