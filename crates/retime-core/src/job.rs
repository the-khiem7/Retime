//! Cooperative control of a long-running job: a cancel flag and a progress callback.
//!
//! Scan, read and apply run on a worker thread. The caller keeps a clone of the control,
//! sets `cancel` from another thread and receives `Progress` values through the callback.
//! The callback may be called very often; a GUI must coalesce what it shows (RTM-D28).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Which stage of the pipeline a progress value belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Scan,
    Read,
    Plan,
    Apply,
}

/// One progress report.
#[derive(Debug, Clone)]
pub struct Progress {
    pub stage: Stage,
    /// Items finished so far.
    pub done: usize,
    /// Total items when known (zero while a scan is still counting).
    pub total: usize,
    /// Name of the item being handled, when there is one.
    pub current: Option<String>,
    /// Bytes of the files finished so far (apply only; zero when not known).
    pub bytes_done: u64,
    /// Bytes of all files of the job (apply only; zero when not known).
    pub bytes_total: u64,
    /// Time since the job started (apply only).
    pub elapsed: Duration,
}

impl Progress {
    /// Estimated time left, from the bytes done when they are known, else from the files done.
    /// None until something is finished.
    pub fn eta(&self) -> Option<Duration> {
        let (done, total) = if self.bytes_total > 0 {
            (self.bytes_done as f64, self.bytes_total as f64)
        } else {
            (self.done as f64, self.total as f64)
        };
        if done <= 0.0 || total <= done {
            return None;
        }
        Some(self.elapsed.mul_f64((total - done) / done))
    }
}

type ProgressFn = dyn Fn(&Progress) + Send + Sync;

/// Cancel flag plus optional progress callback; cheap to clone.
#[derive(Clone, Default)]
pub struct JobControl {
    cancel: Arc<AtomicBool>,
    progress: Option<Arc<ProgressFn>>,
}

impl std::fmt::Debug for JobControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobControl")
            .field("cancelled", &self.is_cancelled())
            .field("has_progress", &self.progress.is_some())
            .finish()
    }
}

impl JobControl {
    /// A control with no callback and a fresh cancel flag.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a progress callback.
    #[must_use]
    pub fn with_progress(mut self, f: impl Fn(&Progress) + Send + Sync + 'static) -> Self {
        self.progress = Some(Arc::new(f));
        self
    }

    /// Shares an existing cancel flag, so one flag can stop several jobs.
    #[must_use]
    pub fn with_cancel_flag(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel = flag;
        self
    }

    /// Asks the job to stop after the item it is handling.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// True once `cancel` was called.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub(crate) fn report(&self, stage: Stage, done: usize, total: usize, current: Option<&str>) {
        if let Some(f) = &self.progress {
            f(&Progress {
                stage,
                done,
                total,
                current: current.map(str::to_string),
                bytes_done: 0,
                bytes_total: 0,
                elapsed: Duration::ZERO,
            });
        }
    }

    /// Reports apply progress with bytes and elapsed time (JOB-1).
    pub(crate) fn report_apply(
        &self,
        done: usize,
        total: usize,
        current: Option<&str>,
        bytes_done: u64,
        bytes_total: u64,
        elapsed: Duration,
    ) {
        if let Some(f) = &self.progress {
            f(&Progress {
                stage: Stage::Apply,
                done,
                total,
                current: current.map(str::to_string),
                bytes_done,
                bytes_total,
                elapsed,
            });
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Background apply job (JOB-1, JOB-2, RTM-D28)

use crate::apply::{apply_with, ApplyOptions, ApplyReport, FileOutcome};
use crate::error::{Error, Result};
use crate::plan::Plan;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::thread::JoinHandle;

/// One event of a running apply job.
#[derive(Debug, Clone)]
pub enum JobEvent {
    Progress(Progress),
    File(FileOutcome),
}

/// Everything that happened since the last `poll`, coalesced: only the newest progress value, every
/// finished file in order. A window calls `poll` at most once every 50 ms (RTM-D28).
#[derive(Debug, Clone, Default)]
pub struct Batch {
    pub progress: Option<Progress>,
    pub files: Vec<FileOutcome>,
    /// The worker has ended; call `wait` for the report.
    pub finished: bool,
}

/// An apply run on a worker thread with a shared cancel flag.
pub struct ApplyJob {
    control: JobControl,
    events: Receiver<JobEvent>,
    handle: Option<JoinHandle<Result<ApplyReport>>>,
}

impl std::fmt::Debug for ApplyJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApplyJob")
            .field("control", &self.control)
            .finish_non_exhaustive()
    }
}

impl ApplyJob {
    /// Starts applying `plan` on a worker thread. The plan moves to the worker; the caller keeps its
    /// own copy for the table and updates it from the events.
    pub fn start(plan: Plan, opts: ApplyOptions) -> ApplyJob {
        let (tx, events) = channel();
        let tx_files = tx.clone();
        let control = JobControl::new().with_progress(move |p| {
            // A closed receiver only means nobody watches the job any more.
            let _ = tx.send(JobEvent::Progress(p.clone()));
        });
        let worker_control = control.clone();
        let handle = std::thread::Builder::new()
            .name("retime-apply".to_string())
            .spawn(move || {
                apply_with(&plan, &opts, &worker_control, &mut |o| {
                    let _ = tx_files.send(JobEvent::File(o.clone()));
                })
            })
            .ok();
        ApplyJob {
            control,
            events,
            handle,
        }
    }

    /// Asks the job to stop after the file in hand; the rest are reported `Cancelled`.
    pub fn cancel(&self) {
        self.control.cancel();
    }

    /// The control of the job (cancel flag and progress callback).
    pub fn control(&self) -> &JobControl {
        &self.control
    }

    /// Drains the events queued since the last call into one coalesced batch.
    pub fn poll(&self) -> Batch {
        // The worker state is read first: when it has ended, every event is already queued, so the
        // drain below sees all of them.
        let ended = self.handle.as_ref().is_none_or(JoinHandle::is_finished);
        let mut batch = Batch::default();
        loop {
            match self.events.try_recv() {
                Ok(JobEvent::Progress(p)) => batch.progress = Some(p),
                Ok(JobEvent::File(f)) => batch.files.push(f),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    batch.finished = true;
                    break;
                }
            }
        }
        batch.finished |= ended;
        batch
    }
    /// Waits for the worker and returns the report.
    pub fn wait(mut self) -> Result<ApplyReport> {
        let Some(h) = self.handle.take() else {
            return Err(Error::WriteFailed {
                path: std::path::PathBuf::new(),
                reason: "the worker thread could not be started".to_string(),
            });
        };
        h.join().unwrap_or_else(|_| {
            Err(Error::WriteFailed {
                path: std::path::PathBuf::new(),
                reason: "the worker thread panicked".to_string(),
            })
        })
    }
}
