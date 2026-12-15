//! Phase 2 gate: scan (SCN-1 to SCN-9, PLT-5).

use retime_core::job::JobControl;
use retime_core::kinds::Kind;
use retime_core::scan::{normalize_input_path, scan, ScanErrorKind, ScanOptions, ScanResult};
use retime_core::Error;
use retime_fixtures::{images, scratch_dir, set_hidden, write};
use std::path::Path;

fn jpg() -> Vec<u8> {
    images::jpeg(None, None)
}

fn names(r: &ScanResult) -> Vec<String> {
    let mut v: Vec<String> = r
        .files
        .iter()
        .map(|f| {
            f.path
                .strip_prefix(&r.root)
                .map_or_else(|_| f.name.clone(), |p| p.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    v.sort();
    v
}

fn run(dir: &Path, opts: &ScanOptions) -> ScanResult {
    scan(dir, opts, &JobControl::new()).expect("scan")
}

#[test]
fn lists_supported_files_recursively_and_skips_other_extensions() {
    let d = scratch_dir("scan_basic").expect("dir");
    write(&d, "a.jpg", &jpg()).expect("a");
    write(&d, "b.MP4", b"x").expect("b");
    write(&d, "sub/c.png", b"x").expect("c");
    write(&d, "sub/deep/d.m4a", b"x").expect("d");
    for skipped in ["a.xmp", "a.json", "notes.txt", "noext", "archive.zip"] {
        write(&d, skipped, b"x").expect("skipped");
    }
    let r = run(&d, &ScanOptions::default());
    assert_eq!(names(&r), ["a.jpg", "b.MP4", "sub/c.png", "sub/deep/d.m4a"]);
    assert_eq!(r.skipped_unsupported, 5);
    assert!(r.errors.is_empty());
    let b = r.files.iter().find(|f| f.name == "b.MP4").expect("b");
    assert_eq!(
        b.ext, "mp4",
        "extension is compared case-insensitively and stored lowercase"
    );
    assert_eq!(b.capability.kind, Kind::Video);
}

#[test]
fn recursion_can_be_turned_off() {
    let d = scratch_dir("scan_flat").expect("dir");
    write(&d, "a.jpg", &jpg()).expect("a");
    write(&d, "sub/c.png", b"x").expect("c");
    let r = run(
        &d,
        &ScanOptions {
            recursive: false,
            ..ScanOptions::default()
        },
    );
    assert_eq!(names(&r), ["a.jpg"]);
}

#[test]
fn type_filter_selects_by_kind_and_by_single_extension() {
    let d = scratch_dir("scan_filter").expect("dir");
    for n in ["a.jpg", "b.png", "c.mp4", "d.mp3", "e.wav"] {
        write(&d, n, b"x").expect("file");
    }
    let by_kind = run(
        &d,
        &ScanOptions {
            kinds: Some(vec![Kind::Image]),
            ..ScanOptions::default()
        },
    );
    assert_eq!(names(&by_kind), ["a.jpg", "b.png"]);
    let by_ext = run(
        &d,
        &ScanOptions {
            extensions: Some(vec!["wav".into()]),
            ..ScanOptions::default()
        },
    );
    assert_eq!(names(&by_ext), ["e.wav"]);
    let both = run(
        &d,
        &ScanOptions {
            kinds: Some(vec![Kind::Video]),
            extensions: Some(vec!["mp3".into()]),
            ..ScanOptions::default()
        },
    );
    assert_eq!(names(&both), ["c.mp4", "d.mp3"]);
}

#[test]
fn same_name_in_two_folders_is_two_rows_with_distinct_paths() {
    let d = scratch_dir("scan_same_name").expect("dir");
    write(&d, "one/IMG_1.jpg", b"x").expect("one");
    write(&d, "two/IMG_1.jpg", b"x").expect("two");
    let r = run(&d, &ScanOptions::default());
    assert_eq!(r.files.len(), 2);
    assert_ne!(r.files[0].path, r.files[1].path);
}

#[test]
fn stem_keeps_inner_dots() {
    let d = scratch_dir("scan_stem").expect("dir");
    write(&d, "a.b.mp4", b"x").expect("file");
    let r = run(&d, &ScanOptions::default());
    assert_eq!(r.files[0].stem, "a.b");
    assert_eq!(r.files[0].name, "a.b.mp4");
}

#[test]
fn hidden_attribute_dot_names_and_hidden_folders_are_flagged() {
    let d = scratch_dir("scan_hidden").expect("dir");
    write(&d, "plain.jpg", b"x").expect("plain");
    let attr = write(&d, "attr.jpg", b"x").expect("attr");
    set_hidden(&attr).expect("attrib");
    write(&d, "._IMG_20250105_220723.jpg", b"x").expect("dot");
    write(&d, "hid/inside.jpg", b"x").expect("inside");
    set_hidden(&d.join("hid")).expect("hide folder");
    write(&d, "visible/inside.jpg", b"x").expect("visible");
    let r = run(&d, &ScanOptions::default());
    let hidden = |n: &str| {
        r.files
            .iter()
            .find(|f| f.path.to_string_lossy().ends_with(n))
            .map(|f| f.hidden)
    };
    assert_eq!(hidden("plain.jpg"), Some(false));
    assert_eq!(hidden("attr.jpg"), Some(true), "HIDDEN attribute");
    assert_eq!(
        hidden("._IMG_20250105_220723.jpg"),
        Some(true),
        "name starts with a dot"
    );
    assert_eq!(hidden("hid\\inside.jpg"), Some(true), "inside a hidden folder");
    assert_eq!(hidden("visible\\inside.jpg"), Some(false));
    assert_eq!(r.files.len(), 5);

    let off = run(
        &d,
        &ScanOptions {
            include_hidden: false,
            ..ScanOptions::default()
        },
    );
    assert_eq!(off.files.len(), 2, "plain.jpg and visible/inside.jpg remain");
    assert_eq!(off.skipped_hidden, 3);
}

#[test]
fn unicode_names_nfc_and_nfd_are_listed_with_their_exact_text() {
    let d = scratch_dir("scan_unicode").expect("dir");
    let nfc = "Ảnh đẹp Hà Nội 20250105_220723.jpg";
    // The same text with decomposed marks: A + U+0309 + nh ...
    let nfd = "A\u{0309}nh đẹp Ha\u{0300} Nội 20250105_220724.jpg";
    write(&d, nfc, b"x").expect("nfc");
    write(&d, nfd, b"x").expect("nfd");
    write(&d, "日本語 テスト.png", b"x").expect("cjk");
    let r = run(&d, &ScanOptions::default());
    let found: Vec<&str> = r.files.iter().map(|f| f.name.as_str()).collect();
    assert!(found.contains(&nfc), "{found:?}");
    assert!(found.contains(&nfd), "{found:?}");
    assert!(found.contains(&"日本語 テスト.png"));
    assert!(r.errors.is_empty());
}

#[test]
fn paths_longer_than_260_characters_are_scanned() {
    let d = scratch_dir("scan_long").expect("dir");
    let mut rel = String::new();
    while d.to_string_lossy().len() + rel.len() < 330 {
        rel.push_str("segment_with_a_long_name_");
        rel.push_str(&format!("{:02}/", rel.len() % 97));
    }
    let name = format!("{rel}IMG_20250105_220723.jpg");
    let path = write(&d, &name, &jpg()).expect("long file");
    assert!(
        path.to_string_lossy().len() > 260,
        "path has {} characters",
        path.to_string_lossy().len()
    );
    let r = run(&d, &ScanOptions::default());
    assert_eq!(r.files.len(), 1, "errors: {:?}", r.errors);
    assert!(r.files[0].path.to_string_lossy().len() > 260);
    assert_eq!(r.files[0].size, jpg().len() as u64);
    assert!(r.errors.is_empty());
}

/// Denies listing a folder for the duration of a test and restores it on drop.
struct DenyList(std::path::PathBuf);

impl DenyList {
    fn new(p: &Path) -> Self {
        let st = std::process::Command::new("icacls")
            .arg(p)
            .args(["/deny", "*S-1-1-0:(RD)"])
            .output()
            .expect("icacls");
        assert!(
            st.status.success(),
            "icacls: {}",
            String::from_utf8_lossy(&st.stdout)
        );
        DenyList(p.to_path_buf())
    }
}

impl Drop for DenyList {
    fn drop(&mut self) {
        let _ = std::process::Command::new("icacls")
            .arg(&self.0)
            .args(["/remove:d", "*S-1-1-0"])
            .output();
    }
}

#[test]
fn enumeration_errors_are_collected_not_swallowed() {
    let d = scratch_dir("scan_errors").expect("dir");
    write(&d, "ok.jpg", b"x").expect("ok");
    write(&d, "locked/secret.jpg", b"x").expect("locked");
    let guard = DenyList::new(&d.join("locked"));
    let r = run(&d, &ScanOptions::default());
    drop(guard);
    assert_eq!(names(&r), ["ok.jpg"], "the listable file is still found");
    assert_eq!(r.errors.len(), 1, "{:?}", r.errors);
    assert_eq!(r.errors[0].kind, ScanErrorKind::AccessDenied);
    assert!(r.errors[0].path.ends_with("locked"));
    assert!(!r.errors[0].message.is_empty());
}

#[test]
fn a_missing_folder_or_a_file_is_an_error() {
    let d = scratch_dir("scan_root").expect("dir");
    let f = write(&d, "a.jpg", b"x").expect("file");
    assert!(matches!(
        scan(&f, &ScanOptions::default(), &JobControl::new()),
        Err(Error::NotAFolder { .. })
    ));
    assert!(matches!(
        scan(&d.join("missing"), &ScanOptions::default(), &JobControl::new()),
        Err(Error::Io { .. })
    ));
}

#[test]
fn pasted_paths_lose_their_quotes() {
    assert_eq!(
        normalize_input_path("\"C:\\Photos\\2025\""),
        Path::new("C:\\Photos\\2025")
    );
    assert_eq!(
        normalize_input_path("  \"C:\\My Photos\"  "),
        Path::new("C:\\My Photos")
    );
    assert_eq!(normalize_input_path("'D:\\x'"), Path::new("D:\\x"));
    assert_eq!(normalize_input_path("D:\\plain"), Path::new("D:\\plain"));
}

#[test]
fn cancel_stops_the_scan_and_reports_it() {
    let d = scratch_dir("scan_cancel").expect("dir");
    for i in 0..20 {
        write(&d, &format!("f{i}.jpg"), b"x").expect("file");
    }
    let ctl = JobControl::new();
    ctl.cancel();
    let r = scan(&d, &ScanOptions::default(), &ctl).expect("scan");
    assert!(r.cancelled);
    assert!(r.files.is_empty());
}

#[test]
fn scan_records_size_and_file_times() {
    let d = scratch_dir("scan_times").expect("dir");
    let p = write(&d, "a.jpg", &[1, 2, 3]).expect("file");
    retime_fixtures::set_file_times(&p, 1_700_000_000, 1_700_000_100).expect("times");
    let r = run(&d, &ScanOptions::default());
    assert_eq!(r.files[0].size, 3);
    assert_eq!(r.files[0].created, Some(1_700_000_000));
    assert_eq!(r.files[0].modified, Some(1_700_000_100));
}

#[test]
fn progress_is_reported_and_ends_with_the_file_count() {
    use std::sync::{Arc, Mutex};
    let d = scratch_dir("scan_progress").expect("dir");
    for i in 0..300 {
        write(&d, &format!("f{i:03}.jpg"), b"x").expect("file");
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    let ctl = JobControl::new().with_progress(move |p| {
        if let Ok(mut v) = sink.lock() {
            v.push((p.stage, p.done, p.total));
        }
    });
    let r = scan(&d, &ScanOptions::default(), &ctl).expect("scan");
    assert_eq!(r.files.len(), 300);
    let v = seen.lock().expect("lock");
    assert!(
        v.len() >= 2,
        "at least one mid-scan report and the final one: {v:?}"
    );
    assert_eq!(v.last().map(|x| (x.1, x.2)), Some((300, 300)));
    assert!(v.iter().all(|x| x.0 == retime_core::job::Stage::Scan));
}
