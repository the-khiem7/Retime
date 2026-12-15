//! Gate of Phase 3, capability matrix: for every extension, write, read back, undo, read back.
//! One test per row of the matrix (26), each on a generated fixture in its own folder. HEIC, HEIF and
//! AVIF use the encoder-made files of `tests/fixtures/real/` (TST-5).

mod common;

use common::*;
use retime_core::apply::{apply, Outcome};
use retime_core::engine::qt;
use retime_core::filetimes::FileTimes;
use retime_core::job::JobControl;
use retime_core::journal::{read_log, undo_with, EntryStatus};
use retime_core::kinds::{lookup, Engine};
use retime_core::time::Zone;
use std::path::Path;

const EXIF_TAGS: [&str; 6] = [
    "EXIF:DateTimeOriginal",
    "EXIF:CreateDate",
    "EXIF:ModifyDate",
    "EXIF:OffsetTime",
    "EXIF:OffsetTimeOriginal",
    "EXIF:OffsetTimeDigitized",
];
const GIF_TAGS: [&str; 2] = ["XMP-xmp:CreateDate", "XMP-xmp:ModifyDate"];

fn same(a: &str, b: &str) -> bool {
    retime_core::engine::exiftool::same_date_text(a, b)
}

fn expect_tags(path: &Path, tags: &[&str], want: &[&str]) {
    for ((tag, got), want) in et_tags(path, tags).iter().zip(want) {
        let got = got.as_deref().unwrap_or("<missing>");
        assert!(
            same(got, want),
            "{tag}: got {got}, want {want} in {}",
            path.display()
        );
    }
}

fn check_written(ext: &str, path: &Path, n: u32, zone: &Zone, orig_len: u64) {
    let unix = bangkok_unix(n);
    let wall = format!("2025:01:05 22:07:{n:02}");
    let cap = lookup(ext).expect("capability");
    match cap.engine {
        Engine::ExifTool if ext == "gif" => {
            let v = format!("{wall}+07:00");
            expect_tags(path, &GIF_TAGS, &[&v, &v]);
        }
        Engine::ExifTool => {
            expect_tags(
                path,
                &EXIF_TAGS,
                &[&wall, &wall, &wall, "+07:00", "+07:00", "+07:00"],
            );
            if ext == "png" {
                expect_tags(path, &["PNG:CreationTime"], &[&wall]);
            }
        }
        Engine::QuickTime | Engine::AudioAndQuickTime => {
            let s = qt::scan(path).expect("scan after write");
            let want = u64::try_from(unix + qt::QT_EPOCH_DELTA).expect("positive");
            assert!(!s.fields.is_empty());
            for f in &s.fields {
                assert_eq!(
                    (f.creation, f.modification),
                    (want, want),
                    "{:?} in {ext}",
                    f.kind
                );
            }
            if cap.engine == Engine::QuickTime {
                assert_eq!(
                    std::fs::metadata(path).map(|m| m.len()).ok(),
                    Some(orig_len),
                    "a native patch never changes the length"
                );
            }
            if ext == "mov" {
                let k = s.keys.expect("the Keys item is still there");
                assert_eq!(
                    k.text,
                    format!("2025-01-05T22:07:{n:02}+0700"),
                    "Keys string in the old shape"
                );
            }
        }
        _ => {}
    }
    if cap.engine.writes_metadata() {
        assert_eq!(read_instant(path, zone), Some(unix), "{ext}: the date reads back");
    }
}

fn run_row(ext: &str) {
    let n = u32::try_from(EXTENSIONS.iter().position(|e| *e == ext).expect("known ext")).expect("small");
    let (dir, journal) = scratch_pair(&format!("matrix-{ext}"));
    let zone = bangkok();
    let path =
        retime_fixtures::write(&dir, &matrix_name(n as usize, ext), &fixture_bytes(ext)).expect("fixture");
    let old_unix = retime_fixtures::unix_2025_01_05_22_07_23() - 200 * 86_400 + i64::from(n);
    retime_fixtures::set_file_times(&path, old_unix, old_unix + 5).expect("old times");
    let orig_bytes = std::fs::read(&path).expect("read");
    let orig_read = read_one(&path);
    let cap = lookup(ext).expect("capability");
    let is_exif = cap.engine == Engine::ExifTool;
    let tags: &[&str] = if ext == "gif" { &GIF_TAGS } else { &EXIF_TAGS };
    let tags_before = if is_exif { et_tags(&path, tags) } else { Vec::new() };

    let plan = plan_all(&dir, &zone);
    assert_eq!(plan.rows.len(), 1, "{ext}");
    let row = &plan.rows[0];
    assert_eq!(row.engine, cap.engine, "{ext}: engine of the row");
    assert!(row.will_write(), "{ext}: the row is selected: {:?}", row.status);

    // The times the run finds (planning read the file, which moved its access time).
    let orig_times = FileTimes::read(&path).expect("times");

    // Write.
    let report = apply(&plan, &apply_opts(&journal, &zone), &JobControl::new()).expect("apply");
    assert_eq!(report.outcomes.len(), 1);
    let o = &report.outcomes[0];
    assert_eq!(o.outcome, Outcome::Written, "{ext}: {:?}", o.outcome);
    // The only warning allowed is the HEIF retry note of RTM-D40, and only on HEIF files.
    let heif = matches!(ext, "heic" | "heif" | "avif");
    assert!(
        o.warnings
            .iter()
            .all(|w| heif && w.starts_with("ExifTool HEIF write retried")),
        "{ext}: {:?}",
        o.warnings
    );
    assert_eq!(
        o.warnings.is_empty(),
        o.retries == 0,
        "{ext}: retry count and warning agree"
    );
    assert!(!o.fields.is_empty(), "{ext}: the fields written are listed");
    // File times first: any read of the file moves its access time. All three are the name instant.
    let t = FileTimes::read(&path).expect("times");
    assert_eq!(
        t,
        FileTimes::all(bangkok_unix(n)),
        "{ext}: file times are the name instant"
    );
    check_written(ext, &path, n, &zone, orig_bytes.len() as u64);
    if !cap.engine.writes_metadata() {
        assert_eq!(
            std::fs::read(&path).expect("read"),
            orig_bytes,
            "{ext}: no writer, content untouched"
        );
    } // The journal holds the entry as done.
    let log = read_log(report.journal.as_deref().expect("journal path")).expect("log");
    assert_eq!(log.entries.len(), 1);
    assert_eq!(log.entries[0].status, EntryStatus::Done, "{ext}");

    // Undo.
    let undone = undo_with(&undo_opts(&journal), &report.run_id, &JobControl::new()).expect("undo");
    assert_eq!(undone.restored, 1, "{ext}: {:?}", undone.failed);
    assert!(undone.failed.is_empty(), "{ext}: {:?}", undone.failed);
    assert_eq!(
        FileTimes::read(&path).expect("times"),
        orig_times,
        "{ext}: file times restored"
    );
    let after = read_one(&path);
    assert_eq!(
        after.date, orig_read.date,
        "{ext}: the date reads as before the run"
    );
    match cap.engine {
        Engine::ExifTool => {
            let now = et_tags(&path, tags);
            assert_eq!(now.len(), tags_before.len());
            for ((tag, b), (_, a)) in tags_before.iter().zip(&now) {
                match (b, a) {
                    (Some(b), Some(a)) => assert!(same(a, b), "{ext} {tag}: {a} vs {b}"),
                    (None, None) => {}
                    other => panic!("{ext} {tag}: {other:?}"),
                }
            }
            if ext == "png" {
                assert!(et_tags(&path, &["PNG:CreationTime"])[0]
                    .1
                    .as_deref()
                    .is_some_and(|v| same(v, "2020-02-03T04:05:06")));
            }
        }
        Engine::QuickTime => {
            assert_eq!(
                std::fs::read(&path).expect("read"),
                orig_bytes,
                "{ext}: bytes restored exactly"
            );
        }
        Engine::FileTimesOnly => {
            assert_eq!(std::fs::read(&path).expect("read"), orig_bytes, "{ext}");
        }
        _ => {}
    }
}

macro_rules! row {
    ($name:ident, $ext:literal) => {
        #[test]
        fn $name() {
            run_row($ext);
        }
    };
}

row!(jpg, "jpg");
row!(jpeg, "jpeg");
row!(png, "png");
row!(heic_from_a_real_encoder, "heic");
row!(heif_from_a_real_encoder, "heif");
row!(avif_from_a_real_encoder, "avif");
row!(gif, "gif");
row!(bmp_is_file_times_only, "bmp");
row!(tiff, "tiff");
row!(tif, "tif");
row!(webp, "webp");
row!(mp4, "mp4");
row!(m4v_version_1_moov_last, "m4v");
row!(mov_with_keys_date, "mov");
row!(avi_is_file_times_only, "avi");
row!(mkv_is_file_times_only, "mkv");
row!(webm_is_file_times_only, "webm");
row!(threegp, "3gp");
row!(mpg_is_file_times_only, "mpg");
row!(mpeg_is_file_times_only, "mpeg");
row!(wav_riff_info, "wav");
row!(mp3, "mp3");
row!(aac_is_file_times_only, "aac");
row!(flac, "flac");
row!(ogg, "ogg");
row!(m4a_lofty_plus_native_patch, "m4a");

#[test]
fn the_matrix_covers_every_supported_extension() {
    let mut have: Vec<&str> = retime_core::kinds::CAPABILITIES.iter().map(|c| c.ext).collect();
    let mut want: Vec<&str> = EXTENSIONS.to_vec();
    have.sort_unstable();
    want.sort_unstable();
    assert_eq!(have, want);
}
