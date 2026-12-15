//! Current metadata date reader (READ-1, SEL-5).
//!
//! Each file goes through the reader chain of its extension. A reader that cannot answer hands the
//! file to the next one; the files left at the end go to the ExifTool batch read, one `-j`
//! command per 200 files. A file that no reader can open has no date and an `error` text: the row
//! shows `unknown` and follows the rule for a missing date.
//!
//! | Extensions | Chain |
//! |---|---|
//! | jpg jpeg png tiff tif webp heic heif avif | `nom-exif`, then ExifTool |
//! | gif bmp avi mkv webm mpg mpeg aac | ExifTool (no native reader exists) |
//! | mp4 m4v mov 3gp | native QuickTime scanner, then `nom-exif`, then ExifTool |
//! | mp3 flac ogg wav | `lofty`, then ExifTool |
//! | m4a | `lofty`, then the native scanner, then ExifTool |

use crate::engine::{exiftool, qt};
use crate::error::{Error, Result};
use crate::job::{JobControl, Stage};
use crate::scan::ScannedFile;
use crate::time::{self, Wall, Zone};
use jiff::civil::Date;
use std::path::{Path, PathBuf};

/// Files per ExifTool batch command (READ-1: 200 files in 0.6 to 2 seconds).
pub const EXIFTOOL_BATCH: usize = 200;

/// Which reader produced a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadSource {
    NomExif,
    Lofty,
    NativeQuickTime,
    ExifTool,
}

impl ReadSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ReadSource::NomExif => "nom-exif",
            ReadSource::Lofty => "lofty",
            ReadSource::NativeQuickTime => "quicktime",
            ReadSource::ExifTool => "exiftool",
        }
    }
}

/// A metadata date as stored in the file, before any zone is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaValue {
    /// A whole-second instant, Unix seconds (QuickTime atoms, values with an explicit offset).
    Instant(i64),
    /// A wall clock; `offset_seconds` is known when the file also stores an offset.
    Wall { wall: Wall, offset_seconds: Option<i32> },
    /// A date with no time of day (audio tags).
    Day(Date),
    /// A year only (audio tags).
    Year(i16),
}

impl MetaValue {
    /// The instant of this value, reading a wall clock with no offset in `zone`. `None` for a day
    /// or a year, which hold no time of day.
    pub fn instant_in(&self, zone: &Zone) -> Result<Option<i64>> {
        match *self {
            MetaValue::Instant(t) => Ok(Some(t)),
            MetaValue::Wall {
                wall,
                offset_seconds: Some(o),
            } => time::instant_with_offset(wall, o).map(Some),
            MetaValue::Wall {
                wall,
                offset_seconds: None,
            } => zone.resolve_local(wall).map(|r| Some(r.unix)),
            MetaValue::Day(_) | MetaValue::Year(_) => Ok(None),
        }
    }

    /// The wall clock the value shows in `zone` (a wall with no offset is shown as stored).
    pub fn wall_in(&self, zone: &Zone) -> Result<Option<Wall>> {
        match *self {
            MetaValue::Wall {
                wall,
                offset_seconds: None,
            } => Ok(Some(wall)),
            _ => Ok(self
                .instant_in(zone)?
                .map(|t| zone.local(t))
                .transpose()?
                .map(|l| l.wall)),
        }
    }

    /// The calendar year of the value as stored (instants are read in UTC).
    pub fn stored_year(&self) -> i32 {
        match *self {
            MetaValue::Instant(t) => time::utc_wall(t).map_or(0, |w| i32::from(w.year())),
            MetaValue::Wall { wall, .. } => i32::from(wall.year()),
            MetaValue::Day(d) => i32::from(d.year()),
            MetaValue::Year(y) => i32::from(y),
        }
    }
}

/// One metadata date with its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaDate {
    pub value: MetaValue,
    /// The text or number as the reader gave it.
    pub raw: String,
    /// The field it came from, for example `DateTimeOriginal` or `mvhd`.
    pub field: String,
    pub source: ReadSource,
}

/// What reading one file gave.
#[derive(Debug, Clone, Default)]
pub struct ReadOutcome {
    /// The current metadata date; `None` when the file holds none or cannot be read.
    pub date: Option<MetaDate>,
    /// Why the file could not be read at all (then the date is `unknown`, SEL-5).
    pub error: Option<String>,
    /// The readers that were tried, in order.
    pub attempts: Vec<ReadSource>,
}

impl ReadOutcome {
    /// True when no reader could open the file.
    pub fn is_unknown(&self) -> bool {
        self.date.is_none() && self.error.is_some()
    }
}

// ---------------------------------------------------------------------------------------------
// Text dates

/// A date text split into numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TextDate {
    year: i32,
    mon: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    /// How many parts after the year were present: 0 year, 1 month, 2 day, 3 hour, 4 minute, 5 second.
    parts: usize,
    offset: Option<i32>,
    zulu: bool,
}

fn two(b: &[u8], at: usize) -> Option<u32> {
    let (a, c) = (*b.get(at)?, *b.get(at + 1)?);
    (a.is_ascii_digit() && c.is_ascii_digit()).then(|| u32::from(a - b'0') * 10 + u32::from(c - b'0'))
}

/// Parses `yyyy`, `yyyy-MM`, `yyyy-MM-dd` and `yyyy-MM-dd[T ]HH[:mm[:ss]]` with `-`, `:` or `/`
/// as date separators, an optional fraction, and an optional `Z` or `+HH[:MM]` offset.
fn parse_text(text: &str) -> Option<TextDate> {
    let b = text.trim().as_bytes();
    if b.len() < 4 || !b[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year = i32::try_from(two(b, 0)? * 100 + two(b, 2)?).ok()?;
    let mut v = [1u32, 1, 0, 0, 0];
    let mut parts = 0;
    let mut pos = 4;
    for (i, slot) in v.iter_mut().enumerate() {
        let Some(&sep) = b.get(pos) else { break };
        let ok = match i {
            0 | 1 => matches!(sep, b'-' | b':' | b'/'),
            2 => matches!(sep, b'T' | b' ' | b't'),
            _ => sep == b':',
        };
        let Some(n) = two(b, pos + 1).filter(|_| ok) else {
            break;
        };
        *slot = n;
        parts = i + 1;
        pos += 3;
    }
    // Fraction.
    if b.get(pos) == Some(&b'.') && parts >= 5 {
        pos += 1;
        while b.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1;
        }
    }
    let mut offset = None;
    let mut zulu = false;
    if parts >= 3 {
        while b.get(pos) == Some(&b' ') {
            pos += 1;
        }
        match b.get(pos) {
            Some(b'Z' | b'z') => {
                zulu = true;
                offset = Some(0);
            }
            Some(&s @ (b'+' | b'-')) => {
                let h = two(b, pos + 1)?;
                let rest = &b[pos + 3..];
                let m = if rest.first() == Some(&b':') {
                    two(rest, 1)
                } else {
                    two(rest, 0)
                }
                .unwrap_or(0);
                let secs = i32::try_from(h * 3600 + m * 60).ok()?;
                offset = Some(if s == b'-' { -secs } else { secs });
            }
            _ => {}
        }
    }
    Some(TextDate {
        year,
        mon: v[0],
        day: v[1],
        hour: v[2],
        minute: v[3],
        second: v[4],
        parts,
        offset,
        zulu,
    })
}

/// Turns a date text into a stored value; a zero or invalid date is `None`.
fn value_from_text(text: &str, extra_offset: Option<i32>) -> Option<MetaValue> {
    let t = parse_text(text)?;
    if t.year == 0 {
        return None;
    }
    match t.parts {
        0 | 1 => i16::try_from(t.year).ok().map(MetaValue::Year),
        2 => {
            let date = Date::new(
                i16::try_from(t.year).ok()?,
                i8::try_from(t.mon).ok()?,
                i8::try_from(t.day).ok()?,
            )
            .ok()?;
            Some(MetaValue::Day(date))
        }
        _ => {
            let wall = time::wall(t.year, t.mon, t.day, t.hour, t.minute, t.second)?;
            let offset = t.offset.or(extra_offset);
            match (t.zulu || t.offset.is_some(), offset) {
                (true, Some(o)) => time::instant_with_offset(wall, o).ok().map(MetaValue::Instant),
                (_, o) => Some(MetaValue::Wall {
                    wall,
                    offset_seconds: o,
                }),
            }
        }
    }
}

fn meta(value: MetaValue, raw: impl Into<String>, field: &str, source: ReadSource) -> MetaDate {
    MetaDate {
        value,
        raw: raw.into(),
        field: field.to_string(),
        source,
    }
}

// ---------------------------------------------------------------------------------------------
// Native readers

/// The result of one reader for one file.
pub enum Attempt {
    /// The reader opened the file; the date may be absent.
    Read(Option<MetaDate>),
    /// The reader cannot answer; the next one in the chain should be tried.
    Failed(String),
}

fn read_nom_exif_image(path: &Path) -> Attempt {
    use nom_exif::{ExifTag, MediaParser, MediaSource};
    let run = || -> std::result::Result<Option<MetaDate>, String> {
        let ms = MediaSource::open(path).map_err(|e| e.to_string())?;
        let mut parser = MediaParser::new();
        let iter = parser.parse_exif(ms).map_err(|e| e.to_string())?;
        let exif: nom_exif::Exif = iter.into();
        for (name, tag) in [
            ("DateTimeOriginal", ExifTag::DateTimeOriginal),
            ("CreateDate", ExifTag::CreateDate),
        ] {
            let Some(v) = exif.get(tag) else { continue };
            let text = match v.as_datetime() {
                Some(nom_exif::ExifDateTime::Aware(a)) => a.to_string(),
                Some(nom_exif::ExifDateTime::Naive(n)) => n.to_string(),
                None => v.to_string(),
            };
            if let Some(value) = value_from_text(&text, None) {
                return Ok(Some(meta(value, text, name, ReadSource::NomExif)));
            }
        }
        Ok(None)
    };
    match run() {
        Ok(d) => Attempt::Read(d),
        Err(e) => Attempt::Failed(e),
    }
}

fn read_nom_exif_track(path: &Path) -> Attempt {
    use nom_exif::{MediaParser, MediaSource, TrackInfoTag};
    let run = || -> std::result::Result<Option<MetaDate>, String> {
        let ms = MediaSource::open(path).map_err(|e| e.to_string())?;
        let mut parser = MediaParser::new();
        let info = parser.parse_track(ms).map_err(|e| e.to_string())?;
        let Some(v) = info.get(TrackInfoTag::CreateDate) else {
            return Ok(None);
        };
        let text = match v.as_datetime() {
            Some(nom_exif::ExifDateTime::Aware(a)) => a.to_string(),
            Some(nom_exif::ExifDateTime::Naive(n)) => n.to_string(),
            None => v.to_string(),
        };
        Ok(value_from_text(&text, None).map(|val| meta(val, text, "CreateDate", ReadSource::NomExif)))
    };
    match run() {
        Ok(d) => Attempt::Read(d),
        Err(e) => Attempt::Failed(e),
    }
}

fn read_native_quicktime(path: &Path) -> Attempt {
    match qt::scan(path) {
        Ok(scan) => Attempt::Read(scan.movie_header().map(|f| {
            meta(
                MetaValue::Instant(qt::to_unix(f.creation)),
                f.creation.to_string(),
                "mvhd",
                ReadSource::NativeQuickTime,
            )
        })),
        Err(e) => Attempt::Failed(e.to_string()),
    }
}

fn read_lofty(path: &Path) -> Attempt {
    use lofty::prelude::*;
    let file = match lofty::read_from_path(path) {
        Ok(f) => f,
        Err(e) => return Attempt::Failed(e.to_string()),
    };
    for tag in file.tags() {
        for (key, name) in [(ItemKey::RecordingDate, "RecordingDate"), (ItemKey::Year, "Year")] {
            let Some(text) = tag.get_string(key) else { continue };
            if let Some(value) = value_from_text(text, None) {
                return Attempt::Read(Some(meta(value, text, name, ReadSource::Lofty)));
            }
        }
    }
    Attempt::Read(None)
}

/// The reader chains of the module documentation, as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    ExifImage,
    ExifToolOnly,
    QuickTime,
    Audio,
    M4a,
}

fn route_of(ext: &str) -> Route {
    match ext {
        "jpg" | "jpeg" | "png" | "tiff" | "tif" | "webp" | "heic" | "heif" | "avif" => Route::ExifImage,
        "mp4" | "m4v" | "mov" | "3gp" => Route::QuickTime,
        "mp3" | "flac" | "ogg" | "wav" => Route::Audio,
        "m4a" => Route::M4a,
        _ => Route::ExifToolOnly,
    }
}

/// Runs the native part of the chain of one file. Returns the finished outcome, or `None` when the
/// file must go to the ExifTool batch (the attempts so far are kept in `attempts`).
fn read_native(path: &Path, ext: &str, attempts: &mut Vec<ReadSource>) -> Option<ReadOutcome> {
    let run = |src: ReadSource,
               attempt: Attempt,
               attempts: &mut Vec<ReadSource>|
     -> Option<Option<MetaDate>> {
        attempts.push(src);
        match attempt {
            Attempt::Read(d) => Some(d),
            Attempt::Failed(e) => {
                tracing::debug!(target: "retime::read", path = %path.display(), reader = src.as_str(), error = %e, "reader failed");
                None
            }
        }
    };
    let done = |d: Option<MetaDate>, attempts: &Vec<ReadSource>| {
        Some(ReadOutcome {
            date: d,
            error: None,
            attempts: attempts.clone(),
        })
    };
    match route_of(ext) {
        Route::ExifToolOnly => None,
        Route::ExifImage => {
            let a = read_nom_exif_image(path);
            run(ReadSource::NomExif, a, attempts).and_then(|d| done(d, attempts))
        }
        Route::QuickTime => {
            let a = read_native_quicktime(path);
            if let Some(d) = run(ReadSource::NativeQuickTime, a, attempts) {
                return done(d, attempts);
            }
            let a = read_nom_exif_track(path);
            run(ReadSource::NomExif, a, attempts).and_then(|d| done(d, attempts))
        }
        Route::Audio => {
            let a = read_lofty(path);
            run(ReadSource::Lofty, a, attempts).and_then(|d| done(d, attempts))
        }
        Route::M4a => {
            let a = read_lofty(path);
            if let Some(d) = run(ReadSource::Lofty, a, attempts) {
                if d.is_some() {
                    return done(d, attempts);
                }
            }
            let a = read_native_quicktime(path);
            run(ReadSource::NativeQuickTime, a, attempts).and_then(|d| done(d, attempts))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// ExifTool batch

fn group_rank(group: &str) -> u8 {
    match group {
        "ExifIFD" | "IFD0" | "Exif" | "IFD1" => 0,
        "Composite" => 5,
        g if g.starts_with("XMP") => 2,
        "QuickTime" => 3,
        _ => 1,
    }
}

fn is_exif_group(group: &str) -> bool {
    matches!(group, "ExifIFD" | "IFD0" | "Exif" | "IFD1")
}

/// Picks the metadata date from one ExifTool `-j -G1` object.
fn date_from_exiftool(obj: &serde_json::Map<String, serde_json::Value>) -> Option<MetaDate> {
    let get = |name: &str| -> Option<(&str, String)> {
        let mut best: Option<(u8, &str, String)> = None;
        for (k, v) in obj {
            let (group, tag) = k.split_once(':').unwrap_or(("", k.as_str()));
            if tag != name {
                continue;
            }
            let Some(s) = v.as_str() else { continue };
            let rank = group_rank(group);
            if best.as_ref().is_none_or(|b| rank < b.0) {
                best = Some((rank, group, s.to_string()));
            }
        }
        best.map(|(_, g, s)| (g, s))
    };
    let offset_of = || -> Option<i32> {
        ["OffsetTimeOriginal", "OffsetTime"].iter().find_map(|n| {
            let (_, s) = get(n)?;
            parse_text(&format!("2000-01-01T00:00:00{}", s.trim()))?.offset
        })
    };
    for name in ["DateTimeOriginal", "CreateDate"] {
        let Some((group, text)) = get(name) else { continue };
        if text.starts_with("0000") {
            // ExifTool prints a zero QuickTime date this way; it is the 1904 zero stamp.
            if group == "QuickTime" || group.starts_with("Track") {
                return Some(meta(
                    MetaValue::Instant(-qt::QT_EPOCH_DELTA),
                    text,
                    name,
                    ReadSource::ExifTool,
                ));
            }
            continue;
        }
        let extra = if is_exif_group(group) { offset_of() } else { None };
        if let Some(value) = value_from_text(&text, extra) {
            return Some(meta(value, text, name, ReadSource::ExifTool));
        }
    }
    None
}

fn normalize_path(p: &str) -> String {
    p.trim_start_matches("\\\\?\\").replace('/', "\\").to_lowercase()
}

/// Reads the dates of many files with one ExifTool session. Returns one outcome per path.
pub fn read_with_exiftool(session: &mut exiftool::Session, paths: &[PathBuf]) -> Vec<ReadOutcome> {
    let mut outcomes: Vec<ReadOutcome> = paths.iter().map(|_| ReadOutcome::default()).collect();
    for chunk_start in (0..paths.len()).step_by(EXIFTOOL_BATCH) {
        let end = (chunk_start + EXIFTOOL_BATCH).min(paths.len());
        let mut args: Vec<String> = [
            "-j",
            "-G1",
            "-m",
            "-DateTimeOriginal",
            "-CreateDate",
            "-OffsetTimeOriginal",
            "-OffsetTime",
            "-Error",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        args.extend(
            paths[chunk_start..end]
                .iter()
                .map(|p| p.to_string_lossy().into_owned()),
        );
        let answer = match session.exec(&args) {
            Ok(a) => a,
            Err(e) => {
                for o in &mut outcomes[chunk_start..end] {
                    o.attempts.push(ReadSource::ExifTool);
                    o.error = Some(e.to_string());
                }
                continue;
            }
        };
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&answer.stdout).unwrap_or_default();
        let mut by_path = std::collections::HashMap::new();
        for obj in parsed.iter().filter_map(|v| v.as_object()) {
            if let Some(src) = obj.get("SourceFile").and_then(|s| s.as_str()) {
                by_path.insert(normalize_path(src), obj);
            }
        }
        for (i, path) in paths[chunk_start..end].iter().enumerate() {
            let o = &mut outcomes[chunk_start + i];
            o.attempts.push(ReadSource::ExifTool);
            match by_path.get(&normalize_path(&path.to_string_lossy())) {
                Some(obj) => {
                    if let Some(e) = obj.get("ExifTool:Error").and_then(|e| e.as_str()) {
                        o.error = Some(e.to_string());
                    } else {
                        o.date = date_from_exiftool(obj);
                    }
                }
                None => {
                    let detail = answer
                        .stderr
                        .lines()
                        .find(|l| l.contains("Error"))
                        .unwrap_or("no answer");
                    o.error = Some(format!("ExifTool returned no data: {detail}"));
                }
            }
        }
    }
    outcomes
}

// ---------------------------------------------------------------------------------------------
// Public entry points

/// Reads the current metadata date of every file. `exiftool` is the path of the bundled
/// `exiftool.exe`; without it, files that need the fallback are reported as unreadable.
/// Returns `Err(Cancelled)` when the control is cancelled.
pub fn read_all(
    files: &[ScannedFile],
    exiftool: Option<&Path>,
    ctl: &JobControl,
) -> Result<Vec<ReadOutcome>> {
    let mut outcomes: Vec<Option<ReadOutcome>> = vec![None; files.len()];
    let mut attempts_by_file: Vec<Vec<ReadSource>> = vec![Vec::new(); files.len()];
    let mut pending: Vec<usize> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if ctl.is_cancelled() {
            return Err(Error::Cancelled);
        }
        match read_native(&f.path, &f.ext, &mut attempts_by_file[i]) {
            Some(o) => outcomes[i] = Some(o),
            None => pending.push(i),
        }
        if i % 64 == 0 {
            ctl.report(Stage::Read, i, files.len(), Some(&f.name));
        }
    }
    if !pending.is_empty() {
        let paths: Vec<PathBuf> = pending.iter().map(|&i| files[i].path.clone()).collect();
        let fallback = match exiftool {
            Some(exe) => exiftool::Session::start(exe).map(|mut s| {
                let r = read_with_exiftool(&mut s, &paths);
                // The session ends with the batch; a failed close only means it already stopped.
                let _ = s.close();
                r
            }),
            None => Err(Error::ExifToolMissing {
                looked: "no ExifTool path given".to_string(),
            }),
        };
        for (n, &i) in pending.iter().enumerate() {
            let mut o = match &fallback {
                Ok(list) => list.get(n).cloned().unwrap_or_default(),
                Err(e) => ReadOutcome {
                    date: None,
                    error: Some(e.to_string()),
                    attempts: vec![ReadSource::ExifTool],
                },
            };
            let mut attempts = std::mem::take(&mut attempts_by_file[i]);
            attempts.extend(o.attempts);
            o.attempts = attempts;
            outcomes[i] = Some(o);
        }
    }
    ctl.report(Stage::Read, files.len(), files.len(), None);
    Ok(outcomes.into_iter().map(Option::unwrap_or_default).collect())
}

/// Reads one file through the native part of its chain only (no ExifTool). `None` means the
/// chain hands the file to ExifTool.
pub fn read_native_only(path: &Path, ext: &str) -> Option<ReadOutcome> {
    let mut attempts = Vec::new();
    read_native(path, ext, &mut attempts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_dates_parse_in_every_layout_the_readers_give() {
        let v = |s: &str| value_from_text(s, None);
        let w = |y, mo, d, h, mi, s| time::wall(y, mo, d, h, mi, s).expect("wall");
        assert_eq!(
            v("2020:02:03 04:05:06"),
            Some(MetaValue::Wall {
                wall: w(2020, 2, 3, 4, 5, 6),
                offset_seconds: None
            })
        );
        assert_eq!(
            v("2020-02-03T04:05:06"),
            Some(MetaValue::Wall {
                wall: w(2020, 2, 3, 4, 5, 6),
                offset_seconds: None
            })
        );
        assert_eq!(
            v("2020-02-03 04:05:06.789"),
            Some(MetaValue::Wall {
                wall: w(2020, 2, 3, 4, 5, 6),
                offset_seconds: None
            })
        );
        assert_eq!(
            v("2020-02-03 04:05:06 +07:00"),
            Some(MetaValue::Instant(1_580_677_506))
        );
        assert_eq!(v("2020:02:03 04:05:06Z"), Some(MetaValue::Instant(1_580_702_706)));
        assert_eq!(
            v("2020-02-03T04:05:06+0700"),
            Some(MetaValue::Instant(1_580_677_506))
        );
        assert_eq!(
            v("2020-02-03"),
            Some(MetaValue::Day(Date::new(2020, 2, 3).expect("date")))
        );
        assert_eq!(v("2020"), Some(MetaValue::Year(2020)));
        assert_eq!(v("2020-02"), Some(MetaValue::Year(2020)));
        assert_eq!(
            v("2020-02-03T04:05"),
            Some(MetaValue::Wall {
                wall: w(2020, 2, 3, 4, 5, 0),
                offset_seconds: None
            })
        );
        assert_eq!(v("0000:00:00 00:00:00"), None);
        assert_eq!(v("2020-13-03 04:05:06"), None);
        assert_eq!(v("not a date"), None);
        assert_eq!(v(""), None);
    }

    #[test]
    fn an_extra_offset_applies_to_a_bare_wall_time() {
        let v = value_from_text("2020:02:03 04:05:06", Some(7 * 3600));
        assert_eq!(
            v,
            Some(MetaValue::Wall {
                wall: time::wall(2020, 2, 3, 4, 5, 6).expect("wall"),
                offset_seconds: Some(7 * 3600)
            })
        );
    }

    #[test]
    fn routes_follow_the_chain_table() {
        for e in [
            "jpg", "jpeg", "png", "tiff", "tif", "webp", "heic", "heif", "avif",
        ] {
            assert_eq!(route_of(e), Route::ExifImage, "{e}");
        }
        for e in ["gif", "bmp", "avi", "mkv", "webm", "mpg", "mpeg", "aac"] {
            assert_eq!(route_of(e), Route::ExifToolOnly, "{e}");
        }
        for e in ["mp4", "m4v", "mov", "3gp"] {
            assert_eq!(route_of(e), Route::QuickTime, "{e}");
        }
        for e in ["mp3", "flac", "ogg", "wav"] {
            assert_eq!(route_of(e), Route::Audio, "{e}");
        }
        assert_eq!(route_of("m4a"), Route::M4a);
    }
}
