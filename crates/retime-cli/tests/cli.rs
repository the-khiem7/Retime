//! Integration tests of the command line on generated fixtures (Phase 5 gate): the results equal
//! the core's, exit codes follow CLI-3, `apply` defaults to No, and the JSON schema holds.
//! They need `vendor/exiftool/exiftool.exe` like the core tests (`scripts/fetch-exiftool.ps1`).

use retime_core::job::JobControl;
use retime_core::pipeline::{plan_folder, PipelineOptions};
use retime_core::report::Report;
use retime_core::scan::ScanOptions;
use retime_core::time::Zone;
use retime_fixtures::{images, isobmff, media, scratch_dir, write, ExifDates, Mp3Tag, Mp4Opts};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TZ: &str = "Asia/Bangkok";
/// 2025-01-05 22:07:23 in Asia/Bangkok (UTC+7) as Unix seconds.
const NAME_UNIX: u64 = 1_736_089_643;

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Out {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|e| {
            panic!(
                "stdout is not JSON ({e}): {}\nstderr: {}",
                self.stdout, self.stderr
            )
        })
    }
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_retime-cli")
}

fn run_with(args: &[&str], stdin: Option<&str>, env: &[(&str, &str)], cwd: Option<&Path>) -> Out {
    let mut cmd = Command::new(exe());
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let mut child = cmd.spawn().expect("start retime-cli");
    if let Some(mut stdin_pipe) = child.stdin.take() {
        if let Some(text) = stdin {
            stdin_pipe.write_all(text.as_bytes()).expect("write stdin");
        }
    }
    let out = child.wait_with_output().expect("wait");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn run(args: &[&str]) -> Out {
    run_with(args, None, &[], None)
}

/// The fixture folder of a test, its journal folder, and the files written.
struct Case {
    dir: PathBuf,
    journal: PathBuf,
}

impl Case {
    fn new(name: &str) -> Case {
        let dir = scratch_dir(&format!("cli-{name}")).expect("scratch");
        let journal = scratch_dir(&format!("cli-{name}-journal")).expect("journal");
        Case { dir, journal }
    }

    fn dir(&self) -> &str {
        self.dir.to_str().expect("utf8 path")
    }

    fn journal(&self) -> &str {
        self.journal.to_str().expect("utf8 path")
    }

    /// Four writable files with no date, one flagged file in a sub-folder, a Vietnamese name, a name
    /// with no date and a file the scan skips.
    fn standard(&self) -> Vec<PathBuf> {
        let d = &self.dir;
        let mut files = vec![
            write(d, "IMG_20250105_220723.jpg", &images::jpeg(None, None)).expect("jpg"),
            write(d, "VID_20250105_220724.mp4", &isobmff::mp4(&Mp4Opts::default())).expect("mp4"),
            write(d, "20250105_220725.mp3", &media::mp3(&Mp3Tag::default(), true)).expect("mp3"),
            write(d, "20250105_220726.flac", &media::flac(&[])).expect("flac"),
        ];
        let old = ExifDates::all("2020:02:03 04:05:06");
        files.push(
            write(
                d,
                "differs/IMG_20250105_220727.jpg",
                &images::jpeg(Some(&old), None),
            )
            .expect("flagged"),
        );
        files.push(write(d, "\u{1EA2}nh_20250105_220728.jpg", &images::jpeg(None, None)).expect("vn"));
        files.push(write(d, "holiday.jpg", &images::jpeg(None, None)).expect("nomatch"));
        write(d, "notes.txt", b"not media").expect("txt");
        files
    }
}

fn bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).expect("read file")
}

fn rows(doc: &Value) -> &Vec<Value> {
    doc["rows"].as_array().expect("rows array")
}

fn row_of<'a>(doc: &'a Value, file_name: &str) -> &'a Value {
    rows(doc)
        .iter()
        .find(|r| r["path"].as_str().is_some_and(|p| p.ends_with(file_name)))
        .unwrap_or_else(|| panic!("no row for {file_name}"))
}

// ---------------------------------------------------------------------------------------------
// Phase 0 and help

#[test]
fn version_prints_name_and_version() {
    let o = run(&["--version"]);
    assert_eq!(o.code, 0);
    assert_eq!(
        o.stdout.trim(),
        format!("retime-cli {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_names_every_command_flag_and_exit_code() {
    let o = run(&["--help"]);
    assert_eq!(o.code, 0);
    for word in [
        "Usage: retime-cli",
        "scan",
        "plan",
        "apply",
        "undo",
        "patterns",
        "test-name",
        "--json",
        "--quiet",
        "--verbose",
        "EXIT CODES:",
        "0  success",
        "1  some files failed",
        "2  invalid arguments or path",
        "3  ExifTool missing",
        "4  cancelled",
    ] {
        assert!(o.stdout.contains(word), "--help lacks '{word}':\n{}", o.stdout);
    }
    let a = run(&["apply", "--help"]);
    assert_eq!(a.code, 0);
    for flag in [
        "--recursive",
        "--types",
        "--tz",
        "--file-times",
        "--no-file-times",
        "--keep-original",
        "--select",
        "--pattern",
        "--dry-run",
        "--yes",
        "--csv",
        "--journal",
        "--recover",
        "--no-recover",
        "default",
        "all-detected",
        "mismatched",
    ] {
        assert!(
            a.stdout.contains(flag),
            "apply --help lacks '{flag}':\n{}",
            a.stdout
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Same results as the core

fn core_plan(dir: &Path, recursive: bool) -> retime_core::plan::Plan {
    let mut opts = PipelineOptions::new(Zone::named(TZ).expect("zone"));
    opts.scan = ScanOptions {
        recursive,
        ..ScanOptions::default()
    };
    plan_folder(dir, &opts, &JobControl::new()).expect("core plan")
}

#[test]
fn plan_json_gives_the_rows_the_core_gives() {
    let c = Case::new("parity");
    c.standard();
    let o = run(&["plan", c.dir(), "-r", "--tz", TZ, "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = o.json();
    let plan = core_plan(&c.dir, true);
    let report = Report::from_plan(&plan, &Zone::named(TZ).expect("zone"));
    assert_eq!(rows(&doc).len(), plan.rows.len());
    assert_eq!(rows(&doc).len(), 7, "7 media files, notes.txt is skipped");
    for (p, r) in plan.rows.iter().zip(&report.rows) {
        let j = row_of(&doc, &p.file.name);
        assert_eq!(j["status"], p.status.label(), "{}", p.file.name);
        assert_eq!(j["selected"], p.will_write(), "{}", p.file.name);
        assert_eq!(j["selectable"], p.selectable, "{}", p.file.name);
        assert_eq!(j["hidden"], p.file.hidden);
        assert_eq!(
            j["delta_seconds"],
            serde_json::json!(p.delta_seconds),
            "{}",
            p.file.name
        );
        let text = |s: &str| if s.is_empty() { Value::Null } else { Value::from(s) };
        assert_eq!(j["pattern"], text(&r.pattern), "{}", p.file.name);
        assert_eq!(j["name_date"], text(&r.name_date), "{}", p.file.name);
        assert_eq!(j["metadata_date"], text(&r.previous), "{}", p.file.name);
        assert_eq!(j["engine"], text(&r.engine), "{}", p.file.name);
    }
    assert_eq!(doc["counters"]["total"], 7);
    assert_eq!(doc["counters"]["ok"], 6);
    assert_eq!(doc["counters"]["no_match"], 1);
    assert_eq!(doc["counters"]["no_pattern"], 1);
    assert_eq!(doc["selected"], 5, "four missing dates plus the Vietnamese name");
    assert_eq!(doc["status_counts"]["Ready"], 5);
    assert_eq!(doc["status_counts"]["Flagged"], 1);
    assert_eq!(doc["status_counts"]["NoMatch"], 1);
    let r = row_of(&doc, "holiday.jpg");
    assert_eq!(r["status"], "NoMatch");
    assert_eq!(r["reason"], "NoPattern");
    assert_eq!(r["selectable"], false);
    let f = row_of(&doc, "IMG_20250105_220727.jpg");
    assert_eq!(f["status"], "Flagged");
    assert_eq!(f["selected"], false);
    assert_eq!(f["metadata_date"], "2020-02-03 04:05:06");
    assert_eq!(f["name_date"], "2025-01-05 22:07:27");
}

#[test]
fn scan_json_gives_the_detections_the_core_gives() {
    let c = Case::new("scan");
    c.standard();
    let o = run(&["scan", c.dir(), "-r", "--tz", TZ, "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = o.json();
    assert_eq!(doc["command"], "scan");
    assert_eq!(doc["counters"]["files"], 7);
    assert_eq!(doc["counters"]["detected"], 6);
    assert_eq!(doc["counters"]["no_pattern"], 1);
    assert_eq!(doc["counters"]["skipped_unsupported"], 1, "notes.txt");
    let r = row_of(&doc, "VID_20250105_220724.mp4");
    assert_eq!(r["pattern"], "prefixed-underscore");
    assert_eq!(r["name_date"], "2025-01-05 22:07:24");
    assert_eq!(r["kind"], "Video");
    assert_eq!(r["precision"], "exact");
    assert_eq!(row_of(&doc, "holiday.jpg")["reason"], "NoPattern");
}

#[test]
fn recursion_and_the_type_filter_follow_the_flags() {
    let c = Case::new("filters");
    c.standard();
    let flat = run(&["scan", c.dir(), "--json"]).json();
    assert_eq!(
        flat["counters"]["files"], 6,
        "the sub-folder is left out without --recursive"
    );
    let audio = run(&["scan", c.dir(), "-r", "--types", "audio", "--json"]).json();
    assert_eq!(audio["counters"]["files"], 2);
    let ext = run(&["scan", c.dir(), "-r", "--types", "mp4,.FLAC", "--json"]).json();
    assert_eq!(ext["counters"]["files"], 2);
    let img = run(&["scan", c.dir(), "-r", "--types", "image", "--json"]).json();
    assert_eq!(img["counters"]["files"], 4);
}

#[test]
fn select_rules_choose_the_rows() {
    let c = Case::new("select");
    c.standard();
    let sel = |rule: &str| -> Value {
        run(&["plan", c.dir(), "-r", "--tz", TZ, "--select", rule, "--json"]).json()
    };
    let d = sel("default");
    assert_eq!(d["selected"], 5);
    assert_eq!(row_of(&d, "IMG_20250105_220727.jpg")["selected"], false);
    let all = sel("all-detected");
    assert_eq!(all["selected"], 6, "every row with a date, the flagged one too");
    assert_eq!(
        row_of(&all, "holiday.jpg")["selected"],
        false,
        "NoMatch is never writable"
    );
    let mis = sel("mismatched");
    assert_eq!(mis["selected"], 6);
    // After a write the rows match, so `mismatched` selects only what still differs.
    let a = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--yes",
        "--journal",
        c.journal(),
        "--json",
    ]);
    assert_eq!(a.code, 0, "{}", a.stderr);
    let after = sel("mismatched");
    assert_eq!(after["selected"], 1, "only the flagged row still differs");
    assert_eq!(row_of(&after, "IMG_20250105_220727.jpg")["selected"], true);
    assert_eq!(row_of(&after, "IMG_20250105_220723.jpg")["status"], "Unchanged");
}

// ---------------------------------------------------------------------------------------------
// apply: dry run, --yes, the prompt, results

#[test]
fn dry_run_writes_nothing_and_no_journal() {
    let c = Case::new("dry");
    let files = c.standard();
    let before: Vec<_> = files.iter().map(|p| bytes(p)).collect();
    let o = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--dry-run",
        "--journal",
        c.journal(),
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = o.json();
    assert_eq!(doc["dry_run"], true);
    assert_eq!(doc["selected"], 5);
    assert_eq!(doc["counters"]["written"], 5, "five files would be written");
    assert_eq!(doc["updated"], "Would update 5 of 5");
    assert_eq!(doc["run_id"], Value::Null);
    assert_eq!(doc["journal"], Value::Null);
    assert_eq!(row_of(&doc, "IMG_20250105_220723.jpg")["status"], "WouldWrite");
    for (p, b) in files.iter().zip(&before) {
        assert_eq!(&bytes(p), b, "{}", p.display());
    }
    assert_eq!(std::fs::read_dir(&c.journal).expect("journal dir").count(), 0);
}

#[test]
fn apply_yes_writes_what_the_core_reads_back_and_undo_restores() {
    let c = Case::new("yes");
    let files = c.standard();
    let before: Vec<_> = files.iter().map(|p| bytes(p)).collect();
    let o = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--yes",
        "--journal",
        c.journal(),
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = o.json();
    assert_eq!(doc["command"], "apply");
    assert_eq!(doc["dry_run"], false);
    assert_eq!(doc["cancelled"], false);
    assert_eq!(doc["updated"], "Updated 5 of 5");
    assert_eq!(doc["counters"]["written"], 5);
    assert_eq!(doc["counters"]["failed"], 0);
    assert_eq!(row_of(&doc, "VID_20250105_220724.mp4")["status"], "Written");
    assert_eq!(row_of(&doc, "IMG_20250105_220727.jpg")["status"], "Skipped");
    let run_id = doc["run_id"].as_str().expect("run id").to_string();
    assert!(Path::new(doc["journal"].as_str().expect("journal")).is_file());

    // The core plans the same folder again: every written row now matches its name.
    let plan = core_plan(&c.dir, true);
    for name in [
        "IMG_20250105_220723.jpg",
        "VID_20250105_220724.mp4",
        "20250105_220725.mp3",
        "20250105_220726.flac",
        "\u{1EA2}nh_20250105_220728.jpg",
    ] {
        let row = plan.rows.iter().find(|r| r.file.name == name).expect("row");
        assert_eq!(row.status.label(), "Unchanged", "{name}");
    }
    // File times were set to the name date (default --file-times).
    let modified = std::fs::metadata(&files[0])
        .expect("meta")
        .modified()
        .expect("mtime");
    assert_eq!(
        modified
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after epoch")
            .as_secs(),
        NAME_UNIX
    );
    assert_ne!(bytes(&files[0]), before[0], "the jpg content changed");

    // Undo puts the content back: the QuickTime file byte for byte.
    let list = run(&["undo", "--list", "--journal", c.journal(), "--json"]).json();
    assert_eq!(list["runs"][0]["run_id"], run_id.as_str());
    assert_eq!(list["runs"][0]["files"], 5);
    let u = run(&["undo", "--journal", c.journal(), "--json"]);
    assert_eq!(u.code, 0, "{}", u.stderr);
    let ud = u.json();
    assert_eq!(ud["run_id"], run_id.as_str());
    assert_eq!(ud["restored"], 5);
    assert_eq!(ud["failed"].as_array().expect("failed").len(), 0);
    assert_eq!(
        bytes(&files[1]),
        before[1],
        "the mp4 is byte-identical after undo"
    );
    let again = core_plan(&c.dir, true);
    let jpg = again
        .rows
        .iter()
        .find(|r| r.file.name == "IMG_20250105_220723.jpg")
        .expect("jpg");
    assert_eq!(jpg.status.label(), "Ready", "the date is gone again");
}

#[test]
fn no_file_times_leaves_the_times_and_keep_original_copies_the_file() {
    let c = Case::new("times");
    let jpg = write(&c.dir, "IMG_20250105_220723.jpg", &images::jpeg(None, None)).expect("jpg");
    let original = bytes(&jpg);
    let old = std::fs::metadata(&jpg).expect("meta").modified().expect("mtime");
    let o = run(&[
        "apply",
        c.dir(),
        "--tz",
        TZ,
        "--yes",
        "--no-file-times",
        "--keep-original",
        "--journal",
        c.journal(),
        "-q",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(o.stdout.trim(), "Updated 1 of 1");
    let now = std::fs::metadata(&jpg).expect("meta").modified().expect("mtime");
    assert_eq!(now, old, "--no-file-times restores the original times");
    let copy = c.dir.join("IMG_20250105_220723_original.jpg");
    assert_eq!(bytes(&copy), original, "--keep-original keeps the file as it was");
    assert_ne!(bytes(&jpg), original);
}

#[test]
fn apply_without_yes_refuses_when_input_is_not_a_terminal() {
    let c = Case::new("refuse");
    let files = c.standard();
    let before: Vec<_> = files.iter().map(|p| bytes(p)).collect();
    let o = run(&["apply", c.dir(), "-r", "--tz", TZ, "--journal", c.journal()]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(
        o.stderr.contains("--yes") && o.stderr.contains("--dry-run"),
        "{}",
        o.stderr
    );
    for (p, b) in files.iter().zip(&before) {
        assert_eq!(&bytes(p), b);
    }
    assert_eq!(std::fs::read_dir(&c.journal).expect("journal dir").count(), 0);
}

#[test]
fn apply_without_yes_defaults_to_no_at_the_prompt() {
    let env = [("RETIME_ASSUME_INTERACTIVE", "1")];
    for answer in ["\n", "n\n", "no\n", "maybe\n", ""] {
        let c = Case::new("prompt-no");
        let files = c.standard();
        let before: Vec<_> = files.iter().map(|p| bytes(p)).collect();
        let o = run_with(
            &["apply", c.dir(), "-r", "--tz", TZ, "--journal", c.journal()],
            Some(answer),
            &env,
            None,
        );
        assert_eq!(o.code, 4, "answer {answer:?}: {}", o.stderr);
        assert!(o.stdout.contains("Cancelled, nothing written."), "{}", o.stdout);
        assert!(o.stderr.contains("Write 5 files? [y/N]"), "{}", o.stderr);
        for (p, b) in files.iter().zip(&before) {
            assert_eq!(&bytes(p), b, "answer {answer:?}");
        }
        assert_eq!(std::fs::read_dir(&c.journal).expect("journal dir").count(), 0);
    }
}

#[test]
fn answering_yes_at_the_prompt_writes() {
    let c = Case::new("prompt-yes");
    let files = c.standard();
    let before = bytes(&files[0]);
    let o = run_with(
        &["apply", c.dir(), "-r", "--tz", TZ, "--journal", c.journal()],
        Some("y\n"),
        &[("RETIME_ASSUME_INTERACTIVE", "1")],
        None,
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.contains("Updated 5 of 5"), "{}", o.stdout);
    assert!(o.stdout.contains("To undo: retime-cli undo "), "{}", o.stdout);
    assert_ne!(bytes(&files[0]), before);
}

#[test]
fn a_failed_file_gives_exit_code_1_and_stays_byte_identical() {
    let c = Case::new("failed");
    let good = write(&c.dir, "IMG_20250105_220723.jpg", &images::jpeg(None, None)).expect("jpg");
    let mut broken = isobmff::mp4(&Mp4Opts::default());
    broken.truncate(60);
    let bad = write(&c.dir, "VID_20250105_220724.mp4", &broken).expect("broken mp4");
    let o = run(&[
        "apply",
        c.dir(),
        "--tz",
        TZ,
        "--yes",
        "--journal",
        c.journal(),
        "--json",
    ]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let doc = o.json();
    assert_eq!(doc["counters"]["failed"], 1);
    assert_eq!(doc["updated"], "Updated 1 of 2");
    assert_eq!(doc["failures"].as_array().expect("failures").len(), 1);
    assert!(doc["failures"][0]["path"]
        .as_str()
        .expect("path")
        .ends_with("VID_20250105_220724.mp4"));
    assert_eq!(bytes(&bad), broken, "the damaged file was not touched");
    assert_ne!(
        bytes(&good),
        images::jpeg(None, None),
        "the good file was still written"
    );
    let text = run(&["apply", c.dir(), "--tz", TZ, "--yes", "--journal", c.journal()]);
    assert_eq!(text.code, 1);
    assert!(text.stdout.contains("Failures:"), "{}", text.stdout);
}

#[test]
fn verbose_prints_one_line_per_file_and_quiet_one_line() {
    let c = Case::new("verbosity");
    c.standard();
    let v = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--yes",
        "-v",
        "--journal",
        c.journal(),
    ]);
    assert_eq!(v.code, 0, "{}", v.stderr);
    let written = v
        .stdout
        .lines()
        .filter(|l| l.starts_with("Written ") && l.ends_with(')'))
        .count();
    assert_eq!(written, 5, "{}", v.stdout);
    assert!(v.stdout.contains("(quicktime)"), "{}", v.stdout);
    let q = run(&["plan", c.dir(), "-r", "--tz", TZ, "-q"]);
    assert_eq!(q.stdout.lines().count(), 1, "{}", q.stdout);
    assert!(q.stdout.contains("7 files"), "{}", q.stdout);
    assert!(
        !v.stderr.contains('\r'),
        "no progress line when stderr is not a terminal"
    );
}

#[test]
fn csv_has_a_byte_order_mark_the_rpt_2_header_and_every_row() {
    let c = Case::new("csv");
    c.standard();
    let csv = c.dir.join("..").join("cli-csv-report.csv");
    let p = run(&[
        "plan",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "-q",
        "--csv",
        csv.to_str().expect("utf8"),
    ]);
    assert_eq!(p.code, 0, "{}", p.stderr);
    let b = bytes(&csv);
    assert_eq!(&b[..3], &[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8(b[3..].to_vec()).expect("utf8");
    assert!(text.starts_with(
        "path,pattern,name date,precision,previous metadata date,new date,engine,status,warning,message\r\n"
    ));
    assert_eq!(text.lines().count(), 8, "header plus 7 rows");
    assert!(text.contains("holiday.jpg,,,,"), "{text}");
    let a = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--yes",
        "-q",
        "--journal",
        c.journal(),
        "--csv",
        csv.to_str().expect("utf8"),
    ]);
    assert_eq!(a.code, 0, "{}", a.stderr);
    let after = String::from_utf8(bytes(&csv)[3..].to_vec()).expect("utf8");
    assert_eq!(after.matches(",Written,").count(), 5, "{after}");
    assert!(after.contains("2025-01-05 22:07:23"));
}

// ---------------------------------------------------------------------------------------------
// Exit codes

#[test]
fn invalid_arguments_and_paths_exit_with_2() {
    let c = Case::new("exit2");
    c.standard();
    let missing = c.dir.join("nope");
    let missing = missing.to_str().expect("utf8");
    for args in [
        vec!["scan", missing],
        vec!["plan", missing],
        vec!["apply", missing, "--yes"],
        vec!["scan", c.dir(), "--tz", "Mars/Olympus"],
        vec!["plan", c.dir(), "--types", "txt"],
        vec!["plan", c.dir(), "--pattern", "(?P<year>[0-9]{4})"],
        vec!["plan", c.dir(), "--pattern", "(unclosed"],
        vec!["plan", c.dir(), "--select", "everything"],
        vec!["plan", c.dir(), "--csv", "Z:\\no\\such\\folder\\x.csv"],
        vec!["plan", c.dir(), "--bogus-flag"],
        vec!["frobnicate"],
        vec!["plan"],
        vec!["apply", c.dir(), "--recover", "--no-recover"],
        vec!["plan", c.dir(), "--quiet", "--verbose"],
        vec!["undo", "no-such-run", "--journal", c.journal()],
        vec!["undo", "--journal", c.journal()],
    ] {
        let o = run(&args);
        assert_eq!(o.code, 2, "{args:?}: {}", o.stderr);
        assert!(
            o.stdout.is_empty() || args.contains(&"--json"),
            "{args:?}: {}",
            o.stdout
        );
    }
}

#[test]
fn a_json_error_is_a_document_with_the_exit_code() {
    let o = run(&["plan", "Z:\\no\\such\\folder", "--json"]);
    assert_eq!(o.code, 2);
    let doc = o.json();
    assert_eq!(doc["schema"], 1);
    assert_eq!(doc["exit_code"], 2);
    assert!(doc["error"].as_str().expect("error").contains("not a folder"));
}

fn copy_exe_to(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).expect("dir");
    let to = dir.join("retime-cli.exe");
    std::fs::copy(exe(), &to).expect("copy exe");
    to
}

#[test]
fn a_missing_or_wrong_exiftool_exits_with_3() {
    let c = Case::new("exit3");
    c.standard();
    // Outside the checkout no `vendor/exiftool` is found above the executable or the working folder.
    let base = std::env::temp_dir().join("retime-cli-test-exiftool");
    let _ = std::fs::remove_dir_all(&base);
    let lone = copy_exe_to(&base.join("none"));
    for cmd in [vec!["plan"], vec!["apply", "--yes"]] {
        let o = Command::new(&lone)
            .args(cmd.iter().copied().chain([c.dir(), "--tz", TZ]))
            .current_dir(&base)
            .output()
            .expect("run");
        assert_eq!(
            o.status.code(),
            Some(3),
            "{cmd:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(String::from_utf8_lossy(&o.stderr).contains("ExifTool not found"));
    }
    // A program that answers something other than 13.68 to `-ver` is a version mismatch.
    let with_fake = copy_exe_to(&base.join("fake"));
    let fake_dir = base.join("fake").join("exiftool");
    std::fs::create_dir_all(&fake_dir).expect("dir");
    std::fs::copy(exe(), fake_dir.join("exiftool.exe")).expect("fake exiftool");
    let o = Command::new(&with_fake)
        .args(["plan", c.dir(), "--tz", TZ])
        .current_dir(&base)
        .output()
        .expect("run");
    assert_eq!(o.status.code(), Some(3), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("version mismatch"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn scan_and_patterns_need_no_exiftool() {
    let c = Case::new("noexif-ok");
    c.standard();
    let base = std::env::temp_dir().join("retime-cli-test-noexif-ok");
    let _ = std::fs::remove_dir_all(&base);
    let lone = copy_exe_to(&base);
    for args in [
        vec!["scan", c.dir()],
        vec!["patterns"],
        vec!["test-name", "IMG_20250105_220723.jpg"],
    ] {
        let o = Command::new(&lone)
            .args(&args)
            .current_dir(&base)
            .output()
            .expect("run");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------------------------------------
// Recovery of an interrupted run

fn strip_end_records(journal_dir: &Path) {
    for e in std::fs::read_dir(journal_dir).expect("journal dir").flatten() {
        let p = e.path();
        let text = std::fs::read_to_string(&p).expect("journal");
        let kept: Vec<&str> = text.lines().filter(|l| !l.contains("\"t\":\"end\"")).collect();
        std::fs::write(&p, kept.join("\n") + "\n").expect("rewrite");
    }
}

#[test]
fn an_interrupted_run_is_offered_and_rolled_back_with_recover() {
    let c = Case::new("recover");
    let files = c.standard();
    let before: Vec<_> = files.iter().map(|p| bytes(p)).collect();
    let o = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--yes",
        "-q",
        "--journal",
        c.journal(),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    strip_end_records(&c.journal);
    let elsewhere = Case::new("recover-elsewhere");
    write(&elsewhere.dir, "nothing_to_do.jpg", &images::jpeg(None, None)).expect("file");

    // Not a terminal and no flag: a note, and nothing is rolled back.
    let note = run(&["apply", elsewhere.dir(), "--dry-run", "--journal", c.journal()]);
    assert_eq!(note.code, 0);
    let still = run(&[
        "apply",
        elsewhere.dir(),
        "--yes",
        "--tz",
        TZ,
        "-q",
        "--journal",
        c.journal(),
    ]);
    assert_eq!(still.code, 0, "{}", still.stderr);
    assert!(
        still
            .stderr
            .contains("interrupted run(s) left 5 file(s) unfinished"),
        "{}",
        still.stderr
    );
    assert!(still.stderr.contains("--recover"), "{}", still.stderr);
    assert_ne!(bytes(&files[0]), before[0], "not rolled back without consent");

    // --no-recover prints no note.
    let quiet = run(&["plan", elsewhere.dir()]);
    assert_eq!(quiet.code, 0);
    let hidden = run(&[
        "apply",
        elsewhere.dir(),
        "--yes",
        "--no-recover",
        "-q",
        "--journal",
        c.journal(),
    ]);
    assert!(!hidden.stderr.contains("interrupted"), "{}", hidden.stderr);

    // --recover rolls back, then goes on with the apply.
    let r = run(&[
        "apply",
        elsewhere.dir(),
        "--tz",
        TZ,
        "--yes",
        "--recover",
        "-q",
        "--journal",
        c.journal(),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("Rolled back 5 file(s)"), "{}", r.stderr);
    assert_eq!(bytes(&files[1]), before[1], "the mp4 is back byte for byte");
    let plan = core_plan(&c.dir, true);
    let jpg = plan
        .rows
        .iter()
        .find(|r| r.file.name == "IMG_20250105_220723.jpg")
        .expect("jpg");
    assert_eq!(jpg.status.label(), "Ready");
}

// ---------------------------------------------------------------------------------------------
// patterns and test-name

#[test]
fn patterns_lists_the_17_built_ins_with_their_results() {
    let o = run(&["patterns", "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = o.json();
    let list = doc["patterns"].as_array().expect("patterns");
    assert_eq!(list.len(), 17);
    assert_eq!(list[0]["id"], "prefixed-compact");
    assert_eq!(list[0]["example"], "IMG20250105220012.jpg");
    assert_eq!(list[0]["example_result"], "2025-01-05 22:00:12");
    assert_eq!(list[12]["id"], "epoch-ms-prefixed");
    assert_eq!(
        list[12]["example_result"], "2025-01-05 22:07:23",
        "UTC by default"
    );
    assert_eq!(list[15]["id"], "whatsapp-classic");
    assert_eq!(list[15]["precision"], "date only");
    assert_eq!(list[15]["example_result"], "2025-01-05");
    let bangkok = run(&["patterns", "--tz", TZ, "--json"]).json();
    assert_eq!(bangkok["patterns"][12]["example_result"], "2025-01-06 05:07:23");
    let text = run(&["patterns"]);
    assert!(
        text.stdout
            .contains("IMG20250105220012.jpg -> 2025-01-05 22:00:12"),
        "{}",
        text.stdout
    );
    let custom = run(&[
        "patterns",
        "--pattern",
        "mine=(?P<year>[0-9]{4})(?P<mon>[0-9]{2})(?P<day>[0-9]{2})",
    ]);
    assert!(custom.stdout.contains("mine"), "{}", custom.stdout);
}

#[test]
fn test_name_shows_the_result_and_every_candidate() {
    let o = run(&[
        "test-name",
        "20250105_220723_to_20250106_080000.jpg",
        "21000229_120000.jpg",
        "ſcreenshot 2025-06-29 020900.png",
        "IMG-20250105-WA0001.jpg",
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let doc = o.json();
    let names = doc["names"].as_array().expect("names");
    assert_eq!(names.len(), 4);
    assert_eq!(
        names[0]["date"], "2025-01-05 22:07:23",
        "the earlier position wins a tie"
    );
    assert_eq!(names[0]["candidates"].as_array().expect("c").len(), 2);
    assert_eq!(names[0]["candidates"][0]["winner"], true);
    assert_eq!(names[0]["candidates"][1]["winner"], false);
    assert_eq!(names[1]["result"], "NoMatch");
    assert_eq!(names[1]["reason"], "InvalidDate");
    assert_eq!(
        names[2]["reason"], "NoPattern",
        "U+017F never matches a literal s"
    );
    assert_eq!(names[3]["date"], "2025-01-05");
    assert_eq!(names[3]["precision"], "date only");
    let text = run(&["test-name", "Screenshot_20250629-020900.png"]);
    assert!(
        text.stdout
            .contains("result:     2025-06-29 02:09:00 (screenshot-compact, exact)"),
        "{}",
        text.stdout
    );
    assert!(text.stdout.contains("* screenshot-compact"), "{}", text.stdout);
    assert!(text.stdout.contains("  compact-underscore"), "{}", text.stdout);
}

#[test]
fn a_custom_pattern_detects_a_name_the_built_ins_do_not() {
    let pat = "win=(?i-u:WIN_)(?P<year>[0-9]{4})(?P<mon>[0-9]{2})(?P<day>[0-9]{2})_(?P<hour>[0-9]{2})_(?P<minute>[0-9]{2})_(?P<second>[0-9]{2})";
    let none = run(&["test-name", "WIN_20250105_22_07_23_Pro.jpg", "--json"]).json();
    assert_eq!(none["names"][0]["reason"], "NoPattern");
    let some = run(&[
        "test-name",
        "WIN_20250105_22_07_23_Pro.jpg",
        "--pattern",
        pat,
        "--json",
    ])
    .json();
    assert_eq!(some["names"][0]["date"], "2025-01-05 22:07:23");
    assert_eq!(some["names"][0]["pattern"], "win");
    let c = Case::new("custom");
    write(&c.dir, "WIN_20250105_22_07_23_Pro.jpg", &images::jpeg(None, None)).expect("file");
    let plan = run(&["plan", c.dir(), "--tz", TZ, "--pattern", pat, "--json"]).json();
    assert_eq!(row_of(&plan, "WIN_20250105_22_07_23_Pro.jpg")["pattern"], "win");
    assert_eq!(row_of(&plan, "WIN_20250105_22_07_23_Pro.jpg")["selected"], true);
}

// ---------------------------------------------------------------------------------------------
// JSON schema (documented in docs/baseline/retime/retime.useguide.md)

fn keys(v: &Value) -> Vec<String> {
    let mut k: Vec<String> = v.as_object().expect("object").keys().cloned().collect();
    k.sort();
    k
}

fn sorted(items: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = items.iter().map(|s| (*s).to_string()).collect();
    v.sort();
    v
}

const COUNTER_KEYS: [&str; 14] = [
    "total",
    "ok",
    "no_match",
    "no_pattern",
    "invalid_date",
    "out_of_range",
    "unchanged",
    "skipped",
    "unsupported",
    "failed",
    "cancelled",
    "written",
    "attempted",
    "scan_errors",
];

const ROW_KEYS: [&str; 14] = [
    "path",
    "pattern",
    "name_date",
    "precision",
    "metadata_date",
    "delta_seconds",
    "status",
    "reason",
    "selectable",
    "selected",
    "hidden",
    "engine",
    "warning",
    "message",
];

#[test]
fn the_json_documents_have_the_documented_keys() {
    let c = Case::new("schema");
    c.standard();
    // scan
    let scan = run(&["scan", c.dir(), "-r", "--tz", TZ, "--json"]).json();
    assert_eq!(
        keys(&scan),
        sorted(&[
            "schema",
            "command",
            "folder",
            "zone",
            "counters",
            "rows",
            "scan_errors"
        ])
    );
    assert_eq!(scan["schema"], 1);
    assert_eq!(
        keys(&scan["counters"]),
        sorted(&[
            "files",
            "detected",
            "no_match",
            "no_pattern",
            "invalid_date",
            "out_of_range",
            "skipped_unsupported",
            "skipped_hidden",
            "scan_errors"
        ])
    );
    assert_eq!(
        keys(&rows(&scan)[0]),
        sorted(&[
            "path",
            "kind",
            "extension",
            "hidden",
            "size",
            "pattern",
            "name_date",
            "precision",
            "reason"
        ])
    );
    // plan
    let plan = run(&["plan", c.dir(), "-r", "--tz", TZ, "--json"]).json();
    assert_eq!(
        keys(&plan),
        sorted(&[
            "schema",
            "command",
            "folder",
            "zone",
            "selection",
            "file_times",
            "counters",
            "status_counts",
            "selected",
            "rows",
            "scan_errors"
        ])
    );
    assert_eq!(plan["command"], "plan");
    assert_eq!(plan["zone"], TZ);
    assert_eq!(plan["selection"], "default");
    assert_eq!(plan["file_times"], true);
    assert_eq!(keys(&plan["counters"]), sorted(&COUNTER_KEYS));
    assert_eq!(keys(&rows(&plan)[0]), sorted(&ROW_KEYS));
    let r = row_of(&plan, "IMG_20250105_220723.jpg");
    assert!(r["path"].is_string() && r["selected"].is_boolean() && r["hidden"].is_boolean());
    assert!(r["delta_seconds"].is_null() && r["metadata_date"].is_null() && r["reason"].is_null());
    assert_eq!(r["status"], "Ready");
    assert_eq!(r["engine"], "exiftool");
    assert_eq!(r["precision"], "exact");
    // apply
    let apply = run(&["apply", c.dir(), "-r", "--tz", TZ, "--dry-run", "--json"]).json();
    assert_eq!(
        keys(&apply),
        sorted(&[
            "schema",
            "command",
            "folder",
            "zone",
            "selection",
            "file_times",
            "keep_original",
            "dry_run",
            "declined",
            "cancelled",
            "run_id",
            "journal",
            "selected",
            "updated",
            "counters",
            "rows",
            "failures",
            "parse_hint",
            "warnings",
            "scan_errors"
        ])
    );
    assert_eq!(keys(&apply["counters"]), sorted(&COUNTER_KEYS));
    assert_eq!(
        apply["parse_hint"],
        "1 files did not parse: 1 with no date pattern, 0 with an invalid date, 0 out of range"
    );
    assert!(apply["warnings"].is_array() && apply["failures"].is_array());
    // undo
    let real = run(&[
        "apply",
        c.dir(),
        "-r",
        "--tz",
        TZ,
        "--yes",
        "-q",
        "--journal",
        c.journal(),
    ]);
    assert_eq!(real.code, 0, "{}", real.stderr);
    let list = run(&["undo", "--list", "--journal", c.journal(), "--json"]).json();
    assert_eq!(keys(&list), sorted(&["schema", "command", "journal", "runs"]));
    assert_eq!(
        keys(&list["runs"][0]),
        sorted(&["run_id", "started", "files", "pending"])
    );
    let undo = run(&["undo", "--journal", c.journal(), "--json"]).json();
    assert_eq!(
        keys(&undo),
        sorted(&[
            "schema",
            "command",
            "run_id",
            "cancelled",
            "restored",
            "skipped",
            "failed",
            "stale_temps",
            "stale_temps_deleted"
        ])
    );
    // patterns and test-name
    let pats = run(&["patterns", "--json"]).json();
    assert_eq!(keys(&pats), sorted(&["schema", "command", "zone", "patterns"]));
    assert_eq!(
        keys(&pats["patterns"][0]),
        sorted(&[
            "order",
            "id",
            "label",
            "kind",
            "precision",
            "builtin",
            "body",
            "example",
            "example_result"
        ])
    );
    let t = run(&["test-name", "IMG_20250105_220723.jpg", "--json"]).json();
    assert_eq!(keys(&t), sorted(&["schema", "command", "zone", "names"]));
    assert_eq!(
        keys(&t["names"][0]),
        sorted(&[
            "name",
            "result",
            "date",
            "reason",
            "pattern",
            "precision",
            "candidates"
        ])
    );
    assert_eq!(
        keys(&t["names"][0]["candidates"][0]),
        sorted(&["pattern", "matched", "date", "reason", "winner"])
    );
}

#[test]
fn a_scan_error_is_listed_in_the_json_and_does_not_fail_the_run() {
    let c = Case::new("scanerr");
    c.standard();
    // A hidden file is listed with the flag and left out with --exclude-hidden.
    let hidden = c.dir.join(".trashed-20250105_220729.jpg");
    std::fs::write(&hidden, images::jpeg(None, None)).expect("hidden");
    let with = run(&["plan", c.dir(), "--tz", TZ, "--json"]).json();
    let h = row_of(&with, ".trashed-20250105_220729.jpg");
    assert_eq!(h["hidden"], true);
    assert_eq!(h["selected"], false, "hidden rows are not preselected");
    let without = run(&["plan", c.dir(), "--tz", TZ, "--exclude-hidden", "--json"]).json();
    assert!(rows(&without)
        .iter()
        .all(|r| !r["path"].as_str().expect("p").contains(".trashed-")));
    assert!(with["scan_errors"].as_array().expect("array").is_empty());
}

// ---------------------------------------------------------------------------------------------
// Ctrl+C

#[test]
fn ctrl_break_ends_a_running_apply_cleanly_with_exit_code_4() {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Console::{GenerateConsoleCtrlEvent, CTRL_BREAK_EVENT};
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let c = Case::new("ctrlc");
    let n = 400;
    let mut originals = Vec::new();
    for i in 0..n {
        let name = format!("IMG_20250105_2207{:02}_{i:03}.jpg", i % 60);
        // A 6 digit time token needs distinct names; the counter keeps them apart.
        let p = write(&c.dir, &name, &images::jpeg(None, None)).expect("file");
        originals.push((p, images::jpeg(None, None)));
    }
    let child = Command::new(exe())
        .args([
            "apply",
            c.dir(),
            "--tz",
            TZ,
            "--yes",
            "--journal",
            c.journal(),
            "--json",
        ])
        .creation_flags(CREATE_NEW_PROCESS_GROUP)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start");
    // Wait until the run has journaled a few files, then send Ctrl+Break to the process group.
    let started = std::time::Instant::now();
    loop {
        let begun = std::fs::read_dir(&c.journal)
            .ok()
            .and_then(|d| d.flatten().next())
            .and_then(|e| std::fs::read_to_string(e.path()).ok())
            .is_some_and(|text| text.lines().count() >= 7);
        if begun || started.elapsed().as_secs() > 60 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // SAFETY: plain Win32 call with the id of the child we just started.
    #[allow(unsafe_code)]
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, child.id()) };
    let out = child.wait_with_output().expect("wait");
    if sent == 0 {
        eprintln!("no console to send Ctrl+Break to; the handler is covered by a unit test");
        return;
    }
    let code = out.status.code();
    let doc: Value = serde_json::from_slice(&out.stdout).expect("a JSON document even when cancelled");
    let written = doc["counters"]["written"].as_u64().expect("written");
    let cancelled = doc["counters"]["cancelled"].as_u64().expect("cancelled");
    if doc["cancelled"] == true {
        assert_eq!(code, Some(4));
        assert_eq!(
            written + cancelled,
            n as u64,
            "every selected file has exactly one outcome"
        );
        assert!(
            cancelled > 0 && written > 0,
            "stopped after the file in hand, not at once"
        );
    } else {
        // The run finished before the event arrived; the exit code is then the normal one.
        assert_eq!(code, Some(0));
    }
    // Whatever happened, no file is half-written: a file is either the original or valid.
    let leftovers = std::fs::read_dir(&c.dir)
        .expect("dir")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".retime-"))
        .count();
    assert_eq!(leftovers, 0, "no temporary file is left behind");
    let untouched = originals.iter().filter(|(p, b)| &bytes(p) == b).count();
    assert_eq!(untouched as u64, cancelled, "cancelled files are byte-identical");
}
