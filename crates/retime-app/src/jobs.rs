//! Background jobs of the window: one worker thread, a cancel flag, the newest progress value and
//! the result. The window polls these from a 50 ms timer, so the worker never calls into Slint and
//! a job that reports a thousand files a second costs the window one update per tick (RTM-D28).

use retime_core::job::{JobControl, Progress};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A running worker.
pub struct Bg<T> {
    pub control: JobControl,
    progress: Arc<Mutex<Option<Progress>>>,
    rx: Receiver<T>,
    pub started: Instant,
}

impl<T: Send + 'static> Bg<T> {
    /// Runs `work` on a thread named `name`. Returns `None` when the thread cannot be started.
    pub fn spawn(name: &str, work: impl FnOnce(JobControl) -> T + Send + 'static) -> Option<Bg<T>> {
        let progress = Arc::new(Mutex::new(None));
        let sink = progress.clone();
        let control = JobControl::new().with_progress(move |p| {
            if let Ok(mut g) = sink.lock() {
                *g = Some(p.clone());
            }
        });
        let worker = control.clone();
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                // A closed receiver only means the window dropped the job.
                let _ = tx.send(work(worker));
            })
            .ok()?;
        Some(Bg {
            control,
            progress,
            rx,
            started: Instant::now(),
        })
    }

    /// The newest progress value.
    pub fn latest(&self) -> Option<Progress> {
        self.progress.lock().ok().and_then(|g| g.clone())
    }

    /// The result, once the worker has finished. `Err` means the worker ended without one.
    pub fn try_result(&self) -> Option<Result<T, ()>> {
        match self.rx.try_recv() {
            Ok(v) => Some(Ok(v)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(())),
        }
    }
}

/// `1:05` or `1:02:03`.
pub fn format_clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Thousands separated by commas.
pub fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `12.3 MB`.
pub fn format_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// Estimated time left from the share done, none until something is done.
pub fn eta_from(done: usize, total: usize, elapsed: Duration) -> Option<Duration> {
    (done > 0 && total > done).then(|| elapsed.mul_f64((total - done) as f64 / done as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_durations_read_well() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(1000), "1,000");
        assert_eq!(group(10_000), "10,000");
        assert_eq!(group(1_234_567), "1,234,567");
        assert_eq!(format_clock(Duration::from_secs(65)), "1:05");
        assert_eq!(format_clock(Duration::from_secs(3723)), "1:02:03");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(40 * 1024 * 1024), "40.0 MB");
    }

    #[test]
    fn eta_scales_with_the_work_left() {
        assert_eq!(eta_from(0, 10, Duration::from_secs(5)), None);
        assert_eq!(eta_from(10, 10, Duration::from_secs(5)), None);
        assert_eq!(
            eta_from(5, 20, Duration::from_secs(10)),
            Some(Duration::from_secs(30))
        );
    }

    #[test]
    fn a_worker_reports_progress_and_a_result() {
        let bg = Bg::spawn("test-worker", |ctl| {
            ctl.cancel();
            7
        })
        .expect("thread");
        let mut got = None;
        for _ in 0..200 {
            if let Some(r) = bg.try_result() {
                got = Some(r);
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(got, Some(Ok(7)));
        assert!(bg.control.is_cancelled(), "the worker shares the cancel flag");
    }
}
