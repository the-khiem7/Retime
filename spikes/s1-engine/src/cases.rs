//! Measurement matrix: every (format, engine, variant) row.

use crate::etx::{self, Et};
use crate::fixtures;
use crate::payload::payload;
use crate::qt;
use crate::readers::{self, Map};
use crate::util::*;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Serialize, Default, Clone)]
pub struct Row {
    pub group: String,
    pub format: String,
    pub engine: String,
    pub variant: String,
    pub write_ok: bool,
    pub verified: bool,
    pub verify_detail: String,
    pub failure: String,
    pub size_before: u64,
    pub size_after: u64,
    pub size_delta: i64,
    pub payload_same: Option<bool>,
    pub decoder_errors: String,
    pub changed_bytes: Option<usize>,
    pub nom_exif: String,
    pub nom_ok: Option<bool>,
    pub exiftool: String,
    pub lofty: String,
    pub ms_1: f64,
    pub ms_200_total: Option<f64>,
    pub ms_per_file_200: Option<f64>,
}

const T_LOCAL: &str = "2025:01:05 22:07:23";
const T_OFF: &str = "+07:00";

pub struct Ctx {
    pub et: Et,
    pub exe: PathBuf,
    pub work: PathBuf,
    pub rows: Vec<Row>,
}

impl Ctx {
    pub fn new() -> Result<Ctx> {
        let exe = exiftool_exe().canonicalize()?;
        etx::must_ver(&exe)?;
        let work = std::env::temp_dir().join("retime-s1-work");
        if work.exists() {
            std::fs::remove_dir_all(&work)?;
        }
        std::fs::create_dir_all(&work)?;
        let mut et = Et::start(&exe)?;
        et.exec(&["-ver".into()])?; // warm-up so the first timed command does not pay process start
        Ok(Ctx { et, exe, work, rows: vec![] })
    }

    fn copy_to(&self, fixture: &str, dir: &str, name: &str) -> Result<PathBuf> {
        let d = self.work.join(dir);
        std::fs::create_dir_all(&d)?;
        let p = d.join(name);
        std::fs::copy(fixtures::dir().join(fixture), &p)?;
        std::fs::File::open(&p)?.sync_all().ok();
        Ok(p)
    }

    fn et_write(&mut self, path: &Path, opts: &[&str], tags: &[String]) -> Result<(bool, String)> {
        let mut a: Vec<String> = vec!["-charset".into(), "filename=utf8".into(), "-m".into(), "-overwrite_original".into()];
        a.extend(opts.iter().map(|s| s.to_string()));
        a.extend(tags.iter().cloned());
        a.push(path.to_string_lossy().into_owned());
        let r = self.et.exec(&a)?;
        let updated = r.stdout.contains("1 image files updated");
        let mut msg = format!("{} {}", r.stdout.trim(), r.stderr.trim()).trim().replace('\n', " | ");
        if updated && r.stderr.trim().is_empty() {
            msg.clear();
        }
        Ok((updated && !r.stderr.contains("Error"), msg))
    }
}

fn ext_of(name: &str) -> String {
    name.rsplit('.').next().unwrap_or("").to_lowercase()
}

pub fn exif_tags() -> Vec<String> {
    vec![
        format!("-EXIF:DateTimeOriginal={T_LOCAL}"),
        format!("-EXIF:CreateDate={T_LOCAL}"),
        format!("-EXIF:ModifyDate={T_LOCAL}"),
        format!("-EXIF:OffsetTime={T_OFF}"),
        format!("-EXIF:OffsetTimeOriginal={T_OFF}"),
        format!("-EXIF:OffsetTimeDigitized={T_OFF}"),
    ]
}

pub fn xmp_tags() -> Vec<String> {
    let v = format!("{T_LOCAL}{T_OFF}");
    vec![
        format!("-XMP-xmp:CreateDate={v}"),
        format!("-XMP-xmp:ModifyDate={v}"),
        format!("-XMP-exif:DateTimeOriginal={v}"),
        format!("-XMP-photoshop:DateCreated={v}"),
    ]
}

pub fn qt_tags(value: &str) -> Vec<String> {
    ["QuickTime:CreateDate", "QuickTime:ModifyDate", "QuickTime:TrackCreateDate", "QuickTime:TrackModifyDate", "QuickTime:MediaCreateDate", "QuickTime:MediaModifyDate"]
        .iter()
        .map(|t| format!("-{t}={value}"))
        .collect()
}

// ---------- verification ----------

fn vals<'a>(m: &'a Map, tag: &str) -> Vec<(&'a String, &'a String)> {
    m.iter().filter(|(k, _)| k.rsplit(':').next().map(|n| n.eq_ignore_ascii_case(tag)).unwrap_or(false)).collect()
}

fn et_exif_check(m: &Map) -> (bool, String) {
    let mut missing = vec![];
    for t in ["DateTimeOriginal", "CreateDate", "ModifyDate"] {
        let ok = vals(m, t).iter().any(|(k, v)| !k.starts_with("XMP") && v.as_str() == T_LOCAL);
        if !ok {
            missing.push(t);
        }
    }
    for t in ["OffsetTime", "OffsetTimeOriginal", "OffsetTimeDigitized"] {
        let ok = vals(m, t).iter().any(|(k, v)| !k.starts_with("XMP") && v.as_str() == T_OFF);
        if !ok {
            missing.push(t);
        }
    }
    (missing.is_empty(), if missing.is_empty() { "6/6 EXIF tags".into() } else { format!("missing/wrong: {}", missing.join(",")) })
}

fn et_xmp_check(m: &Map, need: usize) -> (bool, String) {
    let n = m.iter().filter(|(k, v)| k.starts_with("XMP") && v.starts_with(T_LOCAL)).count();
    (n >= need, format!("{n} XMP date tags"))
}

fn nom_exif_check(m: &Map) -> Option<bool> {
    let v = m.get("DateTimeOriginal")?;
    let (naive, off) = parse_ts(v)?;
    Some(naive == target_naive() && off.map(|o| o == TARGET_OFFSET_MIN).unwrap_or(true))
}

fn nom_track_check(m: &Map) -> Option<bool> {
    let v = m.get("CreateDate")?;
    let (naive, off) = parse_ts(v)?;
    Some(naive - off.unwrap_or(0) * 60 == target_utc())
}

fn fmt_map(m: &Map) -> String {
    m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

fn qt_raw_check(p: &Path) -> (bool, String) {
    match qt::scan(p) {
        Ok(s) => {
            let want = (target_utc() + QT_EPOCH_DELTA) as u64;
            let good = s.fields.iter().filter(|f| f.creation == want && f.modification == want).count();
            (good == s.fields.len() && good > 0, format!("{good}/{} atoms (mvhd/tkhd/mdhd)", s.fields.len()))
        }
        Err(e) => (false, format!("scan: {e}")),
    }
}

pub fn qt_raw_values(p: &Path) -> String {
    match qt::scan(p) {
        Ok(s) => s.fields.iter().map(|f| format!("{}:{}/{}", f.kind, fmt_exif(f.creation as i64 - QT_EPOCH_DELTA), fmt_exif(f.modification as i64 - QT_EPOCH_DELTA))).collect::<Vec<_>>().join(" "),
        Err(e) => format!("scan error {e}"),
    }
}

// ---------- generic measurement ----------

#[derive(Clone, Copy, PartialEq)]
pub enum Check {
    Exif,
    Xmp,
    Qt,
    Audio,
}

pub struct Spec<'a> {
    pub group: &'a str,
    pub fixture: &'a str,
    pub engine: &'a str,
    pub variant: &'a str,
    pub check: Check,
    pub time200: bool,
}

impl Ctx {
    /// Runs `write` on a fresh copy, reads back with every reader, then times 5 single files and (optionally) 200 files.
    pub fn measure<F>(&mut self, s: &Spec, mut write: F) -> Result<Row>
    where
        F: FnMut(&mut Ctx, &Path) -> Result<(bool, String)>,
    {
        let ext = ext_of(s.fixture);
        let tag = format!("{}-{}-{}", s.group, s.engine, s.variant).replace([' ', '/', '+', ':'], "_");
        let src = fixtures::dir().join(s.fixture);
        let before = payload(&src, &ext);
        let p = self.copy_to(s.fixture, &format!("{tag}/one"), s.fixture)?;
        let size_before = std::fs::metadata(&p)?.len();
        let (ok, msg) = write(self, &p).unwrap_or_else(|e| (false, e.to_string()));
        let size_after = std::fs::metadata(&p)?.len();
        let after = payload(&p, &ext);
        let nom = readers::nomexif(&p);
        let (et_map, et_err) = readers::exiftool_dates(&mut self.et, &p)?;
        let lofty = readers::lofty_dates(&p).map(|v| v.iter().map(|(t, d)| format!("{t}={d}")).collect::<Vec<_>>().join("; ")).unwrap_or_else(|e| format!("err: {e}"));
        let changed = diff_bytes(&src, &p)?;
        let (verified, detail, nom_ok) = match s.check {
            Check::Exif => {
                let (v, d) = et_exif_check(&et_map);
                (v, d, nom.as_ref().ok().and_then(nom_exif_check))
            }
            Check::Xmp => {
                let (v, d) = et_xmp_check(&et_map, 2);
                (v, d, None)
            }
            Check::Qt => {
                let (v, d) = qt_raw_check(&p);
                let n = nom.as_ref().ok().and_then(nom_track_check);
                (v, d, n)
            }
            Check::Audio => {
                let lf = lofty_dates(&p);
                let et_has = et_map.values().any(|v| v.contains("2025"));
                (lf.contains("2025-01-05") && et_has, format!("lofty:{}; exiftool sees 2025: {et_has}", lf), None)
            }
        };
        let mut failure = String::new();
        if !ok || !msg.is_empty() {
            failure = msg.clone();
        }
        if !et_err.is_empty() {
            failure = format!("{failure} [exiftool read: {}]", et_err.replace('\n', " | "));
        }
        let mut row = Row {
            group: s.group.into(),
            format: s.fixture.into(),
            engine: s.engine.into(),
            variant: s.variant.into(),
            write_ok: ok,
            verified: ok && verified,
            verify_detail: detail,
            failure: failure.trim().to_string(),
            size_before,
            size_after,
            size_delta: size_after as i64 - size_before as i64,
            payload_same: Some(before.hash == after.hash && before.hash != "n/a"),
            decoder_errors: after.decoder_errors,
            changed_bytes: changed,
            nom_exif: match &nom {
                Ok(m) => fmt_map(m),
                Err(e) => format!("err: {e}"),
            },
            nom_ok,
            exiftool: fmt_map(&et_map),
            lofty,
            ..Default::default()
        };
        // timing: 5 single files
        let mut t1 = vec![];
        for i in 0..5 {
            let q = self.copy_to(s.fixture, &format!("{tag}/rep"), &format!("r{i}.{ext}"))?;
            let t = Instant::now();
            let _ = write(self, &q);
            t1.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        row.ms_1 = median(&mut t1);
        if s.time200 {
            let mut totals = vec![];
            for round in 0..3 {
                let mut files = vec![];
                for i in 0..200 {
                    files.push(self.copy_to(s.fixture, &format!("{tag}/many{round}"), &format!("f{i:03}.{ext}"))?);
                }
                let t = Instant::now();
                for f in &files {
                    let _ = write(self, f);
                }
                totals.push(t.elapsed().as_secs_f64() * 1000.0);
                let _ = std::fs::remove_dir_all(self.work.join(&tag).join(format!("many{round}")));
            }
            let tot = median(&mut totals);
            row.ms_200_total = Some(tot);
            row.ms_per_file_200 = Some(tot / 200.0);
        }
        Ok(row)
    }
}

fn lofty_dates(p: &Path) -> String {
    readers::lofty_dates(p).map(|v| v.iter().map(|(_, d)| d.clone()).find(|d| !d.is_empty()).unwrap_or_default()).unwrap_or_default()
}

// ---------- the matrix ----------

pub fn run_all(c: &mut Ctx) -> Result<()> {
    exiftool_images(c)?;
    little_exif_images(c)?;
    exiftool_quicktime(c)?;
    native_quicktime(c)?;
    lofty_audio(c)?;
    exiftool_other(c)?;
    Ok(())
}

fn push(c: &mut Ctx, r: Row) {
    println!(
        "{:<8} {:<20} {:<12} {:<22} ok={} verified={} payload_same={:?} size_delta={:+} ms1={:.1} ms200={:?} {}",
        r.group,
        r.format,
        r.engine,
        r.variant,
        r.write_ok,
        r.verified,
        r.payload_same,
        r.size_delta,
        r.ms_1,
        r.ms_per_file_200.map(|v| format!("{v:.1}/file")),
        r.failure.chars().take(140).collect::<String>()
    );
    c.rows.push(r);
}

const IMAGES: &[&str] = &["image.jpg", "image.png", "image.tiff", "image.webp", "lossy.webp", "image.heic", "image.heif", "image.avif", "image.gif", "image.bmp"];

fn exiftool_images(c: &mut Ctx) -> Result<()> {
    for f in IMAGES {
        let gif = f.ends_with(".gif");
        let (tags, check) = if gif { (xmp_tags(), Check::Xmp) } else { (exif_tags(), Check::Exif) };
        let spec = Spec { group: "image", fixture: f, engine: "exiftool", variant: if gif { "xmp" } else { "exif" }, check, time200: true };
        let r = c.measure(&spec, |c, p| c.et_write(p, &[], &tags))?;
        push(c, r);
    }
    Ok(())
}

fn little_exif_images(c: &mut Ctx) -> Result<()> {
    use little_exif::exif_tag::ExifTag;
    use little_exif::metadata::Metadata;
    for f in IMAGES {
        let spec = Spec { group: "image", fixture: f, engine: "little_exif", variant: "exif", check: Check::Exif, time200: true };
        let r = c.measure(&spec, |_, p| {
            let res = std::panic::catch_unwind(|| -> Result<()> {
                let mut m = Metadata::new_from_path(p).unwrap_or_else(|_| Metadata::new());
                m.set_tag(ExifTag::DateTimeOriginal(T_LOCAL.to_string()));
                m.set_tag(ExifTag::CreateDate(T_LOCAL.to_string()));
                m.set_tag(ExifTag::ModifyDate(T_LOCAL.to_string()));
                m.set_tag(ExifTag::OffsetTime(T_OFF.to_string()));
                m.set_tag(ExifTag::OffsetTimeOriginal(T_OFF.to_string()));
                m.set_tag(ExifTag::OffsetTimeDigitized(T_OFF.to_string()));
                m.write_to_file(p)?;
                Ok(())
            });
            match res {
                Ok(Ok(())) => Ok((true, String::new())),
                Ok(Err(e)) => Ok((false, e.to_string())),
                Err(_) => Ok((false, "panic inside little_exif".into())),
            }
        })?;
        push(c, r);
    }
    Ok(())
}

const QT_FILES: &[&str] = &["clip.mp4", "clip-faststart.mp4", "clip.mov", "clip.m4v", "clip.3gp", "tone.m4a", "v1.mp4"];

fn exiftool_quicktime(c: &mut Ctx) -> Result<()> {
    let utc_str = fmt_exif(target_utc());
    for f in QT_FILES {
        // A: value is the UTC wall clock, no QuickTimeUTC
        let tags = qt_tags(&utc_str);
        let spec = Spec { group: "qt", fixture: f, engine: "exiftool", variant: "A utc-string", check: Check::Qt, time200: true };
        let r = c.measure(&spec, |c, p| c.et_write(p, &[], &tags))?;
        push(c, r);
        // B: local value with QuickTimeUTC=1
        let tags = qt_tags(T_LOCAL);
        let spec = Spec { group: "qt", fixture: f, engine: "exiftool", variant: "B local+QuickTimeUTC=1", check: Check::Qt, time200: false };
        let r = c.measure(&spec, |c, p| c.et_write(p, &["-api", "QuickTimeUTC=1"], &tags))?;
        push(c, r);
        // C: local value, option off
        let spec = Spec { group: "qt", fixture: f, engine: "exiftool", variant: "C local, no option", check: Check::Qt, time200: false };
        let r = c.measure(&spec, |c, p| c.et_write(p, &[], &tags))?;
        push(c, r);
    }
    Ok(())
}

fn native_quicktime(c: &mut Ctx) -> Result<()> {
    for f in QT_FILES {
        let spec = Spec { group: "qt", fixture: f, engine: "native", variant: "in-place", check: Check::Qt, time200: true };
        let r = c.measure(&spec, |_, p| match qt::patch(p, target_utc()) {
            Ok(_) => Ok((true, String::new())),
            Err(e) => Ok((false, e.to_string())),
        })?;
        push(c, r);
    }
    Ok(())
}

fn lofty_audio(c: &mut Ctx) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::prelude::*;
    use lofty::tag::{ItemKey, Tag};
    use lofty::tag::TagType;
    for (f, v23, riff) in [("tone.mp3", false, false), ("tone.mp3", true, false), ("tone-v23.mp3", false, false), ("tone-v23.mp3", true, false), ("tone.flac", false, false), ("tone.ogg", false, false), ("tone.m4a", false, false), ("tone.wav", false, false), ("tone.wav", false, true), ("tone.aac", false, false)] {
        let variant = if riff { "RIFF INFO ICRD" } else if v23 { "use_id3v23" } else { "default" };
        let spec = Spec { group: "audio", fixture: f, engine: "lofty", variant, check: Check::Audio, time200: true };
        let r = c.measure(&spec, |_, p| {
            let run = || -> Result<()> {
                let mut tf = lofty::read_from_path(p)?;
                if riff {
                    tf.insert_tag(Tag::new(TagType::RiffInfo));
                } else if tf.primary_tag_mut().is_none() {
                    let tt = tf.primary_tag_type();
                    tf.insert_tag(Tag::new(tt));
                }
                let tag = if riff { tf.tag_mut(TagType::RiffInfo) } else { tf.primary_tag_mut() }.ok_or_else(|| anyhow!("no tag"))?;
                tag.insert_text(ItemKey::RecordingDate, "2025-01-05T22:07:23".to_string());
                let opts = if v23 { WriteOptions::default().use_id3v23(true) } else { WriteOptions::default() };
                tf.save_to_path(p, opts)?;
                Ok(())
            };
            match run() {
                Ok(()) => Ok((true, String::new())),
                Err(e) => Ok((false, e.to_string())),
            }
        })?;
        push(c, r);
    }
    Ok(())
}

/// Formats that the matrix gives file times only: check that ExifTool cannot write them either.
fn exiftool_other(c: &mut Ctx) -> Result<()> {
    let utc_str = fmt_exif(target_utc());
    for f in ["clip.mkv", "clip.avi"] {
        let tags = qt_tags(&utc_str);
        let spec = Spec { group: "other", fixture: f, engine: "exiftool", variant: "QuickTime tags", check: Check::Qt, time200: false };
        let r = c.measure(&spec, |c, p| c.et_write(p, &[], &tags))?;
        push(c, r);
        let tags = exif_tags();
        let spec = Spec { group: "other", fixture: f, engine: "exiftool", variant: "EXIF tags", check: Check::Exif, time200: false };
        let r = c.measure(&spec, |c, p| c.et_write(p, &[], &tags))?;
        push(c, r);
    }
    Ok(())
}

