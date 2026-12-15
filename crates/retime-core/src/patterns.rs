//! The pattern table: 17 built-in name patterns and the contract of custom patterns.
//!
//! Every pattern body is wrapped as `(?:^|[^0-9])(?P<span>BODY)(?:$|[^0-9])` (DET-1). Digits are
//! always `[0-9]`; literal words are written `(?i-u:...)` so Unicode case folding never matches
//! (RTM-D30). The order of the table is the first tie-break of the winner rule (DET-4).

use crate::error::{Error, Result};
use regex::Regex;
use std::sync::OnceLock;

const Y: &str = "(?P<year>[0-9]{4})";
const MO: &str = "(?P<mon>[0-9]{2})";
const D: &str = "(?P<day>[0-9]{2})";
const H: &str = "(?P<hour>[0-9]{2})";
const MI: &str = "(?P<minute>[0-9]{2})";
const S: &str = "(?P<second>[0-9]{2})";

/// What a pattern captures and therefore how its text is turned into a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternKind {
    /// Year, month, day, hour, minute, second: a naive local wall clock.
    DateTime,
    /// A 13-digit Unix time in milliseconds: an instant.
    EpochMillis,
    /// A 10-digit Unix time in seconds: an instant.
    EpochSeconds,
    /// A custom epoch group: 13 digits are milliseconds, 10 digits are seconds, others are out of range.
    EpochAuto,
    /// Year, month and day only; the time is unknown (DET-12, DET-13).
    DateOnly,
}

/// How exact the date of a pattern is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// A full date and time.
    Second,
    /// A date only; the time of day is unknown.
    DateOnly,
}

impl Precision {
    /// The label shown in the table.
    pub fn label(self) -> &'static str {
        match self {
            Precision::Second => "exact",
            Precision::DateOnly => "date only",
        }
    }
}

impl PatternKind {
    pub fn precision(self) -> Precision {
        match self {
            PatternKind::DateOnly => Precision::DateOnly,
            _ => Precision::Second,
        }
    }
}

/// One compiled pattern.
#[derive(Debug, Clone)]
pub struct Pattern {
    /// Stable identifier, for example `prefixed-compact`.
    pub id: String,
    /// Human label.
    pub label: String,
    /// The body (the `span` content), as written in the table or by the user after alias mapping.
    pub body: String,
    pub kind: PatternKind,
    /// An example name, for built-in patterns.
    pub example: Option<&'static str>,
    /// False for custom patterns.
    pub builtin: bool,
    regex: Regex,
}

impl Pattern {
    pub(crate) fn regex(&self) -> &Regex {
        &self.regex
    }

    fn compile_wrapped(id: &str, body: &str) -> Result<Regex> {
        let full = format!("(?:^|[^0-9])(?P<span>{body})(?:$|[^0-9])");
        Regex::new(&full).map_err(|e| Error::InvalidPattern {
            id: id.to_string(),
            reason: e.to_string(),
        })
    }

    fn builtin(id: &str, label: &str, body: String, kind: PatternKind, example: &'static str) -> Pattern {
        match Self::compile_wrapped(id, &body) {
            Ok(regex) => Pattern {
                id: id.to_string(),
                label: label.to_string(),
                body,
                kind,
                example: Some(example),
                builtin: true,
                regex,
            },
            // Built-in bodies are constants checked by the tests; a failure here is a build defect.
            Err(e) => panic!("built-in pattern does not compile: {e}"),
        }
    }
}

/// A user-written pattern (DET-9).
#[derive(Debug, Clone)]
pub struct CustomPattern {
    pub id: String,
    pub label: String,
    /// The regular expression with the named groups of DET-2; the aliases `y M d h m s` are accepted.
    pub body: String,
}

impl CustomPattern {
    pub fn new(id: impl Into<String>, label: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            body: body.into(),
        }
    }

    /// Compiles the pattern and checks the group contract.
    pub fn compile(&self) -> Result<Pattern> {
        let id = self.id.as_str();
        if id.is_empty() {
            return Err(invalid(id, "the id is empty"));
        }
        let body = map_aliases(&self.body);
        let regex = Pattern::compile_wrapped(id, &body)?;
        let names: Vec<&str> = regex.capture_names().flatten().collect();
        let has = |g: &str| names.contains(&g);
        let kind = if has("epoch") {
            if ["year", "mon", "day", "hour", "minute", "second"]
                .iter()
                .any(|g| has(g))
            {
                return Err(invalid(id, "an epoch group cannot be mixed with date groups"));
            }
            PatternKind::EpochAuto
        } else {
            let date = ["year", "mon", "day"];
            let time = ["hour", "minute", "second"];
            let missing_date: Vec<&str> = date.iter().copied().filter(|g| !has(g)).collect();
            if !missing_date.is_empty() {
                return Err(invalid(
                    id,
                    &format!(
                        "missing group(s) {}; need year, mon, day (and hour, minute, second) or epoch",
                        missing_date.join(", ")
                    ),
                ));
            }
            let present_time = time.iter().filter(|g| has(g)).count();
            match present_time {
                0 => PatternKind::DateOnly,
                3 => PatternKind::DateTime,
                _ => {
                    let missing: Vec<&str> = time.iter().copied().filter(|g| !has(g)).collect();
                    return Err(invalid(id, &format!("missing group(s) {}", missing.join(", "))));
                }
            }
        };
        let label = if self.label.is_empty() {
            self.id.clone()
        } else {
            self.label.clone()
        };
        Ok(Pattern {
            id: self.id.clone(),
            label,
            body,
            kind,
            example: None,
            builtin: false,
            regex,
        })
    }
}

fn invalid(id: &str, reason: &str) -> Error {
    Error::InvalidPattern {
        id: id.to_string(),
        reason: reason.to_string(),
    }
}

/// Maps the short group names of DET-2 to the full ones, in both `(?P<n>` and `(?<n>` syntax.
fn map_aliases(body: &str) -> String {
    let mut out = body.to_string();
    for (alias, full) in [
        ("y", "year"),
        ("M", "mon"),
        ("d", "day"),
        ("h", "hour"),
        ("m", "minute"),
        ("s", "second"),
    ] {
        out = out.replace(&format!("(?P<{alias}>"), &format!("(?P<{full}>"));
        out = out.replace(&format!("(?<{alias}>"), &format!("(?P<{full}>"));
    }
    out
}

/// An ordered set of patterns: custom patterns first, then the built-in table (DET-9).
#[derive(Debug, Clone)]
pub struct PatternSet {
    patterns: Vec<Pattern>,
}

impl PatternSet {
    /// The 17 built-in patterns.
    pub fn builtin() -> PatternSet {
        PatternSet {
            patterns: builtin_table().to_vec(),
        }
    }

    /// Custom patterns (in the order given) placed before the built-in table.
    pub fn with_custom(custom: &[CustomPattern]) -> Result<PatternSet> {
        let mut patterns: Vec<Pattern> = Vec::with_capacity(custom.len() + 17);
        for c in custom {
            let p = c.compile()?;
            if patterns.iter().any(|q| q.id == p.id) || builtin_table().iter().any(|q| q.id == p.id) {
                return Err(invalid(&p.id, "the id is already used by another pattern"));
            }
            patterns.push(p);
        }
        patterns.extend(builtin_table().iter().cloned());
        Ok(PatternSet { patterns })
    }

    /// A set made of the given compiled patterns only.
    pub fn from_patterns(patterns: Vec<Pattern>) -> PatternSet {
        PatternSet { patterns }
    }

    pub fn patterns(&self) -> &[Pattern] {
        &self.patterns
    }

    pub fn len(&self) -> usize {
        self.patterns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }
}

fn builtin_table() -> &'static [Pattern] {
    static TABLE: OnceLock<Vec<Pattern>> = OnceLock::new();
    TABLE.get_or_init(build_builtin)
}

fn build_builtin() -> Vec<Pattern> {
    use PatternKind::{DateOnly, DateTime, EpochMillis, EpochSeconds};
    let compact = format!("{Y}{MO}{D}{H}{MI}{S}");
    let b = Pattern::builtin;
    vec![
        b(
            "prefixed-compact",
            "Camera prefix, compact",
            format!("(?i-u:IMG|VID|PXL){compact}"),
            DateTime,
            "IMG20250105220012.jpg",
        ),
        b(
            "prefixed-underscore",
            "Camera prefix, underscore",
            format!("(?i-u:IMG|VID|PXL)[_-]{Y}{MO}{D}[_-]{H}{MI}{S}(?:[0-9]{{3}})?"),
            DateTime,
            "VID_20220130_220908.mp4",
        ),
        b(
            "compact-underscore",
            "Compact date and time",
            format!("{Y}{MO}{D}[_-]{H}{MI}{S}"),
            DateTime,
            "20250105_220723.jpg",
        ),
        b(
            "compact-14",
            "Bare 14 digits",
            compact.clone(),
            DateTime,
            "20250105220723.jpg",
        ),
        b(
            "dashed-dot",
            "Dashed date, dotted time",
            format!("{Y}[-_]{MO}[-_]{D}[_ ]{H}\\.{MI}\\.{S}"),
            DateTime,
            "2025-01-05_22.07.23.jpg",
        ),
        b(
            "screenshot-space",
            "Screenshot, spaced",
            format!("(?i-u:Screenshot) {Y}-{MO}-{D} {H}{MI}{S}"),
            DateTime,
            "Screenshot 2025-06-29 020900.png",
        ),
        b(
            "screenshot-dashed",
            "Screenshot, dashed",
            format!("(?i-u:Screenshot)[_ ]{Y}-{MO}-{D}-{H}-{MI}-{S}(?:-[0-9]{{3}})?"),
            DateTime,
            "Screenshot_2025-06-29-02-09-00-123_com.app.png",
        ),
        b(
            "screenshot-compact",
            "Screenshot, compact",
            format!("(?i-u:Screenshot)[_ ]{Y}{MO}{D}[-_]{H}{MI}{S}"),
            DateTime,
            "Screenshot_20250629-020900.png",
        ),
        b(
            "whatsapp-image",
            "WhatsApp image or video",
            format!("(?i-u:WhatsApp (?:Image|Video)) {Y}-{MO}-{D} at {H}\\.{MI}\\.{S}"),
            DateTime,
            "WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg",
        ),
        b(
            "retouch",
            "Retouch export",
            format!("(?i-u:retouch_){Y}{MO}{D}{H}{MI}{S}[0-9]{{2}}"),
            DateTime,
            "retouch_2025092312491695.jpg",
        ),
        b(
            "telegram",
            "Telegram",
            format!("(?i-u:photo|video)_{Y}-{MO}-{D}_{H}-{MI}-{S}"),
            DateTime,
            "photo_2025-01-05_22-07-23.jpg",
        ),
        b(
            "dji",
            "DJI",
            format!("(?i-u:DJI)_{compact}_[0-9]{{4}}(?:_[A-Za-z])?"),
            DateTime,
            "DJI_20250105220723_0001_D.JPG",
        ),
        b(
            "epoch-ms-prefixed",
            "Epoch milliseconds, known prefix",
            "(?i-u:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{13})".to_string(),
            EpochMillis,
            "mmexport1736114843000.jpg",
        ),
        b(
            "epoch-s-prefixed",
            "Epoch seconds, known prefix",
            "(?i-u:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{10})".to_string(),
            EpochSeconds,
            "Snapchat-1736114843.jpg",
        ),
        b(
            "epoch-ms-bare",
            "Epoch milliseconds, bare",
            "(?P<epoch>[0-9]{13})".to_string(),
            EpochMillis,
            "IMG_1736114843000_999.jpg",
        ),
        b(
            "whatsapp-classic",
            "WhatsApp classic, date only",
            format!("(?i-u:IMG|VID)-{Y}{MO}{D}-WA[0-9]{{4}}"),
            DateOnly,
            "IMG-20250105-WA0001.jpg",
        ),
        b(
            "whatsapp-image-date",
            "WhatsApp image, date only",
            format!("(?i-u:WhatsApp (?:Image|Video)) {Y}-{MO}-{D}"),
            DateOnly,
            "WhatsApp Image 2025-09-08.jpeg",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn there_are_17_built_in_patterns_with_distinct_ids_and_bodies() {
        let set = PatternSet::builtin();
        assert_eq!(set.len(), 17);
        let ids: HashSet<&str> = set.patterns().iter().map(|p| p.id.as_str()).collect();
        let bodies: HashSet<&str> = set.patterns().iter().map(|p| p.body.as_str()).collect();
        assert_eq!(ids.len(), 17, "ids are distinct");
        assert_eq!(bodies.len(), 17, "no two patterns have identical bodies");
    }

    #[test]
    fn built_in_order_matches_the_pack_table() {
        let set = PatternSet::builtin();
        let owned: Vec<&str> = set.patterns().iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            owned,
            [
                "prefixed-compact",
                "prefixed-underscore",
                "compact-underscore",
                "compact-14",
                "dashed-dot",
                "screenshot-space",
                "screenshot-dashed",
                "screenshot-compact",
                "whatsapp-image",
                "retouch",
                "telegram",
                "dji",
                "epoch-ms-prefixed",
                "epoch-s-prefixed",
                "epoch-ms-bare",
                "whatsapp-classic",
                "whatsapp-image-date",
            ]
        );
    }

    #[test]
    fn literal_words_use_ascii_only_case_folding() {
        for p in PatternSet::builtin().patterns() {
            assert!(!p.body.contains("(?i:"), "{} uses Unicode folding", p.id);
        }
    }

    #[test]
    fn only_ascii_digits_are_used() {
        for p in PatternSet::builtin().patterns() {
            assert!(!p.body.contains("\\d"), "{} uses \\d", p.id);
        }
    }

    #[test]
    fn date_only_patterns_are_the_last_two() {
        let set = PatternSet::builtin();
        let only: Vec<&str> = set
            .patterns()
            .iter()
            .filter(|p| p.kind == PatternKind::DateOnly)
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(only, ["whatsapp-classic", "whatsapp-image-date"]);
    }

    #[test]
    fn custom_pattern_needs_the_group_contract() {
        let ok = CustomPattern::new(
            "mine",
            "Mine",
            "SHOT-(?P<year>[0-9]{4})(?P<mon>[0-9]{2})(?P<day>[0-9]{2})",
        )
        .compile()
        .expect("date only compiles");
        assert_eq!(ok.kind, PatternKind::DateOnly);
        let full = CustomPattern::new(
            "mine2",
            "",
            "(?P<y>[0-9]{4})x(?P<M>[0-9]{2})x(?P<d>[0-9]{2})x(?P<h>[0-9]{2})x(?P<m>[0-9]{2})x(?P<s>[0-9]{2})",
        )
        .compile()
        .expect("aliases are mapped");
        assert_eq!(full.kind, PatternKind::DateTime);
        assert!(full.body.contains("(?P<year>") && full.body.contains("(?P<second>"));
        let epoch = CustomPattern::new("e", "", "t(?P<epoch>[0-9]{10})")
            .compile()
            .expect("epoch");
        assert_eq!(epoch.kind, PatternKind::EpochAuto);
    }

    #[test]
    fn custom_pattern_errors_are_reported() {
        let e = |id: &str, body: &str| CustomPattern::new(id, "", body).compile().expect_err("must fail");
        assert!(matches!(
            e("a", "(?P<year>[0-9]{4})"),
            Error::InvalidPattern { .. }
        ));
        assert!(matches!(e("b", "(unclosed"), Error::InvalidPattern { .. }));
        assert!(matches!(
            e(
                "c",
                "(?P<year>[0-9]{4})(?P<mon>[0-9]{2})(?P<day>[0-9]{2})(?P<hour>[0-9]{2})"
            ),
            Error::InvalidPattern { .. }
        ));
        assert!(matches!(
            e("d", "(?P<epoch>[0-9]{10})(?P<year>[0-9]{4})"),
            Error::InvalidPattern { .. }
        ));
        assert!(matches!(
            e("", "(?P<epoch>[0-9]{10})"),
            Error::InvalidPattern { .. }
        ));
    }

    #[test]
    fn custom_patterns_come_first_and_ids_must_be_unique() {
        let c = CustomPattern::new("mine", "Mine", "(?P<epoch>[0-9]{10})");
        let set = PatternSet::with_custom(std::slice::from_ref(&c)).expect("set");
        assert_eq!(set.len(), 18);
        assert_eq!(set.patterns()[0].id, "mine");
        assert!(!set.patterns()[0].builtin);
        let dup = CustomPattern::new("dji", "", "(?P<epoch>[0-9]{10})");
        assert!(PatternSet::with_custom(&[dup]).is_err());
        assert!(PatternSet::with_custom(&[c.clone(), c]).is_err());
    }
}
