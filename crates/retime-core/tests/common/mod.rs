//! Helpers shared by the Phase 3 integration tests: fixtures per extension, plan building,
//! read-back through the same readers the product uses.
#![allow(dead_code)]

use retime_core::apply::ApplyOptions;
use retime_core::engine::exiftool;
use retime_core::job::JobControl;
use retime_core::journal::UndoOptions;
use retime_core::pipeline::{plan_folder, PipelineOptions};
use retime_core::plan::Plan;
use retime_core::read::{read_all, MetaValue, ReadOutcome};
use retime_core::scan::{scan, ScanOptions};
use retime_core::time::Zone;
use retime_fixtures::{images, isobmff, media, util, ExifDates, Mp3Tag, Mp4Opts};
use std::path::{Path, PathBuf};

/// The name date of every fixture file: `2025-01-05 22:07:NN` local time.
pub const NAME_DATE: &str = "2025-01-05 22:07";

/// All 26 supported extensions of the capability matrix, in a fixed order.
pub const EXTENSIONS: [&str; 26] = [
    "jpg", "jpeg", "png", "heic", "heif", "avif", "gif", "bmp", "tiff", "tif", "webp", "mp4", "m4v", "mov",
    "avi", "mkv", "webm", "3gp", "mpg", "mpeg", "wav", "mp3", "aac", "flac", "ogg", "m4a",
];

pub fn exiftool_exe() -> PathBuf {
    exiftool::locate().expect("vendor/exiftool/exiftool.exe (run scripts/fetch-exiftool.ps1)")
}

pub fn real_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("real")
        .join(name)
}

/// The bytes of a fixture of extension `ext`, holding the date 2020-02-03 04:05:06 (or none).
pub fn fixture_bytes(ext: &str) -> Vec<u8> {
    let exif = ExifDates::all("2020:02:03 04:05:06");
    let old = util::unix_utc(2020, 2, 3, 4, 5, 6);
    match ext {
        "jpg" | "jpeg" => images::jpeg(Some(&exif), None),
        "png" => images::png(Some(&exif), Some("2020-02-03T04:05:06")),
        "tiff" | "tif" => images::tiff(&exif),
        "webp" => images::webp(&exif),
        "gif" => images::gif(Some("2020-02-03T04:05:06")),
        "bmp" => images::bmp(),
        "heic" | "heif" => std::fs::read(real_fixture("photo.heic")).expect("photo.heic"),
        "avif" => std::fs::read(real_fixture("photo.avif")).expect("photo.avif"),
        "mp4" => isobmff::mp4(&Mp4Opts::default().with_time(old)),
        "m4v" => isobmff::mp4(
            &Mp4Opts {
                version: 1,
                moov_last: true,
                ..Mp4Opts::default()
            }
            .with_time(old),
        ),
        "mov" => isobmff::mp4(
            &Mp4Opts {
                brand: *b"qt  ",
                keys_creation_date: Some("2020-02-03T04:05:06+0900".into()),
                ..Mp4Opts::default()
            }
            .with_time(old),
        ),
        "3gp" => isobmff::mp4(
            &Mp4Opts {
                brand: *b"3gp4",
                ..Mp4Opts::default()
            }
            .with_time(old),
        ),
        "avi" => media::avi(Some("Mon Feb 03 04:05:06 2020")),
        "mkv" => media::mkv("matroska", Some(media::mkv_date_ns(old))),
        "webm" => media::mkv("webm", None),
        "mpg" | "mpeg" => media::mpeg(),
        "wav" => media::wav(Some("2020-02-03")),
        "mp3" => media::mp3(
            &Mp3Tag {
                tdrc: Some("2020-02-03T04:05:06".into()),
                ..Mp3Tag::default()
            },
            true,
        ),
        "aac" => media::aac(),
        "flac" => media::flac(&[("DATE", "2020-02-03T04:05:06")]),
        "ogg" => media::ogg(&[("DATE", "2020-02-03T04:05:06")]),
        "m4a" => isobmff::mp4(
            &Mp4Opts {
                brand: *b"M4A ",
                audio: true,
                itunes_day: Some("2020-02-03T04:05:06".into()),
                ..Mp4Opts::default()
            }
            .with_time(old),
        ),
        other => panic!("no fixture for {other}"),
    }
}

/// The file name of the matrix fixture number `n` of extension `ext`.
pub fn matrix_name(n: usize, ext: &str) -> String {
    format!("IMG_20250105_2207{n:02}.{ext}")
}

/// Writes one fixture per extension of the matrix into `dir`.
pub fn write_matrix(dir: &Path) -> Vec<(String, PathBuf)> {
    EXTENSIONS
        .iter()
        .enumerate()
        .map(|(n, ext)| {
            let p = retime_fixtures::write(dir, &matrix_name(n, ext), &fixture_bytes(ext))
                .expect("write fixture");
            ((*ext).to_string(), p)
        })
        .collect()
}

pub fn bangkok() -> Zone {
    Zone::named("Asia/Bangkok").expect("Asia/Bangkok")
}

/// Scans `dir`, detects, reads and plans, with every selectable row selected.
pub fn plan_all(dir: &Path, zone: &Zone) -> Plan {
    let mut opts = PipelineOptions::new(zone.clone());
    opts.exiftool = Some(exiftool_exe());
    let mut plan = plan_folder(dir, &opts, &JobControl::new()).expect("plan");
    plan.select_all();
    plan
}

/// Apply options with a private journal folder.
pub fn apply_opts(journal: &Path, zone: &Zone) -> ApplyOptions {
    let mut o = ApplyOptions::new(zone.clone());
    o.journal_dir = Some(journal.to_path_buf());
    o.exiftool = Some(exiftool_exe());
    o
}

pub fn undo_opts(journal: &Path) -> UndoOptions {
    UndoOptions {
        journal_dir: Some(journal.to_path_buf()),
        exiftool: Some(exiftool_exe()),
    }
}

/// Reads the current date of one file through the product's reader chain.
pub fn read_one(path: &Path) -> ReadOutcome {
    let files = scan(
        path.parent().expect("parent"),
        &ScanOptions {
            recursive: false,
            ..ScanOptions::default()
        },
        &JobControl::new(),
    )
    .expect("scan")
    .files;
    let f = files.into_iter().filter(|f| f.path == path).collect::<Vec<_>>();
    read_all(&f, Some(&exiftool_exe()), &JobControl::new())
        .expect("read")
        .into_iter()
        .next()
        .expect("one outcome")
}

/// The instant of the date read from a file, in `zone`.
pub fn read_instant(path: &Path, zone: &Zone) -> Option<i64> {
    read_one(path)
        .date
        .and_then(|d| d.value.instant_in(zone).expect("instant"))
}

pub fn read_value(path: &Path) -> Option<MetaValue> {
    read_one(path).date.map(|d| d.value)
}

/// The Unix seconds of 2025-01-05 22:07:`sec` in Bangkok (UTC+7).
pub fn bangkok_unix(sec: u32) -> i64 {
    util::unix_utc(2025, 1, 5, 15, 7, sec)
}

/// A fresh folder `scratch/<name>/` for the files and a sibling `scratch/<name>-journal/`.
pub fn scratch_pair(name: &str) -> (PathBuf, PathBuf) {
    let d = retime_fixtures::scratch_dir(name).expect("scratch");
    let j = retime_fixtures::scratch_dir(&format!("{name}-journal")).expect("journal scratch");
    (d, j)
}

/// Reads tag values with ExifTool (`-G0`, so keys are `EXIF:...`, `XMP:...`, `PNG:...`).
pub fn et_tags(path: &Path, tags: &[&str]) -> Vec<(String, Option<String>)> {
    let mut s = exiftool::Session::start(&exiftool_exe()).expect("session");
    let names: Vec<String> = tags.iter().map(|t| (*t).to_string()).collect();
    let r = exiftool::read_tags(&mut s, path, &names).expect("read_tags");
    let _ = s.close();
    r
}
