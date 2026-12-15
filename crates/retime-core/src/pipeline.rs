//! The scan, detect, read and plan chain behind one call, shared by the window and the command line.

use crate::detect::{detect, DetectContext};
use crate::engine::exiftool;
use crate::error::{Error, Result};
use crate::job::{JobControl, Stage};
use crate::patterns::PatternSet;
use crate::plan::{build_plan, Plan, PlanOptions};
use crate::read::read_all;
use crate::scan::{scan, ScanOptions};
use crate::time::Zone;
use std::path::{Path, PathBuf};

/// Everything the chain needs.
#[derive(Debug, Clone)]
pub struct PipelineOptions {
    pub scan: ScanOptions,
    pub zone: Zone,
    pub set_file_times: bool,
    pub patterns: PatternSet,
    pub detect: DetectContext,
    /// The bundled `exiftool.exe` for the read fallback; `None` leaves those files `unknown`.
    pub exiftool: Option<PathBuf>,
}

impl PipelineOptions {
    /// Defaults for `zone`: recursive, all types, built-in patterns, file times on, and the
    /// bundled ExifTool when it can be found.
    pub fn new(zone: Zone) -> Self {
        Self {
            scan: ScanOptions::default(),
            zone,
            set_file_times: true,
            patterns: PatternSet::builtin(),
            detect: DetectContext::default(),
            exiftool: exiftool::locate().ok(),
        }
    }
}

/// Scans `root`, detects every name once, reads every current date and builds the plan.
pub fn plan_folder(root: &Path, opts: &PipelineOptions, ctl: &JobControl) -> Result<Plan> {
    let scanned = scan(root, &opts.scan, ctl)?;
    if scanned.cancelled || ctl.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let detections: Vec<_> = scanned
        .files
        .iter()
        .map(|f| detect(&opts.patterns, &f.name, &opts.detect))
        .collect();
    let reads = read_all(&scanned.files, opts.exiftool.as_deref(), ctl)?;
    ctl.report(Stage::Plan, 0, scanned.files.len(), None);
    let plan_opts = PlanOptions {
        zone: opts.zone.clone(),
        set_file_times: opts.set_file_times,
    };
    let plan = build_plan(&scanned.files, detections, &reads, scanned.errors, &plan_opts)?;
    ctl.report(Stage::Plan, plan.rows.len(), plan.rows.len(), None);
    Ok(plan)
}
