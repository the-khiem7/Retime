//! The log file of JOB-5: `tracing` events go to `%LOCALAPPDATA%\Retime\logs\retime-YYYYMMDD.log`.
//! The per-pattern trace of DET-11 (target `retime::detect`) is written only while the verbose
//! setting is on; the setting can change while the program runs.

use retime_core::time::utc_wall;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::Layer;

/// The target of the pattern trace events of the core (DET-11).
const DETECT_TARGET: &str = "retime::detect";

static VERBOSE: AtomicBool = AtomicBool::new(false);

/// Turns the per-pattern trace on or off.
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

/// True when the per-pattern trace is on.
pub fn verbose() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

/// Whether an event of `target` at `level` is written (the filter of the log file).
pub fn wanted(target: &str, level: tracing::Level, verbose: bool) -> bool {
    if target.starts_with(DETECT_TARGET) {
        return verbose;
    }
    let ours = target.starts_with("retime");
    level
        <= if ours {
            tracing::Level::DEBUG
        } else {
            tracing::Level::ERROR
        }
}

#[derive(Clone)]
struct SharedFile(Arc<Mutex<File>>);

struct Guard<'a>(std::sync::MutexGuard<'a, File>);

impl Write for Guard<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl<'a> MakeWriter<'a> for SharedFile {
    type Writer = Guard<'a>;
    fn make_writer(&'a self) -> Self::Writer {
        Guard(self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }
}

/// The name of the log file for a Unix time.
pub fn log_file_name(unix: i64) -> String {
    match utc_wall(unix) {
        Ok(w) => format!("retime-{:04}{:02}{:02}.log", w.year(), w.month(), w.day()),
        Err(_) => "retime.log".to_string(),
    }
}

/// Installs the global subscriber that writes to a file in `dir`. Returns the file path, or `None`
/// when the file cannot be opened (the program then runs without a log; nothing prints).
pub fn init(dir: &Path, verbose_on: bool) -> Option<PathBuf> {
    set_verbose(verbose_on);
    std::fs::create_dir_all(dir).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let path = dir.join(log_file_name(now));
    let file = OpenOptions::new().create(true).append(true).open(&path).ok()?;
    let layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(SharedFile(Arc::new(Mutex::new(file))))
        .with_filter(filter_fn(|meta| wanted(meta.target(), *meta.level(), verbose())));
    tracing_subscriber::registry().with(layer).try_init().ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing::Level;

    #[test]
    fn the_pattern_trace_needs_the_verbose_setting() {
        assert!(!wanted("retime::detect", Level::TRACE, false));
        assert!(wanted("retime::detect", Level::TRACE, true));
        assert!(wanted("retime_app", Level::INFO, false));
        assert!(wanted("retime_app", Level::DEBUG, false));
        assert!(wanted("retime_core::apply", Level::DEBUG, false));
        assert!(
            !wanted("nom_exif::exif", Level::DEBUG, false),
            "library chatter stays out of the log"
        );
        assert!(
            !wanted("nom_exif::exif", Level::WARN, false),
            "a library warning per file would flood the log"
        );
        assert!(wanted("nom_exif::exif", Level::ERROR, false));
        assert!(!wanted("retime_app", Level::TRACE, true));
    }

    #[test]
    fn the_log_file_is_named_by_day() {
        // 2025-01-05 22:07:23 UTC
        assert_eq!(log_file_name(1_736_114_843), "retime-20250105.log");
    }
}
