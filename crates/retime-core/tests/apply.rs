//! Gate of Phase 3 beyond the matrix: interrupted runs, cancel, file times on and off, failed
//! writes, read-only and locked files, dry run, backup copy, undo safety, report and CSV, the
//! background job, and the HEIF retry of RTM-D40.

mod common;

use common::*;
use retime_core::apply::{apply, apply_with, backup_path, ApplyOptions, Outcome};
use retime_core::engine::{exiftool, heif, qt};
use retime_core::filetimes::FileTimes;
use retime_core::job::{ApplyJob, JobControl, Stage};
use retime_core::journal::{list_runs, read_log, recover_with, remove_stale_temps, undo_with, EntryStatus};
use retime_core::kinds::Engine;
use retime_core::plan::RowStatus;
use retime_core::report::{Report, CSV_HEADER};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn write_files(dir: &Path, exts: &[&str]) -> Vec<PathBuf> {
    exts.iter()
        .enumerate()
        .map(|(n, ext)| {
            retime_fixtures::write(dir, &matrix_name(n, ext), &fixture_bytes(ext)).expect("fixture")
        })
        .collect()
}

fn bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).expect("read")
}

fn leftovers(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .expect("dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(".retime-"))
        .collect()
}

fn set_read_only(p: &Path, ro: bool) {
    let mut perm = std::fs::metadata(p).expect("meta").permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(ro);
    std::fs::set_permissions(p, perm).expect("perm");
}

// ---------------------------------------------------------------------------------------------
// Interrupted run

/// Drops every `end` record of a journal, as if the process died after each write and before its
/// end record reached the disk.
fn strip_end_records(journal: &Path) {
    let text = std::fs::read_to_string(journal).expect("journal");
    let kept: Vec<&str> = text.lines().filter(|l| !l.contains("\"t\":\"end\"")).collect();
    std::fs::write(journal, kept.join("\n") + "\n").expect("rewrite journal");
}

#[test]
fn an_interrupted_run_is_rolled_back_at_the_next_start() {
    let (dir, journal) = scratch_pair("interrupted");
    let zone = bangkok();
    let files = write_files(&dir, &["jpg", "mp4", "mp3", "m4a", "bmp"]);
    let plan = plan_all(&dir, &zone);
    let before_bytes: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let before_dates: Vec<_> = files.iter().map(|p| read_one(p).date).collect();
    let before_times: Vec<FileTimes> = files.iter().map(|p| FileTimes::read(p).expect("t")).collect();
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 5);
    let jpath = report.journal.clone().expect("journal");
    strip_end_records(&jpath);
    // A crash also leaves a temporary file behind; recovery lists it (SAF-9).
    let stale = dir.join(".retime-crash-1-w.jpg");
    std::fs::write(&stale, b"partial").expect("stale");
    let log = read_log(&jpath).expect("log");
    assert!(log.entries.iter().all(|e| e.status == EntryStatus::Pending));
    let mut log_with_temp = std::fs::read_to_string(&jpath).expect("j");
    // Point the first entry's temp at the stale file, as a crash during an ExifTool write would.
    let first_temp = log.entries[0].entry.temp.clone().expect("jpg has a temp");
    log_with_temp = log_with_temp.replace(
        &serde_json_escape(&first_temp.to_string_lossy()),
        &serde_json_escape(&stale.to_string_lossy()),
    );
    std::fs::write(&jpath, log_with_temp).expect("j");
    assert_eq!(list_runs(&journal).expect("runs")[0].pending, 5);

    let rec = recover_with(&undo_opts(&journal), &JobControl::new()).expect("recover");
    assert_eq!(rec.restored, 5, "{:?}", rec.failed);
    assert!(rec.failed.is_empty());
    assert_eq!(rec.stale_temps, vec![stale.clone()]);
    assert!(
        stale.exists(),
        "temporary files are deleted only after confirmation"
    );
    assert_eq!(remove_stale_temps(&rec.stale_temps), 1);
    assert!(!stale.exists());
    for (i, p) in files.iter().enumerate() {
        assert_eq!(read_one(p).date, before_dates[i], "{}", p.display());
    }
    // The native patch and the file-times-only row are byte-identical again.
    assert_eq!(bytes(&files[1]), before_bytes[1]);
    assert_eq!(bytes(&files[4]), before_bytes[4]);
    // Creation and last-write times are back (planning and recovery reads move the access time).
    for (i, p) in files.iter().enumerate() {
        let t = FileTimes::read(p).expect("t");
        assert_eq!(
            (t.created, t.modified),
            (before_times[i].created, before_times[i].modified)
        );
    }
    let log = read_log(&jpath).expect("log");
    assert!(log.entries.iter().all(|e| e.status == EntryStatus::RolledBack));
    // A second start finds nothing to do.
    let again = recover_with(&undo_opts(&journal), &JobControl::new()).expect("recover");
    assert_eq!((again.restored, again.failed.len()), (0, 0));
}

fn serde_json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
}

#[test]
fn undo_reports_one_progress_value_per_file() {
    let (dir, journal) = scratch_pair("undo-progress");
    let zone = bangkok();
    write_files(&dir, &["mp4", "png", "mp3"]);
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let ctl = JobControl::new().with_progress(move |p| sink.lock().expect("lock").push((p.done, p.total)));
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &ctl).expect("undo");
    assert_eq!(undo.restored, 3);
    assert_eq!(*seen.lock().expect("lock"), vec![(0, 3), (1, 3), (2, 3)]);
}
/// Opens `p` without delete sharing for `hold`, as an indexer, a sync client or a virus scanner
/// does for a moment after a file changes (RTM-D45).
fn hold_open(p: &Path, hold: std::time::Duration) -> std::thread::JoinHandle<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 2)
        .open(p)
        .expect("open");
    std::thread::spawn(move || {
        std::thread::sleep(hold);
        drop(f);
    })
}

#[test]
fn a_file_held_open_for_a_moment_is_written_after_retries() {
    let (dir, journal) = scratch_pair("busy-short");
    let zone = bangkok();
    // A rewriting audio file: its write takes milliseconds, so the replacement meets the handle.
    let files = write_files(&dir, &["mp3"]);
    let plan = plan_all(&dir, &zone);
    // 1.2 s: the replacement starts within it and the 1.9 s retry window outlasts it, also in a
    // slow debug run.
    let holds: Vec<_> = files
        .iter()
        .map(|p| hold_open(p, std::time::Duration::from_millis(1200)))
        .collect();
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    for h in holds {
        h.join().expect("join");
    }
    assert_eq!(report.written(), 1, "{:?}", report.outcomes);
    for o in &report.outcomes {
        assert!(o.replace_retries > 0, "{}: no retry recorded", o.path.display());
        assert!(o.warnings.iter().any(|w| w.contains("busy")), "{:?}", o.warnings);
    }
    let log = read_log(&report.journal.expect("journal")).expect("log");
    for (l, o) in log.entries.iter().zip(&report.outcomes) {
        assert_eq!(l.status, EntryStatus::Done);
        assert_eq!(
            l.replace_retries, o.replace_retries,
            "the journal keeps the count"
        );
    }
    assert!(leftovers(&dir).is_empty());
}

#[test]
fn a_file_held_open_past_the_cap_fails_and_stays_byte_identical() {
    let (dir, journal) = scratch_pair("busy-long");
    let zone = bangkok();
    let files = write_files(&dir, &["mp3"]);
    let plan = plan_all(&dir, &zone);
    let before = bytes(&files[0]);
    let h = hold_open(&files[0], std::time::Duration::from_millis(4000));
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    h.join().expect("join");
    assert_eq!(report.failed(), 1);
    let Outcome::Failed(reason) = &report.outcomes[0].outcome else {
        panic!("expected Failed, got {:?}", report.outcomes[0].outcome);
    };
    assert!(reason.contains("os error"), "{reason}");
    assert_eq!(bytes(&files[0]), before);
    assert!(leftovers(&dir).is_empty(), "the temporary file is deleted");
}
#[test]
fn a_crash_before_the_first_byte_recovers_as_a_no_op() {
    let (dir, journal) = scratch_pair("crash-before-write");
    let zone = bangkok();
    let files = write_files(&dir, &["mp4", "png"]);
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    // Undo puts the content back, then the end records go: the journal now says "begun, not
    // finished" for files that hold their original values, as after a crash before the write.
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(undo.restored, 2);
    let jpath = report.journal.expect("journal");
    let text = std::fs::read_to_string(&jpath).expect("j");
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| !l.contains("\"t\":\"end\"") && !l.contains("\"t\":\"undo\""))
        .collect();
    std::fs::write(&jpath, kept.join("\n") + "\n").expect("j");
    let before: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let rec = recover_with(&undo_opts(&journal), &JobControl::new()).expect("recover");
    assert_eq!(rec.restored, 2, "{:?}", rec.failed);
    assert_eq!(
        bytes(&files[0]),
        before[0],
        "an untouched movie stays byte-identical"
    );
}

// ---------------------------------------------------------------------------------------------
// Cancel and the background job

#[test]
fn cancel_stops_after_the_file_in_hand_and_leaves_no_half_written_file() {
    let (dir, journal) = scratch_pair("cancel");
    let zone = bangkok();
    let exts = [
        "jpg", "png", "mp4", "mp3", "flac", "mov", "tiff", "ogg", "3gp", "wav",
    ];
    let files = write_files(&dir, &exts);
    let plan = plan_all(&dir, &zone);
    let before: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let ctl = JobControl::new();
    let stopper = ctl.clone();
    let mut seen = 0;
    let report = apply_with(&plan, &apply_opts(&journal, &zone), &ctl, &mut |_| {
        seen += 1;
        if seen == 3 {
            stopper.cancel();
        }
    })
    .expect("apply");
    assert!(report.cancelled);
    assert_eq!(report.outcomes.len(), 10, "one outcome per selected file (JOB-4)");
    let written = report
        .outcomes
        .iter()
        .filter(|o| o.outcome == Outcome::Written)
        .count();
    let cancelled = report
        .outcomes
        .iter()
        .filter(|o| o.outcome == Outcome::Cancelled)
        .count();
    assert_eq!((written, cancelled), (3, 7));
    assert!(
        leftovers(&dir).is_empty(),
        "no temporary file: {:?}",
        leftovers(&dir)
    );
    for o in &report.outcomes {
        let i = files.iter().position(|p| *p == o.path).expect("known file");
        match o.outcome {
            Outcome::Written => {
                let row = &plan.rows[o.index];
                assert_eq!(read_instant(&o.path, &zone), row.name_date.map(|n| n.unix));
            }
            Outcome::Cancelled => assert_eq!(bytes(&o.path), before[i], "{} untouched", o.path.display()),
            ref other => panic!("{other:?}"),
        }
    }
    // The journal holds exactly the three finished files, each closed.
    let log = read_log(report.journal.as_deref().expect("j")).expect("log");
    assert_eq!(log.entries.len(), 3);
    assert!(log.entries.iter().all(|e| e.status == EntryStatus::Done));
    let mut plan = plan;
    report.apply_to_plan(&mut plan);
    assert_eq!(
        plan.rows
            .iter()
            .filter(|r| r.status == RowStatus::Cancelled)
            .count(),
        7
    );
    assert_eq!(
        plan.rows
            .iter()
            .filter(|r| r.status == RowStatus::Written)
            .count(),
        3
    );
}

#[test]
fn the_background_job_reports_coalesced_progress_and_every_file() {
    let (dir, journal) = scratch_pair("job");
    let zone = bangkok();
    write_files(&dir, &["jpg", "mp4", "mp3", "flac", "bmp", "m4v"]);
    let plan = plan_all(&dir, &zone);
    let job = ApplyJob::start(plan.clone(), apply_opts(&journal, &zone));
    let mut files = Vec::new();
    let mut last = None;
    loop {
        let b = job.poll();
        files.extend(b.files);
        if b.progress.is_some() {
            last = b.progress;
        }
        if b.finished {
            let tail = job.poll();
            files.extend(tail.files);
            if tail.progress.is_some() {
                last = tail.progress;
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let report = job.wait().expect("report");
    assert_eq!(report.written(), 6);
    assert_eq!(files.len(), 6, "every finished file arrives once");
    let p = last.expect("a progress value");
    assert_eq!((p.stage, p.done, p.total), (Stage::Apply, 6, 6));
    assert_eq!(p.bytes_done, p.bytes_total);
    assert!(p.bytes_total > 0);
}

#[test]
fn a_job_cancelled_at_once_writes_nothing() {
    let (dir, journal) = scratch_pair("job-cancel");
    let zone = bangkok();
    let files = write_files(&dir, &["mp4", "mov", "3gp"]);
    let before: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let plan = plan_all(&dir, &zone);
    let job = ApplyJob::start(plan, apply_opts(&journal, &zone));
    job.cancel();
    let report = job.wait().expect("report");
    // The flag may be seen before the first file or after it; nothing is ever half-written.
    for (i, p) in files.iter().enumerate() {
        let o = report.outcomes.iter().find(|o| o.path == *p).expect("outcome");
        match o.outcome {
            Outcome::Cancelled => assert_eq!(bytes(p), before[i]),
            Outcome::Written => assert!(qt::scan(p).is_ok()),
            ref other => panic!("{other:?}"),
        }
    }
    assert!(leftovers(&dir).is_empty());
}

// ---------------------------------------------------------------------------------------------
// File times on and off

#[test]
fn a_jpeg_named_heic_is_written_as_a_jpeg_and_undone() {
    let (dir, journal) = scratch_pair("jpeg-named-heic");
    let zone = bangkok();
    // A phone export that keeps the .HEIC name on a JPEG file.
    let p = retime_fixtures::write(&dir, "IMG_20250105_220723.HEIC", &fixture_bytes("jpg")).expect("fixture");
    let plan = plan_all(&dir, &zone);
    let row = plan.rows.iter().find(|r| r.file.path == p).expect("row");
    assert_eq!(row.file.ext, "jpg", "the content decides the format");
    assert_eq!(row.file.named_ext.as_deref(), Some("heic"));
    assert_eq!(row.engine, Engine::ExifTool);
    assert!(
        row.warnings.iter().any(|w| w.contains("is a JPG named .heic")),
        "warning shown: {:?}",
        row.warnings
    );
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 1, "{:?}", report.outcomes);
    assert!(p.exists(), "the file keeps its name");
    assert_eq!(&bytes(&p)[..3], &[0xFF, 0xD8, 0xFF], "still a JPEG");
    assert_eq!(read_instant(&p, &zone), Some(bangkok_unix(23)));
    assert_eq!(
        et_tags(&p, &["EXIF:DateTimeOriginal"])[0].1.as_deref(),
        Some("2025:01:05 22:07:23")
    );
    assert!(
        leftovers(&dir).is_empty(),
        "no helper copy left: {:?}",
        leftovers(&dir)
    );
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!((undo.restored, undo.failed.len()), (1, 0));
    assert_eq!(
        et_tags(&p, &["EXIF:DateTimeOriginal"])[0].1.as_deref(),
        Some("2020:02:03 04:05:06")
    );
    assert!(
        leftovers(&dir).is_empty(),
        "no helper copy left after undo: {:?}",
        leftovers(&dir)
    );
}

#[test]
fn file_times_off_leaves_all_three_times_as_they_were() {
    let (dir, journal) = scratch_pair("times-off");
    let zone = bangkok();
    let files = write_files(&dir, &["jpg", "mp4", "flac", "m4a"]);
    for (n, p) in files.iter().enumerate() {
        let t = 1_600_000_000 + i64::try_from(n).expect("n") * 1000;
        retime_fixtures::set_file_times(p, t, t + 10).expect("times");
    }
    let plan = plan_all(&dir, &zone);
    // Bytes first: reading the content moves the access time.
    let before_bytes: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let before: Vec<FileTimes> = files.iter().map(|p| FileTimes::read(p).expect("t")).collect();
    let mut opts = apply_opts(&journal, &zone);
    opts.set_file_times = false;
    let report = apply(&plan, &opts, &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 4);
    for (i, p) in files.iter().enumerate() {
        assert_eq!(
            FileTimes::read(p).expect("t"),
            before[i],
            "{}: all three times unchanged",
            p.display()
        );
        assert_ne!(bytes(p), before_bytes[i], "{}: metadata was written", p.display());
    }
    // The journal says no file times were set.
    let log = read_log(report.journal.as_deref().expect("j")).expect("log");
    assert!(log.entries.iter().all(|e| e.entry.times_new.is_none()));
}

#[test]
fn file_times_off_makes_a_file_times_only_row_unsupported() {
    let (dir, journal) = scratch_pair("times-off-unsupported");
    let zone = bangkok();
    let files = write_files(&dir, &["bmp", "mkv"]);
    let before: Vec<FileTimes> = files.iter().map(|p| FileTimes::read(p).expect("t")).collect();
    let mut popts = retime_core::pipeline::PipelineOptions::new(zone.clone());
    popts.exiftool = Some(exiftool_exe());
    popts.set_file_times = false;
    let mut plan = retime_core::pipeline::plan_folder(&dir, &popts, &JobControl::new()).expect("plan");
    plan.select_all();
    assert!(plan
        .rows
        .iter()
        .all(|r| r.status == RowStatus::Unsupported && !r.selectable));
    let mut opts = apply_opts(&journal, &zone);
    opts.set_file_times = false;
    let report = apply(&plan, &opts, &JobControl::new()).expect("apply");
    assert!(report.outcomes.is_empty());
    for (i, p) in files.iter().enumerate() {
        let t = FileTimes::read(p).expect("t");
        assert_eq!((t.created, t.modified), (before[i].created, before[i].modified));
    }
}

// ---------------------------------------------------------------------------------------------
// Failed writes leave the original byte-identical

#[test]
fn a_damaged_atom_tree_is_refused_and_stays_byte_identical() {
    let (dir, journal) = scratch_pair("damaged");
    let zone = bangkok();
    let good = fixture_bytes("mp4");
    let cut = retime_fixtures::isobmff::truncated(good.clone(), good.len() - 20);
    let p = retime_fixtures::write(&dir, "VID_20250105_220723.mp4", &cut).expect("write");
    let before = bytes(&p);
    let times = FileTimes::read(&p).expect("t");
    let mut plan = plan_all(&dir, &zone);
    plan.rows[0].selected = true;
    plan.rows[0].selectable = true;
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    match &report.outcomes[0].outcome {
        Outcome::Failed(reason) => assert!(reason.contains("damaged"), "{reason}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(bytes(&p), before);
    let t = FileTimes::read(&p).expect("t");
    assert_eq!(
        (t.created, t.modified),
        (times.created, times.modified),
        "file times untouched"
    );
    assert!(leftovers(&dir).is_empty());
}

#[test]
fn an_exiftool_failure_leaves_the_original_byte_identical_and_counts_as_failed() {
    let (dir, journal) = scratch_pair("exiftool-fails");
    let zone = bangkok();
    // A JPEG name holding bytes ExifTool cannot write.
    let p = retime_fixtures::write(&dir, "IMG_20250105_220723.jpg", b"not a jpeg at all").expect("w");
    let before = bytes(&p);
    let mut plan = plan_all(&dir, &zone);
    assert_eq!(plan.rows[0].engine, Engine::ExifTool);
    plan.rows[0].selected = true;
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.failed(), 1);
    assert_eq!(
        report.written(),
        0,
        "a file the tool did not change is never counted (SAF-3)"
    );
    assert_eq!(bytes(&p), before);
    assert!(leftovers(&dir).is_empty());
    let log = read_log(report.journal.as_deref().expect("j")).expect("log");
    assert_eq!(log.entries[0].status, EntryStatus::Failed);
}

#[test]
fn nothing_written_is_a_failure_not_a_success() {
    let mut s = exiftool::Session::start(&exiftool_exe()).expect("session");
    let (dir, _) = scratch_pair("nothing-written");
    let src = retime_fixtures::write(&dir, "a.jpg", &fixture_bytes("jpg")).expect("w");
    let dst = dir.join("b.jpg");
    // No edits: ExifTool only copies the file and says so.
    let e = exiftool::write_copy(&mut s, &src, &dst, &[]).expect_err("no edit is a failure");
    assert!(e.to_string().contains("wrote nothing"), "{e}");
    let _ = s.close();
}

#[test]
fn a_locked_file_fails_with_the_system_reason_and_the_run_goes_on() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dir, journal) = scratch_pair("locked");
    let zone = bangkok();
    let files = write_files(&dir, &["jpg", "mp4", "flac"]);
    let plan = plan_all(&dir, &zone);
    let before: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    // Share mode 0: nobody else may open the movie.
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&files[1])
        .expect("lock");
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    drop(lock);
    let o = report
        .outcomes
        .iter()
        .find(|o| o.path == files[1])
        .expect("movie");
    match &o.outcome {
        Outcome::Failed(r) => assert!(
            r.contains("os error 32") || r.contains("used by another process"),
            "{r}"
        ),
        other => panic!("{other:?}"),
    }
    assert_eq!(bytes(&files[1]), before[1]);
    assert_eq!(report.written(), 2, "the run continued with the next files");
}

#[test]
fn a_missing_file_fails_and_the_run_goes_on() {
    let (dir, journal) = scratch_pair("missing");
    let zone = bangkok();
    let files = write_files(&dir, &["mp4", "mp3"]);
    let plan = plan_all(&dir, &zone);
    std::fs::remove_file(&files[0]).expect("remove");
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert!(matches!(&report.outcomes[0].outcome, Outcome::Failed(r) if r.contains("missing")));
    assert_eq!(report.outcomes[1].outcome, Outcome::Written);
}

#[test]
fn read_only_files_are_written_and_stay_read_only() {
    let (dir, journal) = scratch_pair("read-only");
    let zone = bangkok();
    let files = write_files(&dir, &["jpg", "mp4", "mp3", "bmp"]);
    for p in &files {
        set_read_only(p, true);
    }
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 4, "{:?}", report.outcomes);
    for (n, p) in files.iter().enumerate() {
        assert!(
            std::fs::metadata(p).expect("m").permissions().readonly(),
            "{}",
            p.display()
        );
        assert_eq!(
            FileTimes::read(p).expect("t"),
            FileTimes::all(bangkok_unix(u32::try_from(n).expect("n")))
        );
    }
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(undo.restored, 4, "{:?}", undo.failed);
    for p in &files {
        assert!(std::fs::metadata(p).expect("m").permissions().readonly());
        set_read_only(p, false);
    }
}

// ---------------------------------------------------------------------------------------------
// Dry run, backup, undo safety

#[test]
fn a_dry_run_reports_the_same_rows_and_writes_nothing() {
    let (dir, journal) = scratch_pair("dry-run");
    let zone = bangkok();
    let files = write_files(&dir, &["jpg", "png", "gif", "mp4", "mov", "mp3", "wav", "bmp"]);
    let plan = plan_all(&dir, &zone);
    let before: Vec<(Vec<u8>, FileTimes)> = files
        .iter()
        .map(|p| (bytes(p), FileTimes::read(p).expect("t")))
        .collect();
    let mut opts = apply_opts(&journal, &zone);
    opts.dry_run = true;
    let dry = apply(&plan, &opts, &JobControl::new()).expect("dry");
    assert!(dry.dry_run && dry.journal.is_none());
    assert_eq!(dry.written(), 8);
    for (i, p) in files.iter().enumerate() {
        let t = FileTimes::read(p).expect("t");
        assert_eq!(bytes(p), before[i].0);
        assert_eq!(
            (t.created, t.modified),
            (before[i].1.created, before[i].1.modified)
        );
    }
    assert!(
        list_runs(&journal).expect("runs").is_empty(),
        "a dry run writes no journal"
    );
    // The real run produces the same rows with the same engines and the same field names.
    let real = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("real");
    assert_eq!(dry.outcomes.len(), real.outcomes.len());
    for (d, r) in dry.outcomes.iter().zip(&real.outcomes) {
        assert_eq!(
            (d.index, &d.path, d.engine, &d.outcome),
            (r.index, &r.path, r.engine, &r.outcome)
        );
        let names =
            |o: &retime_core::apply::FileOutcome| o.fields.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
        assert_eq!(names(d), names(r));
        let news =
            |o: &retime_core::apply::FileOutcome| o.fields.iter().map(|f| f.2.clone()).collect::<Vec<_>>();
        assert_eq!(news(d), news(r));
    }
    let dry_report = Report::from_run(&plan, &dry, &zone);
    assert_eq!(dry_report.updated_line(), "Would update 8 of 8");
    assert!(dry_report.rows.iter().all(|r| r.status == "WouldWrite"));
}

#[test]
fn the_backup_option_copies_the_original_and_undo_restores_from_it() {
    let (dir, journal) = scratch_pair("backup");
    let zone = bangkok();
    let files = write_files(&dir, &["jpg", "mp4", "flac"]);
    let plan = plan_all(&dir, &zone);
    let before: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let mut opts = apply_opts(&journal, &zone);
    opts.backup_original = true;
    let report = apply(&plan, &opts, &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 3);
    for (i, p) in files.iter().enumerate() {
        let b = backup_path(p);
        assert!(b
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.contains("_original.")));
        assert_eq!(bytes(&b), before[i], "{}", b.display());
    }
    let log = read_log(report.journal.as_deref().expect("j")).expect("log");
    assert!(log.entries.iter().all(|e| e.entry.backup.is_some()));
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(undo.restored, 3);
    for (i, p) in files.iter().enumerate() {
        assert_eq!(bytes(p), before[i], "restored byte for byte from the copy");
    }
}

#[test]
fn the_backup_option_is_off_by_default() {
    let o = ApplyOptions::new(bangkok());
    assert!(!o.backup_original && o.set_file_times && !o.dry_run);
}

#[test]
fn undo_refuses_a_file_that_changed_since_the_run() {
    let (dir, journal) = scratch_pair("changed-since");
    let zone = bangkok();
    let files = write_files(&dir, &["mp4", "jpg"]);
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    // Someone else stamps the movie with another date after the run.
    let other = qt::Target {
        unix: 1_700_000_000,
        wall: retime_core::time::utc_wall(1_700_000_000).expect("w"),
        offset_seconds: 0,
    };
    let patch = qt::plan_patch(&files[0], &other).expect("plan");
    qt::write_patch(&files[0], &patch).expect("foreign write");
    let foreign = bytes(&files[0]);
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(undo.restored, 1, "the image is restored");
    assert_eq!(undo.failed.len(), 1);
    assert!(
        undo.failed[0].1.contains("changed since the run"),
        "{}",
        undo.failed[0].1
    );
    assert_eq!(bytes(&files[0]), foreign, "the foreign edit is kept");
}

#[test]
fn undo_twice_is_harmless() {
    let (dir, journal) = scratch_pair("undo-twice");
    let zone = bangkok();
    let files = write_files(&dir, &["png", "m4v"]);
    let plan = plan_all(&dir, &zone);
    let before: Vec<Vec<u8>> = files.iter().map(|p| bytes(p)).collect();
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    let first = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(first.restored, 2);
    let second = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!((second.restored, second.skipped), (0, 2));
    assert_eq!(bytes(&files[1]), before[1]);
}

// ---------------------------------------------------------------------------------------------
// Names, zones, QuickTime details

#[test]
fn vietnamese_names_and_long_paths_are_written_and_undone() {
    let (dir, journal) = scratch_pair("unicode-long");
    let zone = bangkok();
    let mut deep = dir.clone();
    while deep.as_os_str().len() < 270 {
        deep = deep.join("thư mục ảnh rất dài");
    }
    std::fs::create_dir_all(&deep).expect("deep");
    let nfc = retime_fixtures::write(&deep, "Ảnh IMG_20250105_220701.jpg", &fixture_bytes("jpg")).expect("w");
    let nfd_name = "A\u{0309}nh VID_20250105_220702.mp4";
    let nfd = retime_fixtures::write(&deep, nfd_name, &fixture_bytes("mp4")).expect("w");
    assert!(nfc.as_os_str().len() > 260);
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 2, "{:?}", report.outcomes);
    assert_eq!(read_instant(&nfc, &zone), Some(bangkok_unix(1)));
    assert_eq!(read_instant(&nfd, &zone), Some(bangkok_unix(2)));
    let undo = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(undo.restored, 2, "{:?}", undo.failed);
}

#[test]
fn quicktime_atoms_get_the_utc_instant_of_the_chosen_zone() {
    // 22:07:23 in three zones is three different UTC instants (RTM-D29).
    for (zone, utc_hour) in [("Asia/Bangkok", 15), ("America/New_York", 3), ("UTC", 22)] {
        let (dir, journal) = scratch_pair(&format!("qt-zone-{}", zone.replace('/', "-")));
        let z = retime_core::time::Zone::named(zone).expect("zone");
        let p = retime_fixtures::write(&dir, "VID_20250105_220723.mp4", &fixture_bytes("mp4")).expect("w");
        let plan = plan_all(&dir, &z);
        let report = apply(&plan, &apply_opts(&journal, &z), &JobControl::new()).expect("apply");
        assert_eq!(report.written(), 1);
        let day = if utc_hour == 3 { 6 } else { 5 };
        let want = retime_fixtures::util::unix_utc(2025, 1, day, utc_hour, 7, 23);
        let s = qt::scan(&p).expect("scan");
        assert_eq!(qt::to_unix(s.fields[0].creation), want, "{zone}");
    }
}

#[test]
fn keys_strings_are_patched_in_the_shape_of_the_existing_one() {
    let w = retime_core::time::wall(2025, 1, 5, 22, 7, 23).expect("w");
    let t = qt::Target {
        unix: bangkok_unix(23),
        wall: w,
        offset_seconds: 7 * 3600,
    };
    let cases = [
        ("2020-02-03T04:05:06+0900", Some("2025-01-05T22:07:23+0700")),
        ("2020-02-03T04:05:06+09:00", Some("2025-01-05T22:07:23+07:00")),
        ("2020-02-03T04:05:06+09", Some("2025-01-05T22:07:23+07")),
        ("2020-02-03T04:05:06Z", Some("2025-01-05T15:07:23Z")),
        ("2020-02-03T04:05:06.123Z", Some("2025-01-05T15:07:23.000Z")),
        ("2020-02-03T04:05:06", Some("2025-01-05T22:07:23")),
        ("2020-02-03T04:05:06-0300", Some("2025-01-05T22:07:23+0700")),
        ("Feb 3 2020", None),
        ("2020-02-03 04:05:06+0900", None),
    ];
    for (old, want) in cases {
        assert_eq!(qt::shape_matched_string(old, &t).as_deref(), want, "{old}");
    }
}

#[test]
fn a_keys_string_of_unknown_shape_stays_and_the_row_gets_a_warning() {
    let (dir, journal) = scratch_pair("keys-unknown");
    let zone = bangkok();
    let bytes_in = retime_fixtures::isobmff::mp4(&retime_fixtures::Mp4Opts {
        brand: *b"qt  ",
        keys_creation_date: Some("sometime in 2020".into()),
        ..retime_fixtures::Mp4Opts::default()
    });
    let p = retime_fixtures::write(&dir, "VID_20250105_220723.mov", &bytes_in).expect("w");
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    let o = &report.outcomes[0];
    assert_eq!(o.outcome, Outcome::Written);
    assert!(
        o.warnings.iter().any(|w| w.contains("unknown shape")),
        "{:?}",
        o.warnings
    );
    let s = qt::scan(&p).expect("scan");
    assert_eq!(s.keys.expect("keys").text, "sometime in 2020");
    assert!(s
        .fields
        .iter()
        .all(|f| qt::to_unix(f.creation) == bangkok_unix(23)));
}

#[test]
fn a_file_written_once_never_reappears_as_ready() {
    let (dir, journal) = scratch_pair("replan");
    let zone = bangkok();
    write_files(
        &dir,
        &[
            "jpg", "png", "gif", "webp", "tiff", "mp4", "mov", "mp3", "flac", "ogg", "wav", "m4a",
        ],
    );
    let plan = plan_all(&dir, &zone);
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.written(), 12);
    let again = plan_all(&dir, &zone);
    for r in &again.rows {
        assert_eq!(
            r.status,
            RowStatus::Unchanged,
            "{}: {:?} {:?}",
            r.file.name,
            r.current,
            r.name_date
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Formats measured as file times only

#[test]
fn webm_mpg_and_mpeg_cannot_be_written_by_exiftool() {
    let (dir, _) = scratch_pair("unwritable");
    let mut s = exiftool::Session::start(&exiftool_exe()).expect("session");
    for ext in ["webm", "mpg", "mpeg", "mkv", "avi", "bmp"] {
        let src = retime_fixtures::write(&dir, &format!("a.{ext}"), &fixture_bytes(ext)).expect("w");
        let dst = dir.join(format!("b.{ext}"));
        let edits = vec![
            (
                "QuickTime:CreateDate".to_string(),
                Some("2025:01:05 15:07:23".to_string()),
            ),
            (
                "EXIF:DateTimeOriginal".to_string(),
                Some("2025:01:05 22:07:23".to_string()),
            ),
        ];
        let e = exiftool::write_copy(&mut s, &src, &dst, &edits).expect_err(ext);
        assert!(!dst.exists(), "{ext}");
        let text = e.to_string();
        assert!(text.contains("write failed"), "{ext}: {text}");
    }
    let _ = s.close();
}

// ---------------------------------------------------------------------------------------------
// Report and CSV

#[test]
fn the_report_and_csv_follow_rpt_1_to_rpt_3() {
    let (dir, journal) = scratch_pair("report");
    let zone = bangkok();
    write_files(&dir, &["jpg", "mp4"]);
    retime_fixtures::write(&dir, "holiday, beach.jpg", &fixture_bytes("jpg")).expect("w");
    retime_fixtures::write(&dir, "20250230_120000.jpg", &fixture_bytes("jpg")).expect("w");
    retime_fixtures::write(&dir, "VID_20250105_220759.mp4", &fixture_bytes("mp4")).expect("w");
    let plan = plan_all(&dir, &zone);
    std::fs::remove_file(dir.join("VID_20250105_220759.mp4")).expect("make one fail");
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    let r = Report::from_run(&plan, &report, &zone);
    assert_eq!(r.counters.total, 5);
    assert_eq!(r.counters.no_match, 2);
    assert_eq!((r.counters.no_pattern, r.counters.invalid_date), (1, 1));
    assert_eq!(r.counters.written, 2);
    assert_eq!(r.counters.failed, 1);
    assert_eq!(r.updated_line(), "Updated 2 of 3");
    assert!(r
        .parse_hint()
        .is_some_and(|h| h.starts_with("2 files did not parse")));
    assert_eq!(r.failures().len(), 1);
    let csv = r.to_csv();
    assert_eq!(&csv[..3], &[0xEF, 0xBB, 0xBF], "UTF-8 byte order mark");
    let text = String::from_utf8(csv[3..].to_vec()).expect("utf8");
    let mut lines = text.split("\r\n");
    assert_eq!(lines.next(), Some(CSV_HEADER.join(",").as_str()));
    let jpg = text
        .lines()
        .find(|l| l.contains("IMG_20250105_220700.jpg"))
        .expect("jpg row");
    assert!(
        jpg.contains(",2025-01-05 22:07:00,exact,2020-02-03 04:05:06,2025-01-05 22:07:00,exiftool,Written,"),
        "{jpg}"
    );
    assert!(
        text.contains("\"holiday, beach.jpg\"") || text.lines().any(|l| l.contains("holiday, beach.jpg\",")),
        "a comma in a path is quoted"
    );
    assert!(text
        .lines()
        .any(|l| l.contains("20250230_120000.jpg") && l.contains("NoMatch") && l.contains("InvalidDate")));
    let path = dir.join("..").join("report-out.csv");
    r.write_csv(&path).expect("write csv");
    assert_eq!(std::fs::read(&path).expect("read"), r.to_csv());
}

#[test]
fn scan_errors_are_rows_of_the_report() {
    let zone = bangkok();
    let mut plan = retime_core::plan::Plan {
        rows: vec![],
        scan_errors: vec![retime_core::scan::ScanError {
            path: PathBuf::from("C:\\x\\System Volume Information"),
            kind: retime_core::scan::ScanErrorKind::AccessDenied,
            message: "Access is denied. (os error 5)".into(),
        }],
        zone_name: "Asia/Bangkok".into(),
    };
    plan.select_all();
    let r = Report::from_plan(&plan, &zone);
    assert_eq!(r.counters.scan_errors, 1);
    let text = String::from_utf8(r.to_csv()[3..].to_vec()).expect("utf8");
    assert!(
        text.contains("ScanError,,AccessDenied: Access is denied. (os error 5)"),
        "{text}"
    );
}

// ---------------------------------------------------------------------------------------------
// HEIF retry (RTM-D40)

#[test]
fn the_encoder_made_heic_is_written_16_times_out_of_16() {
    let (dir, journal) = scratch_pair("heic-16");
    let zone = bangkok();
    let src = std::fs::read(real_fixture("photo.heic")).expect("heic");
    for n in 0..16 {
        retime_fixtures::write(&dir, &format!("IMG_20250105_2207{n:02}.heic"), &src).expect("w");
    }
    let plan = plan_all(&dir, &zone);
    let retries = Arc::new(Mutex::new(Vec::new()));
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    for o in &report.outcomes {
        retries.lock().expect("lock").push(o.retries);
        assert_eq!(
            o.outcome,
            Outcome::Written,
            "{}: {:?}",
            o.path.display(),
            o.outcome
        );
    }
    assert_eq!(report.written(), 16);
    // The retry count is in the journal and the report row.
    let log = read_log(report.journal.as_deref().expect("j")).expect("log");
    let journal_retries: Vec<u32> = log.entries.iter().map(|e| e.retries).collect();
    assert_eq!(journal_retries, *retries.lock().expect("lock"));
    let r = Report::from_run(&plan, &report, &zone);
    for (row, o) in r.rows.iter().zip(&report.outcomes) {
        assert_eq!(row.retries, o.retries);
    }
    // The image data is unchanged in every file.
    let orig = real_fixture("photo.heic");
    for o in &report.outcomes {
        assert!(heif::same_image_items(&orig, &o.path).expect("items"));
    }
    eprintln!("retries per file: {:?}", retries.lock().expect("lock"));
}

#[test]
fn a_changed_image_item_is_detected() {
    let (dir, _) = scratch_pair("heif-items");
    let orig = real_fixture("photo.heic");
    let mut b = std::fs::read(&orig).expect("heic");
    let items = heif::item_payloads(&orig).expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(
        items.values().next().map(Vec::len),
        Some(2865),
        "the one HEVC item of the fixture"
    );
    let last = b.len() - 1;
    b[last] ^= 0xff;
    let changed = retime_fixtures::write(&dir, "changed.heic", &b).expect("w");
    assert!(!heif::same_image_items(&orig, &changed).expect("items"));
    assert!(heif::same_image_items(&orig, &orig).expect("items"));
}
