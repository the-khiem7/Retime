//! Synthetic media generator for Retime tests.
//!
//! Every file is built byte by byte in pure Rust: no external tool and no personal media.
//! Files are tiny (well under 50 KB) and carry known metadata. Output goes under
//! `tests/fixtures/generated/` (git-ignored) or any directory the caller names.

pub mod images;
pub mod isobmff;
pub mod media;
pub mod util;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub use images::ExifDates;
pub use isobmff::Mp4Opts;
pub use media::Mp3Tag;

/// `tests/fixtures/generated/` of this repository.
pub fn generated_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("generated")
}

/// A clean, empty directory `tests/fixtures/generated/scratch/<name>/` for one test.
pub fn scratch_dir(name: &str) -> io::Result<PathBuf> {
    let dir = generated_root().join("scratch").join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Writes `bytes` to `dir/name`, creating parent folders, and returns the full path.
pub fn write(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, bytes)?;
    Ok(path)
}

/// Sets the creation and last-write times of a file (whole seconds since the Unix epoch).
pub fn set_file_times(path: &Path, created_unix: i64, modified_unix: i64) -> io::Result<()> {
    use std::os::windows::fs::FileTimesExt;
    let to_time = |s: i64| -> SystemTime {
        if s >= 0 {
            SystemTime::UNIX_EPOCH + Duration::from_secs(s as u64)
        } else {
            SystemTime::UNIX_EPOCH - Duration::from_secs(s.unsigned_abs())
        }
    };
    let file = fs::OpenOptions::new().write(true).open(path)?;
    let times = fs::FileTimes::new()
        .set_created(to_time(created_unix))
        .set_modified(to_time(modified_unix))
        .set_accessed(to_time(modified_unix));
    file.set_times(times)
}

/// Marks a file hidden (Windows HIDDEN attribute) through `attrib`.
pub fn set_hidden(path: &Path) -> io::Result<()> {
    let status = std::process::Command::new("attrib")
        .arg("+H")
        .arg(path)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("attrib +H failed with {status}")))
    }
}

/// The standard corpus: one file per supported container with a known name date and a
/// metadata date that differs from it. Returns the paths written.
pub fn generate_corpus(dir: &Path) -> io::Result<Vec<PathBuf>> {
    use isobmff::mp4;
    let t = unix_2025_01_05_22_07_23();
    let mut out = Vec::new();
    let exif = ExifDates::all("2020:02:03 04:05:06");
    out.push(write(
        dir,
        "IMG_20250105_220723.jpg",
        &images::jpeg(Some(&exif), None),
    )?);
    out.push(write(
        dir,
        "20250105_220723.png",
        &images::png(Some(&exif), Some("2020-02-03T04:05:06")),
    )?);
    out.push(write(dir, "20250105_220724.tiff", &images::tiff(&exif))?);
    out.push(write(dir, "20250105_220725.webp", &images::webp(&exif))?);
    out.push(write(
        dir,
        "20250105_220726.gif",
        &images::gif(Some("2020-02-03T04:05:06")),
    )?);
    out.push(write(dir, "20250105_220727.bmp", &images::bmp())?);
    out.push(write(
        dir,
        "VID_20250105_220723.mp4",
        &mp4(&Mp4Opts::default().with_time(t - 86_400)),
    )?);
    out.push(write(
        dir,
        "VID_20250105_220724.mov",
        &mp4(&Mp4Opts {
            brand: *b"qt  ",
            ..Mp4Opts::default()
        }),
    )?);
    out.push(write(
        dir,
        "VID_20250105_220725.3gp",
        &mp4(&Mp4Opts {
            brand: *b"3gp4",
            ..Mp4Opts::default()
        }),
    )?);
    out.push(write(
        dir,
        "VID_20250105_220726.m4v",
        &mp4(&Mp4Opts {
            version: 1,
            moov_last: true,
            ..Mp4Opts::default()
        }
        .with_time(t - 3600)),
    )?);
    out.push(write(
        dir,
        "20250105_220727.avi",
        &media::avi(Some("Mon Feb 03 04:05:06 2020")),
    )?);
    out.push(write(
        dir,
        "20250105_220728.mkv",
        &media::mkv(
            "matroska",
            Some(media::mkv_date_ns(util::unix_utc(2020, 2, 3, 4, 5, 6))),
        ),
    )?);
    out.push(write(dir, "20250105_220729.webm", &media::mkv("webm", None))?);
    out.push(write(dir, "20250105_220730.mpg", &media::mpeg())?);
    let tag = Mp3Tag {
        tdrc: Some("2020-02-03T04:05:06".into()),
        ..Mp3Tag::default()
    };
    out.push(write(dir, "20250105_220731.mp3", &media::mp3(&tag, true))?);
    out.push(write(
        dir,
        "20250105_220732.flac",
        &media::flac(&[("DATE", "2020-02-03")]),
    )?);
    out.push(write(
        dir,
        "20250105_220733.ogg",
        &media::ogg(&[("DATE", "2020-02-03")]),
    )?);
    out.push(write(
        dir,
        "20250105_220734.wav",
        &media::wav(Some("2020-02-03")),
    )?);
    out.push(write(dir, "20250105_220735.aac", &media::aac())?);
    out.push(write(
        dir,
        "20250105_220736.m4a",
        &mp4(&Mp4Opts {
            brand: *b"M4A ",
            audio: true,
            itunes_day: Some("2020-02-03".into()),
            ..Mp4Opts::default()
        }),
    )?);
    Ok(out)
}

/// 2025-01-05 22:07:23 UTC as Unix seconds.
pub fn unix_2025_01_05_22_07_23() -> i64 {
    util::unix_utc(2025, 1, 5, 22, 7, 23)
}
