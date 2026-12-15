//! The fixture generator: every file is small, deterministic and written where asked.

use retime_fixtures::{generate_corpus, scratch_dir, util, ExifDates};

#[test]
fn the_corpus_has_one_file_per_container_and_each_stays_under_50_kb() {
    let d = scratch_dir("fixtures_corpus").expect("dir");
    let files = generate_corpus(&d).expect("corpus");
    assert_eq!(files.len(), 20);
    let mut exts: Vec<String> = files
        .iter()
        .filter_map(|f| f.extension().map(|e| e.to_string_lossy().into_owned()))
        .collect();
    exts.sort();
    assert_eq!(
        exts,
        [
            "3gp", "aac", "avi", "bmp", "flac", "gif", "jpg", "m4a", "m4v", "mkv", "mov", "mp3", "mp4",
            "mpg", "ogg", "png", "tiff", "wav", "webm", "webp"
        ]
    );
    for f in &files {
        let len = std::fs::metadata(f).expect("meta").len();
        assert!(len > 0 && len < 50 * 1024, "{} has {len} bytes", f.display());
    }
}

#[test]
fn generation_is_deterministic() {
    let a = scratch_dir("fixtures_det_a").expect("dir");
    let b = scratch_dir("fixtures_det_b").expect("dir");
    let fa = generate_corpus(&a).expect("a");
    let fb = generate_corpus(&b).expect("b");
    for (x, y) in fa.iter().zip(&fb) {
        assert_eq!(
            std::fs::read(x).expect("x"),
            std::fs::read(y).expect("y"),
            "{}",
            x.display()
        );
    }
}

#[test]
fn scratch_dirs_start_empty() {
    let d = scratch_dir("fixtures_scratch").expect("dir");
    std::fs::write(d.join("left_over.txt"), b"x").expect("write");
    let again = scratch_dir("fixtures_scratch").expect("dir");
    assert_eq!(std::fs::read_dir(again).expect("read").count(), 0);
}

#[test]
fn the_exif_block_is_a_little_endian_tiff_with_the_given_dates() {
    let t = retime_fixtures::images::exif_tiff(&ExifDates::all("2020:02:03 04:05:06"));
    assert_eq!(&t[..4], b"II*\0");
    let hay = String::from_utf8_lossy(&t);
    assert_eq!(
        hay.matches("2020:02:03 04:05:06").count(),
        3,
        "ModifyDate, DateTimeOriginal and CreateDate"
    );
}

#[test]
fn unix_helper_matches_known_instants() {
    assert_eq!(util::unix_utc(2025, 1, 5, 22, 7, 23), 1_736_114_843);
    assert_eq!(util::unix_utc(1970, 1, 1, 0, 0, 0), 0);
    assert_eq!(util::unix_utc(2001, 9, 9, 1, 46, 40), 1_000_000_000);
}

#[test]
fn checksums_match_reference_values() {
    assert_eq!(util::crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(util::adler32(b"Wikipedia"), 0x11E6_0398);
}
