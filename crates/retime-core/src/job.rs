//! Cooperative control of a long-running job: a cancel flag and a progress callback.
//!
//! Scan, read and apply run on a worker thread. The caller keeps a clone of the control,
//! sets `cancel` from another thread and receives `Progress` values through the callback.
//! The callback may be called very often; a GUI must coalesce what it shows (RTM-D28).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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
            });
        }
    }
}
