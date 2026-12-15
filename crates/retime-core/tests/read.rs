//! Phase 2 gate: metadata read (READ-1) with each reader and each fallback gap.

use jiff::civil::Date;
use retime_core::engine::exiftool;
use retime_core::job::JobControl;
use retime_core::read::{read_all, MetaValue, ReadOutcome, ReadSource};
use retime_core::scan::{scan, ScanOptions};
use retime_core::time::{self, Wall};
use retime_fixtures::{
    images, isobmff, media, scratch_dir, util::unix_utc, write, ExifDates, Mp3Tag, Mp4Opts,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn exe() -> PathBuf {
    exiftool::locate().expect("ExifTool is fetched by scripts/fetch-exiftool.ps1")
}

/// Scans `dir` and reads every file; the result is keyed by file name.
fn read_dir(dir: &Path) -> HashMap<String, ReadOutcome> {
    let s = scan(dir, &ScanOptions::default(), &JobControl::new()).expect("scan");
    let outs = read_all(&s.files, Some(&exe()), &JobControl::new()).expect("read");
    s.files.iter().map(|f| f.name.clone()).zip(outs).collect()
}

fn w(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Wall {
    time::wall(y, mo, d, h, mi, s).expect("wall")
}

fn wall_val(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> MetaValue {
    MetaValue::Wall {
        wall: w(y, mo, d, h, mi, s),
        offset_seconds: None,
    }
}

fn value(o: &ReadOutcome) -> MetaValue {
    o.date.as_ref().expect("a date").value
}

#[test]
fn exiftool_session_checks_version_and_reports_exit_status() {
    let e = exe();
    exiftool::check_version(&e).expect("13.68");
    let mut s = exiftool::Session::start(&e).expect("session");
    let ok = s.exec(&["-ver".to_string()]).expect("ver");
    assert_eq!(ok.stdout.trim(), "13.68");
    assert_eq!(ok.status, 0);
    let bad = s
        .exec(&["-j".to_string(), "Z:\\no\\such\\file.jpg".to_string()])
        .expect("missing file");
    assert_ne!(bad.status, 0, "stderr: {}", bad.stderr);
    assert!(
        bad.stderr.contains("not found") || bad.stderr.contains("File not found"),
        "{}",
        bad.stderr
    );
    // The session survives a failed command.
    assert_eq!(
        s.exec(&["-ver".to_string()]).expect("again").stdout.trim(),
        "13.68"
    );
    s.close().expect("close");
}

#[test]
fn exiftool_command_times_out_and_the_session_is_dead_after() {
    let mut s =
        exiftool::Session::start_with_timeout(&exe(), std::time::Duration::from_millis(1)).expect("session");
    // A 1 ms budget cannot cover a process round trip.
    let r = s.exec(&["-ver".to_string()]);
    assert!(r.is_err());
    assert!(
        s.exec(&["-ver".to_string()]).is_err(),
        "a timed-out session is not reused"
    );
}

#[test]
fn images_read_exif_dates_with_nom_exif() {
    let d = scratch_dir("read_images").expect("dir");
    write(
        &d,
        "all.jpg",
        &images::jpeg(Some(&ExifDates::all("2020:02:03 04:05:06")), None),
    )
    .expect("f");
    write(
        &d,
        "orig.jpg",
        &images::jpeg(Some(&ExifDates::original_only("2021:03:04 05:06:07")), None),
    )
    .expect("f");
    write(
        &d,
        "create.jpg",
        &images::jpeg(Some(&ExifDates::create_only("2022:04:05 06:07:08")), None),
    )
    .expect("f");
    let both = ExifDates {
        date_time_original: Some("2020:02:03 04:05:06".into()),
        create_date: Some("2019:01:01 00:00:00".into()),
        ..ExifDates::default()
    };
    write(&d, "prefers_original.jpg", &images::jpeg(Some(&both), None)).expect("f");
    let off = ExifDates {
        offset_time_original: Some("+07:00".into()),
        ..ExifDates::all("2020:02:03 04:05:06")
    };
    write(&d, "offset.jpg", &images::jpeg(Some(&off), None)).expect("f");
    write(
        &d,
        "sub.jpg",
        &images::jpeg(
            Some(&ExifDates {
                sub_sec_time_original: Some("789".into()),
                ..ExifDates::all("2020:02:03 04:05:06")
            }),
            None,
        ),
    )
    .expect("f");
    write(
        &d,
        "x.png",
        &images::png(Some(&ExifDates::all("2020:02:03 04:05:06")), None),
    )
    .expect("f");
    write(
        &d,
        "x.tiff",
        &images::tiff(&ExifDates::all("2020:02:03 04:05:06")),
    )
    .expect("f");
    write(
        &d,
        "x.webp",
        &images::webp(&ExifDates::all("2020:02:03 04:05:06")),
    )
    .expect("f");
    let r = read_dir(&d);
    assert_eq!(value(&r["all.jpg"]), wall_val(2020, 2, 3, 4, 5, 6));
    assert_eq!(r["all.jpg"].attempts, [ReadSource::NomExif]);
    assert_eq!(
        r["all.jpg"].date.as_ref().map(|m| m.field.as_str()),
        Some("DateTimeOriginal")
    );
    assert_eq!(value(&r["orig.jpg"]), wall_val(2021, 3, 4, 5, 6, 7));
    assert_eq!(value(&r["create.jpg"]), wall_val(2022, 4, 5, 6, 7, 8));
    assert_eq!(
        r["create.jpg"].date.as_ref().map(|m| m.field.as_str()),
        Some("CreateDate")
    );
    assert_eq!(
        value(&r["prefers_original.jpg"]),
        wall_val(2020, 2, 3, 4, 5, 6),
        "DateTimeOriginal first, then CreateDate"
    );
    assert_eq!(
        value(&r["offset.jpg"]),
        MetaValue::Instant(unix_utc(2020, 2, 3, 4, 5, 6) - 7 * 3600)
    );
    assert_eq!(
        value(&r["sub.jpg"]),
        wall_val(2020, 2, 3, 4, 5, 6),
        "fractions are truncated, not rounded"
    );
    for n in ["x.png", "x.webp"] {
        assert_eq!(value(&r[n]), wall_val(2020, 2, 3, 4, 5, 6), "{n}");
        assert_eq!(r[n].attempts, [ReadSource::NomExif], "{n}");
    }
    // The date-only TIFF fixture has no image strip; whichever reader answers, the date is exact.
    assert_eq!(value(&r["x.tiff"]), wall_val(2020, 2, 3, 4, 5, 6));
    assert_eq!(r["x.tiff"].attempts.first(), Some(&ReadSource::NomExif));
}

#[test]
fn jpeg_with_xmp_and_no_exif_falls_back_to_exiftool() {
    let d = scratch_dir("read_gap_xmp_jpeg").expect("dir");
    let xmp = images::xmp_packet("2020-02-03T04:05:06", None);
    write(&d, "xmp_only.jpg", &images::jpeg(None, Some(&xmp))).expect("f");
    let r = read_dir(&d);
    let o = &r["xmp_only.jpg"];
    assert_eq!(
        o.attempts,
        [ReadSource::NomExif, ReadSource::ExifTool],
        "nom-exif cannot read it"
    );
    assert_eq!(value(o), wall_val(2020, 2, 3, 4, 5, 6));
    assert_eq!(o.date.as_ref().map(|m| m.source), Some(ReadSource::ExifTool));
}

#[test]
fn a_jpeg_without_any_date_has_no_date_and_is_not_unknown() {
    let d = scratch_dir("read_missing").expect("dir");
    write(&d, "none.jpg", &images::jpeg(None, None)).expect("f");
    write(&d, "none.png", &images::png(None, None)).expect("f");
    let r = read_dir(&d);
    for n in ["none.jpg", "none.png"] {
        assert!(r[n].date.is_none(), "{n}: {:?}", r[n].date);
        assert!(
            r[n].error.is_none(),
            "{n}: the file is readable, it just holds no date: {:?}",
            r[n].error
        );
    }
}

#[test]
fn quicktime_files_read_raw_header_seconds_without_exiftool() {
    let d = scratch_dir("read_quicktime").expect("dir");
    let t = unix_utc(2025, 1, 5, 22, 7, 23);
    let base = Mp4Opts::default().with_time(t);
    write(&d, "v0.mp4", &isobmff::mp4(&base)).expect("f");
    write(
        &d,
        "v1.mp4",
        &isobmff::mp4(&Mp4Opts {
            version: 1,
            ..base.clone()
        }),
    )
    .expect("f");
    write(
        &d,
        "v1_last_large.mp4",
        &isobmff::mp4(&Mp4Opts {
            version: 1,
            moov_last: true,
            large_moov: true,
            ..base.clone()
        }),
    )
    .expect("f");
    write(
        &d,
        "x.mov",
        &isobmff::mp4(&Mp4Opts {
            brand: *b"qt  ",
            ..base.clone()
        }),
    )
    .expect("f");
    write(
        &d,
        "x.3gp",
        &isobmff::mp4(&Mp4Opts {
            brand: *b"3gp4",
            tracks: 2,
            ..base.clone()
        }),
    )
    .expect("f");
    write(
        &d,
        "moved.m4v",
        &isobmff::mp4(&Mp4Opts {
            brand: *b"M4V ",
            ..base.clone()
        }),
    )
    .expect("f");
    write(
        &d,
        "zero.mp4",
        &isobmff::mp4(&Mp4Opts {
            created: -2_082_844_800,
            modified: -2_082_844_800,
            ..Mp4Opts::default()
        }),
    )
    .expect("f");
    let r = read_dir(&d);
    for n in [
        "v0.mp4",
        "v1.mp4",
        "v1_last_large.mp4",
        "x.mov",
        "x.3gp",
        "moved.m4v",
    ] {
        assert_eq!(value(&r[n]), MetaValue::Instant(t), "{n}");
        assert_eq!(
            r[n].attempts,
            [ReadSource::NativeQuickTime],
            "{n} needs no other reader"
        );
    }
    assert_eq!(
        value(&r["zero.mp4"]),
        MetaValue::Instant(-2_082_844_800),
        "a zero mvhd is 1904-01-01"
    );
}

#[test]
fn the_native_scanner_corrects_the_version_1_mvhd_gap_of_nom_exif() {
    let d = scratch_dir("read_gap_mvhd_v1").expect("dir");
    let t = unix_utc(2025, 1, 5, 22, 7, 23);
    let p = write(
        &d,
        "v1.mp4",
        &isobmff::mp4(&Mp4Opts {
            version: 1,
            ..Mp4Opts::default().with_time(t)
        }),
    )
    .expect("f");
    let ours = read_all(
        &scan(&d, &ScanOptions::default(), &JobControl::new())
            .expect("scan")
            .files,
        None,
        &JobControl::new(),
    )
    .expect("read");
    assert_eq!(value(&ours[0]), MetaValue::Instant(t));
    // The same file through nom-exif alone: the gap READ-1 documents is a wrong or missing answer.
    let ms = nom_exif::MediaSource::open(&p).expect("open");
    let theirs = nom_exif::MediaParser::new().parse_track(ms);
    let wrong = match theirs {
        Err(_) => true,
        Ok(info) => info
            .get(nom_exif::TrackInfoTag::CreateDate)
            .map(|v| v.to_string())
            .is_none_or(|s| !s.contains("2025-01-05")),
    };
    assert!(wrong, "nom-exif is expected to misread a version 1 mvhd");
}

#[test]
fn a_damaged_atom_tree_is_not_read_natively_and_goes_to_exiftool() {
    let d = scratch_dir("read_damaged_qt").expect("dir");
    let t = unix_utc(2025, 1, 5, 22, 7, 23);
    let full = isobmff::mp4(&Mp4Opts::default().with_time(t));
    write(&d, "cut.mp4", &isobmff::truncated(full, 110)).expect("f");
    let r = read_dir(&d);
    let o = &r["cut.mp4"];
    assert_eq!(o.attempts.first(), Some(&ReadSource::NativeQuickTime));
    assert_eq!(o.attempts.last(), Some(&ReadSource::ExifTool), "{:?}", o.attempts);
    assert_ne!(
        o.date.as_ref().map(|m| m.source),
        Some(ReadSource::NativeQuickTime)
    );
}

#[test]
fn audio_files_read_their_tag_date_with_lofty() {
    let d = scratch_dir("read_audio").expect("dir");
    write(
        &d,
        "v24.mp3",
        &media::mp3(
            &Mp3Tag {
                tdrc: Some("2020-02-03T04:05:06".into()),
                ..Mp3Tag::default()
            },
            true,
        ),
    )
    .expect("f");
    write(
        &d,
        "day.mp3",
        &media::mp3(
            &Mp3Tag {
                tdrc: Some("2020-02-03".into()),
                ..Mp3Tag::default()
            },
            true,
        ),
    )
    .expect("f");
    write(
        &d,
        "year.mp3",
        &media::mp3(
            &Mp3Tag {
                tdrc: Some("2020".into()),
                ..Mp3Tag::default()
            },
            true,
        ),
    )
    .expect("f");
    let v23 = Mp3Tag {
        tyer: Some("2020".into()),
        tdat: Some("0302".into()),
        time: Some("0405".into()),
        ..Mp3Tag::default()
    };
    write(&d, "v23.mp3", &media::mp3(&v23, false)).expect("f");
    write(&d, "x.flac", &media::flac(&[("DATE", "2020-02-03")])).expect("f");
    write(&d, "full.flac", &media::flac(&[("DATE", "2020-02-03T04:05:06")])).expect("f");
    write(&d, "x.ogg", &media::ogg(&[("DATE", "2020-02-03")])).expect("f");
    write(&d, "x.wav", &media::wav(Some("2020-02-03"))).expect("f");
    write(&d, "none.wav", &media::wav(None)).expect("f");
    write(
        &d,
        "x.m4a",
        &isobmff::mp4(&Mp4Opts {
            brand: *b"M4A ",
            audio: true,
            itunes_day: Some("2020-02-03".into()),
            ..Mp4Opts::default()
        }),
    )
    .expect("f");
    let r = read_dir(&d);
    let day = MetaValue::Day(Date::new(2020, 2, 3).expect("date"));
    assert_eq!(value(&r["v24.mp3"]), wall_val(2020, 2, 3, 4, 5, 6));
    assert_eq!(value(&r["day.mp3"]), day);
    assert_eq!(value(&r["year.mp3"]), MetaValue::Year(2020));
    assert_eq!(
        value(&r["v23.mp3"]),
        wall_val(2020, 2, 3, 4, 5, 0),
        "TIME holds HHMM, seconds are lost"
    );
    assert_eq!(value(&r["x.flac"]), day);
    assert_eq!(value(&r["full.flac"]), wall_val(2020, 2, 3, 4, 5, 6));
    assert_eq!(value(&r["x.ogg"]), day);
    assert_eq!(value(&r["x.wav"]), day);
    assert!(r["none.wav"].date.is_none() && r["none.wav"].error.is_none());
    assert_eq!(value(&r["x.m4a"]), day);
    for n in ["v24.mp3", "x.flac", "x.ogg", "x.wav", "x.m4a"] {
        assert_eq!(r[n].attempts, [ReadSource::Lofty], "{n}");
    }
}

#[test]
fn m4a_without_a_tag_date_reads_the_movie_header() {
    let d = scratch_dir("read_m4a_header").expect("dir");
    let t = unix_utc(2025, 1, 5, 22, 7, 23);
    write(
        &d,
        "x.m4a",
        &isobmff::mp4(&Mp4Opts {
            brand: *b"M4A ",
            audio: true,
            ..Mp4Opts::default().with_time(t)
        }),
    )
    .expect("f");
    let r = read_dir(&d);
    assert_eq!(value(&r["x.m4a"]), MetaValue::Instant(t));
    assert_eq!(
        r["x.m4a"].attempts,
        [ReadSource::Lofty, ReadSource::NativeQuickTime]
    );
}

#[test]
fn formats_with_no_native_reader_go_to_the_exiftool_batch() {
    let d = scratch_dir("read_exiftool_only").expect("dir");
    write(&d, "x.gif", &images::gif(Some("2020-02-03T04:05:06"))).expect("f");
    write(&d, "plain.gif", &images::gif(None)).expect("f");
    write(&d, "x.bmp", &images::bmp()).expect("f");
    write(&d, "x.avi", &media::avi(Some("Mon Feb 03 04:05:06 2020"))).expect("f");
    write(
        &d,
        "x.mkv",
        &media::mkv(
            "matroska",
            Some(media::mkv_date_ns(unix_utc(2020, 2, 3, 4, 5, 6))),
        ),
    )
    .expect("f");
    write(&d, "x.webm", &media::mkv("webm", None)).expect("f");
    write(&d, "x.aac", &media::aac()).expect("f");
    write(&d, "x.mpg", &media::mpeg()).expect("f");
    let r = read_dir(&d);
    for (n, o) in &r {
        assert_eq!(o.attempts, [ReadSource::ExifTool], "{n}");
    }
    assert_eq!(
        value(&r["x.gif"]),
        wall_val(2020, 2, 3, 4, 5, 6),
        "GIF holds its date in XMP CreateDate"
    );
    assert!(r["plain.gif"].date.is_none() && r["plain.gif"].error.is_none());
    assert!(r["x.bmp"].date.is_none() && r["x.bmp"].error.is_none());
    assert_eq!(value(&r["x.avi"]), wall_val(2020, 2, 3, 4, 5, 6));
    assert_eq!(
        value(&r["x.mkv"]),
        MetaValue::Instant(unix_utc(2020, 2, 3, 4, 5, 6)),
        "Matroska dates are UTC"
    );
    assert!(r["x.webm"].date.is_none() && r["x.webm"].error.is_none());
    assert!(
        r["x.aac"].date.is_none() && r["x.aac"].error.is_none(),
        "AAC has no tag container"
    );
    assert!(r["x.mpg"].date.is_none());
    assert!(
        r["x.mpg"].is_unknown(),
        "an unreadable file is unknown: {:?}",
        r["x.mpg"]
    );
}

#[test]
fn without_exiftool_the_fallback_files_are_unknown_not_missing() {
    let d = scratch_dir("read_no_exiftool").expect("dir");
    write(&d, "x.gif", &images::gif(Some("2020-02-03T04:05:06"))).expect("f");
    let s = scan(&d, &ScanOptions::default(), &JobControl::new()).expect("scan");
    let o = read_all(&s.files, None, &JobControl::new()).expect("read");
    assert!(o[0].is_unknown());
    assert!(o[0].error.as_deref().is_some_and(|e| e.contains("ExifTool")));
}

#[test]
fn the_batch_read_handles_more_than_one_chunk_in_order() {
    let d = scratch_dir("read_batch").expect("dir");
    for i in 0..450 {
        let date = format!("20{:02}-02-03T04:05:06", 10 + i % 15);
        write(&d, &format!("f{i:03}.gif"), &images::gif(Some(&date))).expect("f");
    }
    let r = read_dir(&d);
    assert_eq!(r.len(), 450);
    for i in 0..450 {
        let y = 2010 + i % 15;
        assert_eq!(
            value(&r[&format!("f{i:03}.gif")]),
            wall_val(y, 2, 3, 4, 5, 6),
            "file {i}"
        );
    }
}

#[test]
fn exiftool_reads_vietnamese_names_in_nfc_and_nfd_and_paths_over_260_characters() {
    let d = scratch_dir("read_unicode_long").expect("dir");
    let nfc = "Ảnh đẹp Hà Nội.gif";
    let nfd = "A\u{0309}nh đẹp Ha\u{0300} Nội 2.gif";
    let gif = images::gif(Some("2020-02-03T04:05:06"));
    write(&d, nfc, &gif).expect("nfc");
    write(&d, nfd, &gif).expect("nfd");
    let mut rel = String::new();
    while d.to_string_lossy().len() + rel.len() < 320 {
        rel.push_str("very_long_folder_name_segment/");
    }
    let long = write(&d, &format!("{rel}long.gif"), &gif).expect("long");
    assert!(long.to_string_lossy().len() > 260);
    let r = read_dir(&d);
    assert_eq!(r.len(), 3);
    for (n, o) in &r {
        assert_eq!(o.error, None, "{n}");
        assert_eq!(
            o.date.as_ref().map(|m| m.value),
            Some(wall_val(2020, 2, 3, 4, 5, 6)),
            "{n}"
        );
    }
}

#[test]
fn cancel_stops_the_read() {
    let d = scratch_dir("read_cancel").expect("dir");
    write(&d, "a.jpg", &images::jpeg(None, None)).expect("f");
    let s = scan(&d, &ScanOptions::default(), &JobControl::new()).expect("scan");
    let ctl = JobControl::new();
    ctl.cancel();
    assert!(matches!(
        read_all(&s.files, None, &ctl),
        Err(retime_core::Error::Cancelled)
    ));
}

#[test]
fn meta_values_convert_with_the_chosen_zone() {
    let zone = time::Zone::named("Asia/Ho_Chi_Minh").expect("zone");
    let wall = MetaValue::Wall {
        wall: w(2025, 1, 5, 22, 7, 23),
        offset_seconds: None,
    };
    assert_eq!(
        wall.instant_in(&zone).expect("ok"),
        Some(unix_utc(2025, 1, 5, 15, 7, 23))
    );
    let with_off = MetaValue::Wall {
        wall: w(2025, 1, 5, 22, 7, 23),
        offset_seconds: Some(9 * 3600),
    };
    assert_eq!(
        with_off.instant_in(&zone).expect("ok"),
        Some(unix_utc(2025, 1, 5, 13, 7, 23))
    );
    assert_eq!(MetaValue::Year(2020).instant_in(&zone).expect("ok"), None);
    let inst = MetaValue::Instant(unix_utc(2025, 1, 5, 15, 7, 23));
    assert_eq!(inst.wall_in(&zone).expect("ok"), Some(w(2025, 1, 5, 22, 7, 23)));
}
