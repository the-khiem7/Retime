//! Read-back helpers: nom-exif, lofty, and ExifTool JSON.

use crate::etx::Et;
use anyhow::Result;
use lofty::prelude::*;
use nom_exif::{ExifTag, MediaKind, MediaParser, MediaSource, TrackInfoTag};
use std::collections::BTreeMap;
use std::path::Path;

pub type Map = BTreeMap<String, String>;

/// Dates as nom-exif sees them. Err text when the format is not supported.
pub fn nomexif(path: &Path) -> std::result::Result<Map, String> {
    let mut m = Map::new();
    let ms = MediaSource::open(path).map_err(|e| e.to_string())?;
    let mut parser = MediaParser::new();
    match ms.kind() {
        MediaKind::Image => {
            let iter = parser.parse_exif(ms).map_err(|e| e.to_string())?;
            let exif: nom_exif::Exif = iter.into();
            for (name, tag) in [
                ("DateTimeOriginal", ExifTag::DateTimeOriginal),
                ("CreateDate", ExifTag::CreateDate),
                ("ModifyDate", ExifTag::ModifyDate),
                ("OffsetTime", ExifTag::OffsetTime),
                ("OffsetTimeOriginal", ExifTag::OffsetTimeOriginal),
                ("OffsetTimeDigitized", ExifTag::OffsetTimeDigitized),
            ] {
                if let Some(v) = exif.get(tag) {
                    m.insert(name.into(), v.to_string());
                }
            }
        }
        MediaKind::Track => {
            let info = parser.parse_track(ms).map_err(|e| e.to_string())?;
            if let Some(v) = info.get(TrackInfoTag::CreateDate) {
                m.insert("CreateDate".into(), v.to_string());
            }
        }
    }
    Ok(m)
}

/// Dates and tags with Date/Year/Offset in the name, via the shared ExifTool session.
pub fn exiftool_dates(et: &mut Et, path: &Path) -> Result<(Map, String)> {
    let r = et.exec(&[
        "-charset".into(),
        "filename=utf8".into(),
        "-j".into(),
        "-G1".into(),
        "-a".into(),
        "-s".into(),
        "-api".into(),
        "QuickTimeUTC=0".into(),
        path.to_string_lossy().into_owned(),
    ])?;
    let mut m = Map::new();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&r.stdout) {
        if let Some(o) = v.get(0).and_then(|x| x.as_object()) {
            for (k, val) in o {
                let kl = k.to_lowercase();
                let name = kl.rsplit(':').next().unwrap_or("");
                let keep = name.contains("date")
                    || name == "year"
                    || name.contains("offsettime")
                    || name == "time"
                    || name.contains("icrd")
                    || name.contains("recordingtime")
                    || name == "creationdate"
                    || name.contains("creationtime")
                    || name == "warning"
                    || name == "error";
                let skip = name.contains("timescale") || name.contains("update") || name == "filemodifydate" || name == "fileaccessdate" || name == "filecreatedate" || name == "filetypeextension";
                if keep && !skip && !kl.starts_with("system:") && !kl.starts_with("file:") {
                    m.insert(k.clone(), val.as_str().map(|s| s.to_string()).unwrap_or_else(|| val.to_string()));
                }
            }
        }
    }
    Ok((m, r.stderr.trim().to_string()))
}

/// lofty recording date: tag type + text, for every tag in the file.
pub fn lofty_dates(path: &Path) -> std::result::Result<Vec<(String, String)>, String> {
    let tf = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for t in tf.tags() {
        out.push((format!("{:?}", t.tag_type()), t.get_string(ItemKey::RecordingDate).unwrap_or("").to_string()));
    }
    Ok(out)
}
