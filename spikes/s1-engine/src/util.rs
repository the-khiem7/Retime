use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Seconds between 1904-01-01 and 1970-01-01.
pub const QT_EPOCH_DELTA: i64 = 2_082_844_800;

/// The value every writer is asked to store: wall clock 2025-01-05 22:07:23 at UTC+07:00.
pub const TARGET_LOCAL: (i64, i64, i64, i64, i64, i64) = (2025, 1, 5, 22, 7, 23);
pub const TARGET_OFFSET_MIN: i64 = 420;
/// The date every fixture carries before a write (UTC), where the format can hold one.
pub const OLD_UTC: (i64, i64, i64, i64, i64, i64) = (2001, 2, 3, 4, 5, 6);

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn unix_of(t: (i64, i64, i64, i64, i64, i64)) -> i64 {
    days_from_civil(t.0, t.1, t.2) * 86_400 + t.3 * 3600 + t.4 * 60 + t.5
}

pub fn civil_of(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

pub fn target_naive() -> i64 {
    unix_of(TARGET_LOCAL)
}
pub fn target_utc() -> i64 {
    target_naive() - TARGET_OFFSET_MIN * 60
}

pub fn fmt_exif(secs: i64) -> String {
    let c = civil_of(secs);
    format!("{:04}:{:02}:{:02} {:02}:{:02}:{:02}", c.0, c.1, c.2, c.3, c.4, c.5)
}
pub fn fmt_iso(secs: i64) -> String {
    let c = civil_of(secs);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", c.0, c.1, c.2, c.3, c.4, c.5)
}

/// Parses `YYYY:MM:DD HH:MM:SS`, `YYYY-MM-DDTHH:MM:SS`, optional fraction and optional `Z`/`+HH:MM`/`+HHMM`.
/// Returns (naive wall-clock seconds, offset in minutes when present).
pub fn parse_ts(s: &str) -> Option<(i64, Option<i64>)> {
    let b: Vec<char> = s.trim().chars().collect();
    if b.len() < 19 {
        return None;
    }
    let num = |a: usize, n: usize| -> Option<i64> { b[a..a + n].iter().collect::<String>().parse().ok() };
    let (y, mo, d, h, mi, se) = (num(0, 4)?, num(5, 2)?, num(8, 2)?, num(11, 2)?, num(14, 2)?, num(17, 2)?);
    let mut rest: String = b[19..].iter().collect();
    if rest.starts_with('.') {
        rest = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit()).to_string();
    }
    let rest = rest.trim();
    let off = if rest.is_empty() {
        None
    } else if rest == "Z" {
        Some(0)
    } else if rest.starts_with('+') || rest.starts_with('-') {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let digits: String = rest[1..].chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() < 4 {
            return None;
        }
        let hh: i64 = digits[0..2].parse().ok()?;
        let mm: i64 = digits[2..4].parse().ok()?;
        Some(sign * (hh * 60 + mm))
    } else {
        None
    };
    Some((unix_of((y, mo, d, h, mi, se)), off))
}

pub fn sha256_file(p: &Path) -> Result<String> {
    let data = std::fs::read(p).with_context(|| format!("read {}", p.display()))?;
    Ok(hex(&Sha256::digest(&data)))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn run(cmd: &str, args: &[String]) -> Result<Output> {
    let mut c = Command::new(cmd);
    c.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.output().with_context(|| format!("spawn {cmd}"))
}

pub fn ffmpeg(args: &[&str]) -> Result<Output> {
    let mut a: Vec<String> = vec!["-hide_banner".into(), "-y".into()];
    a.extend(args.iter().map(|s| s.to_string()));
    run("ffmpeg", &a)
}

pub fn ffmpeg_ok(args: &[&str]) -> Result<()> {
    let o = ffmpeg(args)?;
    if !o.status.success() {
        bail!("ffmpeg {:?} failed: {}", args, String::from_utf8_lossy(&o.stderr));
    }
    Ok(())
}

pub fn spike_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn exiftool_exe() -> PathBuf {
    spike_dir().join("../../vendor/exiftool/exiftool.exe")
}

/// Count of differing bytes between two files of equal length; None when lengths differ.
pub fn diff_bytes(a: &Path, b: &Path) -> Result<Option<usize>> {
    let (x, y) = (std::fs::read(a)?, std::fs::read(b)?);
    if x.len() != y.len() {
        return Ok(None);
    }
    Ok(Some(x.iter().zip(&y).filter(|(p, q)| p != q).count()))
}

pub fn median(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}
