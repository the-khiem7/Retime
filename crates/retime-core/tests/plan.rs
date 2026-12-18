//! Phase 2 gate: plan rules (SEL-1 to SEL-6, DET-13, TZ-4, PRV-2, PRV-4) and the whole chain on
//! generated fixtures.

use jiff::civil::Date;
use retime_core::detect::{detect, DetectContext, FailReason};
use retime_core::job::JobControl;
use retime_core::kinds::{capability_of, Engine};
use retime_core::patterns::{PatternSet, Precision};
use retime_core::pipeline::{plan_folder, PipelineOptions};
use retime_core::plan::{
    plan_row, BogusReason, PlanOptions, PlanRow, RowStatus, SelectionRule, TimeSource, COPY_STAMP_WINDOW,
};
use retime_core::read::{MetaDate, MetaValue, ReadOutcome, ReadSource};
use retime_core::scan::ScannedFile;
use retime_core::time::{self, DstWarning, Zone};
use retime_fixtures::{
    images, isobmff, media, scratch_dir, set_file_times, set_hidden, util::unix_utc, write, ExifDates,
    Mp4Opts,
};
use std::path::PathBuf;

fn hcm() -> Zone {
    Zone::named("Asia/Ho_Chi_Minh").expect("zone")
}

fn opts(zone: Zone, file_times: bool) -> PlanOptions {
    PlanOptions {
        zone,
        set_file_times: file_times,
    }
}

/// A scanned file with chosen file system times (far from any test date unless set).
fn file(name: &str, hidden: bool, created: i64, modified: i64) -> ScannedFile {
    let cap = capability_of(name).expect("supported name");
    let stem = retime_core::kinds::stem_of(name).to_string();
    ScannedFile {
        path: PathBuf::from(format!("C:\\plan\\{name}")),
        name: name.to_string(),
        stem,
        ext: name.rsplit('.').next().unwrap_or("").to_ascii_lowercase(),
        named_ext: None,
        capability: cap,
        hidden,
        size: 1,
        created: Some(created),
        modified: Some(modified),
    }
}

const FAR: i64 = 1_600_000_000;

fn read_of(value: Option<MetaValue>) -> ReadOutcome {
    ReadOutcome {
        date: value.map(|v| MetaDate {
            value: v,
            raw: String::new(),
            field: "DateTimeOriginal".into(),
            source: ReadSource::NomExif,
        }),
        error: None,
        attempts: vec![ReadSource::NomExif],
    }
}

fn wall(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> MetaValue {
    MetaValue::Wall {
        wall: time::wall(y, mo, d, h, mi, s).expect("wall"),
        offset_seconds: None,
    }
}

fn row_with(name: &str, read: &ReadOutcome, f: Option<ScannedFile>, o: &PlanOptions) -> PlanRow {
    let f = f.unwrap_or_else(|| file(name, false, FAR, FAR));
    let det = detect(&PatternSet::builtin(), name, &DetectContext::default());
    plan_row(&f, det, read, o).expect("row")
}

fn row(name: &str, cur: Option<MetaValue>) -> PlanRow {
    row_with(name, &read_of(cur), None, &opts(hcm(), true))
}

const NAME: &str = "IMG_20250105_220723.jpg";

#[test]
fn missing_date_is_ready_and_selected() {
    let r = row(NAME, None);
    assert_eq!(r.status, RowStatus::Ready);
    assert_eq!(r.rule, SelectionRule::Missing);
    assert!(r.selectable && r.selected);
    assert_eq!(r.delta_seconds, None);
    assert_eq!(r.engine, Engine::ExifTool);
}

#[test]
fn unreadable_file_is_unknown_and_follows_the_missing_rule() {
    let read = ReadOutcome {
        date: None,
        error: Some("File format error".into()),
        attempts: vec![ReadSource::ExifTool],
    };
    let r = row_with(NAME, &read, None, &opts(hcm(), true));
    assert_eq!(r.rule, SelectionRule::Unknown);
    assert_eq!(r.status, RowStatus::Ready);
    assert!(r.selected);
    assert!(
        r.warnings
            .iter()
            .any(|w| w.contains("unknown") && w.contains("File format error")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn valid_different_date_is_flagged_and_not_selected() {
    let r = row(NAME, Some(wall(2025, 1, 5, 22, 7, 24)));
    assert_eq!(r.status, RowStatus::Flagged);
    assert_eq!(r.rule, SelectionRule::ValidDiffers);
    assert!(r.selectable);
    assert!(!r.selected);
    // Name 22:07:23 in +07:00, metadata 22:07:24 in the same zone: the name is 1 second earlier.
    assert_eq!(r.delta_seconds, Some(-1));
    assert!(r.is_mismatched());
}

#[test]
fn equality_has_zero_tolerance_and_fractions_are_truncated_before_the_row() {
    let eq = row(NAME, Some(wall(2025, 1, 5, 22, 7, 23)));
    assert_eq!(eq.status, RowStatus::Unchanged);
    assert_eq!(eq.rule, SelectionRule::Unchanged);
    assert!(!eq.selectable && !eq.selected, "SEL-3");
    assert_eq!(eq.delta_seconds, Some(0));
    assert!(!eq.is_mismatched());
    // One second away is a difference, not a match (RTM-D27).
    assert_eq!(
        row(NAME, Some(wall(2025, 1, 5, 22, 7, 22))).status,
        RowStatus::Flagged
    );
    assert_eq!(
        row(NAME, Some(wall(2025, 1, 5, 22, 7, 24))).status,
        RowStatus::Flagged
    );
}

#[test]
fn equality_compares_instants_after_zone_conversion() {
    // 15:07:23 UTC is 22:07:23 in Ho Chi Minh City.
    let utc = MetaValue::Instant(unix_utc(2025, 1, 5, 15, 7, 23));
    assert_eq!(row(NAME, Some(utc)).status, RowStatus::Unchanged);
    // The same wall text with an explicit +09:00 offset is a different instant.
    let tokyo = MetaValue::Wall {
        wall: time::wall(2025, 1, 5, 22, 7, 23).expect("wall"),
        offset_seconds: Some(9 * 3600),
    };
    assert_eq!(row(NAME, Some(tokyo)).status, RowStatus::Flagged);
    // And a bare wall time is read in the chosen zone: equal in Ho Chi Minh, different in Berlin.
    let bare = wall(2025, 1, 5, 22, 7, 23);
    let berlin = Zone::named("Europe/Berlin").expect("zone");
    assert_eq!(
        row_with(NAME, &read_of(Some(bare)), None, &opts(berlin, true)).status,
        RowStatus::Unchanged
    );
}

#[test]
fn bogus_dates_are_selected_like_missing_ones() {
    let cases = [
        (wall(1971, 12, 31, 23, 59, 59), BogusReason::OldYear),
        (wall(1950, 6, 1, 0, 0, 0), BogusReason::OldYear),
        (MetaValue::Instant(-2_082_844_800), BogusReason::QuickTimeZero),
        (wall(1904, 1, 1, 0, 0, 0), BogusReason::QuickTimeZero),
        (MetaValue::Instant(0), BogusReason::UnixZero),
        (wall(1970, 1, 1, 0, 0, 0), BogusReason::UnixZero),
    ];
    for (v, why) in cases {
        let r = row(NAME, Some(v));
        assert_eq!(r.rule, SelectionRule::Bogus(why), "{v:?}");
        assert_eq!(r.status, RowStatus::Ready, "{v:?}");
        assert!(r.selected, "{v:?}");
    }
    // 1972 is a real year: a valid, different date.
    assert_eq!(
        row(NAME, Some(wall(1972, 1, 1, 0, 0, 0))).rule,
        SelectionRule::ValidDiffers
    );
}

#[test]
fn a_copy_stamp_near_the_file_times_is_bogus_only_when_far_from_the_name_date() {
    let name_unix = unix_utc(2025, 1, 5, 15, 7, 23); // 22:07:23 +07:00
    let stamp = unix_utc(2024, 6, 1, 10, 0, 0);
    let meta = MetaValue::Instant(stamp);
    let o = opts(hcm(), true);
    // Within 120 seconds of the modified time, and more than a day from the name date.
    let near = row_with(
        NAME,
        &read_of(Some(meta)),
        Some(file(NAME, false, FAR, stamp + COPY_STAMP_WINDOW)),
        &o,
    );
    assert_eq!(near.rule, SelectionRule::Bogus(BogusReason::CopyStamp));
    assert!(near.selected);
    // The same, near the created time instead.
    let near_created = row_with(
        NAME,
        &read_of(Some(meta)),
        Some(file(NAME, false, stamp - 5, FAR)),
        &o,
    );
    assert_eq!(near_created.rule, SelectionRule::Bogus(BogusReason::CopyStamp));
    // 121 seconds away is outside the window.
    let far = row_with(
        NAME,
        &read_of(Some(meta)),
        Some(file(NAME, false, FAR, stamp + COPY_STAMP_WINDOW + 1)),
        &o,
    );
    assert_eq!(far.rule, SelectionRule::ValidDiffers);
    // Near the file time but within one day of the name date: a real, close date, not a stamp.
    let close = MetaValue::Instant(name_unix + 3600);
    let r = row_with(
        NAME,
        &read_of(Some(close)),
        Some(file(NAME, false, FAR, name_unix + 3600)),
        &o,
    );
    assert_eq!(r.rule, SelectionRule::ValidDiffers);
    // Exactly one day apart is not "more than 1 day".
    let day = MetaValue::Instant(name_unix + 86_400);
    let r = row_with(
        NAME,
        &read_of(Some(day)),
        Some(file(NAME, false, FAR, name_unix + 86_400)),
        &o,
    );
    assert_eq!(r.rule, SelectionRule::ValidDiffers);
    let day_plus = MetaValue::Instant(name_unix + 86_401);
    let r = row_with(
        NAME,
        &read_of(Some(day_plus)),
        Some(file(NAME, false, FAR, name_unix + 86_401)),
        &o,
    );
    assert_eq!(r.rule, SelectionRule::Bogus(BogusReason::CopyStamp));
}

#[test]
fn hidden_rows_are_never_preselected_but_can_be_selected() {
    let o = opts(hcm(), true);
    let hidden_missing = row_with(NAME, &read_of(None), Some(file(NAME, true, FAR, FAR)), &o);
    assert_eq!(hidden_missing.status, RowStatus::Ready);
    assert!(hidden_missing.selectable);
    assert!(
        !hidden_missing.selected,
        "SEL-2: a hidden row is never preselected"
    );
    let mut plan = retime_core::plan::Plan {
        rows: vec![hidden_missing],
        scan_errors: vec![],
        zone_name: "x".into(),
    };
    assert_eq!(plan.selected_count(), 0);
    plan.select_all();
    assert_eq!(plan.selected_count(), 1);
}

#[test]
fn rows_without_a_date_in_the_name_are_no_match_and_not_selectable() {
    for (name, reason) in [
        ("holiday.jpg", FailReason::NoPattern),
        ("20250229_120000.jpg", FailReason::InvalidDate),
        ("99991231235959.jpg", FailReason::OutOfRange),
    ] {
        let r = row(name, None);
        assert_eq!(r.status, RowStatus::NoMatch(reason), "{name}");
        assert_eq!(r.rule, SelectionRule::NoMatch);
        assert!(!r.selectable && !r.selected, "SEL-3 {name}");
        assert!(r.name_date.is_none());
        assert!(!r.is_mismatched());
    }
}

#[test]
fn formats_without_a_writer_are_file_times_only_or_unsupported() {
    let on = row_with("20250105_220723.bmp", &read_of(None), None, &opts(hcm(), true));
    assert_eq!(on.status, RowStatus::FileTimesOnly);
    assert!(on.selectable && on.selected);
    assert_eq!(on.engine, Engine::FileTimesOnly);
    let off = row_with("20250105_220723.bmp", &read_of(None), None, &opts(hcm(), false));
    assert_eq!(off.status, RowStatus::Unsupported);
    assert!(!off.selectable && !off.selected);
    // A valid differing date on such a file is still flagged and unselected.
    let flagged = row_with(
        "20250105_220723.mkv",
        &read_of(Some(wall(2020, 2, 3, 4, 5, 6))),
        None,
        &opts(hcm(), true),
    );
    assert_eq!(flagged.status, RowStatus::FileTimesOnly);
    assert_eq!(flagged.rule, SelectionRule::ValidDiffers);
    assert!(flagged.selectable && !flagged.selected);
    // A writer-backed format is unaffected by the file times option.
    assert_eq!(
        row_with(NAME, &read_of(None), None, &opts(hcm(), false)).status,
        RowStatus::Ready
    );
}

#[test]
fn date_only_keeps_the_metadata_time_on_the_same_day() {
    let name = "IMG-20250105-WA0001.jpg";
    // Metadata 2025-01-05 09:30:00 local: same calendar day, so it already matches.
    let same_day = row(name, Some(wall(2025, 1, 5, 9, 30, 0)));
    assert_eq!(same_day.status, RowStatus::Unchanged);
    let nd = same_day.name_date.expect("name date");
    assert_eq!(nd.precision, Precision::DateOnly);
    assert_eq!(nd.time_source, TimeSource::KeptMetadataTime);
    assert_eq!(time::format_display(nd.wall), "2025-01-05 09:30:00");
    // The same day seen in the chosen zone: 2025-01-05 23:30 UTC is 06:30 on the 6th in Ho Chi Minh.
    let other_day = row(name, Some(MetaValue::Instant(unix_utc(2025, 1, 5, 23, 30, 0))));
    assert_eq!(other_day.status, RowStatus::Flagged);
    let nd = other_day.name_date.expect("name date");
    assert_eq!(nd.time_source, TimeSource::Noon);
    assert_eq!(time::format_display(nd.wall), "2025-01-05 12:00:00");
    assert!(other_day.warnings.iter().any(|w| w.contains("date only")));
}

#[test]
fn date_only_without_metadata_uses_noon_local_time() {
    let r = row("WhatsApp Image 2025-09-08.jpeg", None);
    assert_eq!(r.status, RowStatus::Ready);
    let nd = r.name_date.expect("name date");
    assert_eq!(time::format_display(nd.wall), "2025-09-08 12:00:00");
    assert_eq!(nd.unix, unix_utc(2025, 9, 8, 5, 0, 0));
    assert_eq!(nd.offset_seconds, 7 * 3600);
    assert!(r.selected);
}

#[test]
fn date_only_equals_a_day_precision_audio_tag_on_the_same_day() {
    let day = MetaValue::Day(Date::new(2025, 1, 5).expect("date"));
    assert_eq!(
        row("IMG-20250105-WA0001.m4a", Some(day)).status,
        RowStatus::Unchanged
    );
    let other = MetaValue::Day(Date::new(2025, 1, 6).expect("date"));
    assert_eq!(
        row("IMG-20250105-WA0001.m4a", Some(other)).status,
        RowStatus::Flagged
    );
    // A day-precision tag never equals a name that has a time.
    let r = row(
        "20250105_220723.mp3",
        Some(MetaValue::Day(Date::new(2025, 1, 5).expect("date"))),
    );
    assert_eq!(r.status, RowStatus::Flagged);
    assert_eq!(r.delta_seconds, None, "a day has no instant");
}

#[test]
fn epoch_names_carry_an_instant_and_show_the_chosen_zone() {
    let tokyo = Zone::named("Asia/Tokyo").expect("zone");
    let r = row_with(
        "mmexport1736114843000.jpg",
        &read_of(None),
        None,
        &opts(tokyo, true),
    );
    let nd = r.name_date.expect("name date");
    assert_eq!(nd.unix, 1_736_114_843);
    assert_eq!(time::format_display(nd.wall), "2025-01-06 07:07:23");
    assert_eq!(nd.offset_seconds, 9 * 3600);
    // The metadata instant 22:07:23 UTC equals it in any zone.
    let eq = row_with(
        "mmexport1736114843000.jpg",
        &read_of(Some(MetaValue::Instant(1_736_114_843))),
        None,
        &opts(Zone::named("Asia/Tokyo").expect("zone"), true),
    );
    assert_eq!(eq.status, RowStatus::Unchanged);
}

#[test]
fn gap_and_fold_rows_carry_a_warning() {
    let berlin = Zone::named("Europe/Berlin").expect("zone");
    let gap = row_with(
        "20250330_023000.jpg",
        &read_of(None),
        None,
        &opts(berlin.clone(), true),
    );
    assert_eq!(gap.name_date.expect("nd").dst, Some(DstWarning::Gap));
    assert_eq!(
        time::format_display(gap.name_date.expect("nd").wall),
        "2025-03-30 03:30:00"
    );
    assert!(
        gap.warnings.iter().any(|w| w.contains("gap")),
        "{:?}",
        gap.warnings
    );
    let fold = row_with(
        "20251026_023000.jpg",
        &read_of(None),
        None,
        &opts(berlin.clone(), true),
    );
    assert_eq!(fold.name_date.expect("nd").dst, Some(DstWarning::Fold));
    assert_eq!(fold.name_date.expect("nd").unix, 1_761_438_600);
    assert_eq!(fold.name_date.expect("nd").offset_seconds, 7200);
    assert!(
        fold.warnings.iter().any(|w| w.contains("twice")),
        "{:?}",
        fold.warnings
    );
    let plain = row_with("20250105_120000.jpg", &read_of(None), None, &opts(berlin, true));
    assert!(plain.warnings.is_empty());
}

#[test]
fn selection_commands_follow_sel_4() {
    let o = opts(hcm(), true);
    let rows = vec![
        row_with(NAME, &read_of(None), None, &o), // ready, selected
        row_with(
            "IMG_20250105_220724.jpg",
            &read_of(Some(wall(2020, 1, 1, 0, 0, 0))),
            None,
            &o,
        ), // flagged
        row_with(
            "IMG_20250105_220725.jpg",
            &read_of(Some(wall(2025, 1, 5, 22, 7, 25))),
            None,
            &o,
        ), // unchanged
        row_with("holiday.jpg", &read_of(None), None, &o), // no match
    ];
    let mut plan = retime_core::plan::Plan {
        rows,
        scan_errors: vec![],
        zone_name: "Asia/Ho_Chi_Minh".into(),
    };
    assert_eq!(plan.selected_count(), 1, "only the ready row is preselected");
    plan.select_all();
    assert_eq!(plan.selected_count(), 2, "select all takes selectable rows only");
    plan.select_none();
    assert_eq!(plan.selected_count(), 0);
    plan.select_flagged();
    assert_eq!(plan.selected_count(), 1);
    assert!(plan.rows[1].selected);
    plan.invert_selection();
    assert!(plan.rows[0].selected && !plan.rows[1].selected);
    assert!(
        !plan.rows[2].selected && !plan.rows[3].selected,
        "unselectable rows stay out"
    );
    assert!(plan.toggle(1));
    assert!(!plan.toggle(1));
    assert!(!plan.toggle(2), "an unchanged row cannot be toggled on");
    assert!(!plan.toggle(3));
    assert!(!plan.toggle(99));
}

#[test]
fn summary_counts_follow_prv_4() {
    let o = opts(hcm(), false);
    let rows = vec![
        row_with(NAME, &read_of(None), None, &o),
        row_with("holiday.jpg", &read_of(None), None, &o),
        row_with("20250229_120000.jpg", &read_of(None), None, &o),
        row_with("99991231235959.jpg", &read_of(None), None, &o),
        row_with("20250105_220723.bmp", &read_of(None), None, &o),
    ];
    let plan = retime_core::plan::Plan {
        rows,
        scan_errors: vec![],
        zone_name: String::new(),
    };
    let s = plan.summary();
    assert_eq!(s.total, 5);
    assert_eq!(s.ok, 2, "valid detections: the jpg and the bmp");
    assert_eq!(s.no_match, 3);
    assert_eq!((s.no_pattern, s.invalid_date, s.out_of_range), (1, 1, 1));
    assert_eq!(s.unsupported, 1);
    assert_eq!((s.skipped, s.failed), (0, 0));
}

// ---------------------------------------------------------------------------------------------
// The whole chain on generated files.

fn by_name<'a>(rows: &'a [PlanRow], name: &str) -> &'a PlanRow {
    rows.iter()
        .find(|r| r.file.name == name)
        .unwrap_or_else(|| panic!("no row {name}"))
}

#[test]
fn the_chain_plans_missing_bogus_equal_and_differing_dates_and_hidden_rows() {
    let d = scratch_dir("plan_chain").expect("dir");
    // Images (ExifTool-free reads).
    write(
        &d,
        "IMG_20250105_220723.jpg",
        &images::jpeg(Some(&ExifDates::all("2020:02:03 04:05:06")), None),
    )
    .expect("f");
    write(&d, "IMG_20250105_220724.jpg", &images::jpeg(None, None)).expect("f");
    write(
        &d,
        "IMG_20250105_220725.jpg",
        &images::jpeg(Some(&ExifDates::all("2025:01:05 22:07:25")), None),
    )
    .expect("f");
    write(&d, "holiday.jpg", &images::jpeg(None, None)).expect("f");
    // Video: a QuickTime zero, an equal date, a differing date.
    let t = unix_utc(2025, 1, 5, 15, 7, 23);
    write(
        &d,
        "VID_20250105_220723.mp4",
        &isobmff::mp4(&Mp4Opts {
            created: -2_082_844_800,
            modified: -2_082_844_800,
            ..Mp4Opts::default()
        }),
    )
    .expect("f");
    write(
        &d,
        "VID_20250105_220723.mov",
        &isobmff::mp4(&Mp4Opts::default().with_time(t)),
    )
    .expect("f");
    write(
        &d,
        "VID_20250105_220724.mov",
        &isobmff::mp4(&Mp4Opts::default().with_time(t - 86_400 * 30)),
    )
    .expect("f");
    // Fallback reads and no-writer formats.
    write(&d, "20250105_220723.gif", &images::gif(None)).expect("f");
    write(
        &d,
        "20250105_220724.gif",
        &images::gif(Some("2025-01-05T22:07:24")),
    )
    .expect("f");
    write(&d, "20250105_220723.bmp", &images::bmp()).expect("f");
    write(
        &d,
        "20250105_220723.mkv",
        &media::mkv(
            "matroska",
            Some(media::mkv_date_ns(unix_utc(2020, 2, 3, 4, 5, 6))),
        ),
    )
    .expect("f");
    write(&d, "20250105_220723.mpg", &media::mpeg()).expect("f");
    // A hidden file.
    let hid = write(&d, "IMG_20250105_220726.jpg", &images::jpeg(None, None)).expect("f");
    set_hidden(&hid).expect("attrib");
    // A copy stamp: metadata within 120 s of the file's modified time.
    let stamp = write(
        &d,
        "IMG_20250105_220727.jpg",
        &images::jpeg(Some(&ExifDates::all("2024:06:01 10:00:00")), None),
    )
    .expect("f");
    let stamp_unix = unix_utc(2024, 6, 1, 3, 0, 0); // 10:00:00 in +07:00
    set_file_times(&stamp, stamp_unix, stamp_unix + 30).expect("times");

    let po = PipelineOptions::new(hcm());
    assert!(
        po.exiftool.is_some(),
        "ExifTool must be fetched for the read fallback tests"
    );
    let plan = plan_folder(&d, &po, &JobControl::new()).expect("plan");
    let rows = &plan.rows;
    assert_eq!(rows.len(), 14);
    assert!(plan.scan_errors.is_empty());

    let r = by_name(rows, "IMG_20250105_220723.jpg");
    assert_eq!(
        (r.status, r.rule, r.selected),
        (RowStatus::Flagged, SelectionRule::ValidDiffers, false),
        "differing"
    );
    let r = by_name(rows, "IMG_20250105_220724.jpg");
    assert_eq!(
        (r.status, r.rule, r.selected),
        (RowStatus::Ready, SelectionRule::Missing, true),
        "missing"
    );
    let r = by_name(rows, "IMG_20250105_220725.jpg");
    assert_eq!((r.status, r.selectable), (RowStatus::Unchanged, false), "equal");
    assert_eq!(
        by_name(rows, "holiday.jpg").status,
        RowStatus::NoMatch(FailReason::NoPattern)
    );
    let r = by_name(rows, "IMG_20250105_220726.jpg");
    assert!(r.file.hidden && r.selectable && !r.selected, "hidden row");
    assert_eq!(r.rule, SelectionRule::Missing);
    let r = by_name(rows, "IMG_20250105_220727.jpg");
    assert_eq!(r.rule, SelectionRule::Bogus(BogusReason::CopyStamp));
    assert!(r.selected);

    let r = by_name(rows, "VID_20250105_220723.mp4");
    assert_eq!(r.rule, SelectionRule::Bogus(BogusReason::QuickTimeZero), "bogus");
    assert!(r.selected);
    assert_eq!(
        by_name(rows, "VID_20250105_220723.mov").status,
        RowStatus::Unchanged
    );
    let r = by_name(rows, "VID_20250105_220724.mov");
    assert_eq!(r.status, RowStatus::Flagged);
    assert!(
        r.delta_seconds.is_some_and(|x| x == 1 + 86_400 * 30),
        "{:?}",
        r.delta_seconds
    );

    let r = by_name(rows, "20250105_220723.gif");
    assert_eq!(
        (r.status, r.rule),
        (RowStatus::Ready, SelectionRule::Missing),
        "gif read via ExifTool: no date"
    );
    assert_eq!(
        by_name(rows, "20250105_220724.gif").status,
        RowStatus::Unchanged,
        "gif XMP date equals the name"
    );
    let r = by_name(rows, "20250105_220723.bmp");
    assert_eq!((r.status, r.selected), (RowStatus::FileTimesOnly, true));
    let r = by_name(rows, "20250105_220723.mkv");
    assert_eq!(
        (r.status, r.rule, r.selected),
        (RowStatus::FileTimesOnly, SelectionRule::ValidDiffers, false)
    );
    let r = by_name(rows, "20250105_220723.mpg");
    assert_eq!(r.rule, SelectionRule::Unknown);
    assert!(r.read_error.is_some() && r.selected);

    let s = plan.summary();
    assert_eq!((s.total, s.no_match, s.no_pattern), (14, 1, 1));
    assert_eq!(plan.selected_count(), 6);
}

#[test]
fn file_times_option_off_makes_no_writer_rows_unsupported() {
    let d = scratch_dir("plan_unsupported").expect("dir");
    write(&d, "20250105_220723.bmp", &images::bmp()).expect("f");
    write(&d, "20250105_220723.jpg", &images::jpeg(None, None)).expect("f");
    let mut po = PipelineOptions::new(hcm());
    po.set_file_times = false;
    let plan = plan_folder(&d, &po, &JobControl::new()).expect("plan");
    assert_eq!(
        by_name(&plan.rows, "20250105_220723.bmp").status,
        RowStatus::Unsupported
    );
    assert_eq!(
        by_name(&plan.rows, "20250105_220723.jpg").status,
        RowStatus::Ready
    );
    assert_eq!(plan.summary().unsupported, 1);
    assert_eq!(plan.selected_count(), 1);
}

#[test]
fn scan_errors_travel_into_the_plan() {
    let d = scratch_dir("plan_scan_errors").expect("dir");
    write(&d, "ok.jpg", &images::jpeg(None, None)).expect("f");
    write(&d, "locked/x.jpg", b"x").expect("f");
    let locked = d.join("locked");
    let st = std::process::Command::new("icacls")
        .arg(&locked)
        .args(["/deny", "*S-1-1-0:(RD)"])
        .output()
        .expect("icacls");
    assert!(st.status.success());
    let plan = plan_folder(&d, &PipelineOptions::new(hcm()), &JobControl::new());
    let _ = std::process::Command::new("icacls")
        .arg(&locked)
        .args(["/remove:d", "*S-1-1-0"])
        .output();
    let plan = plan.expect("plan");
    assert_eq!(plan.rows.len(), 1);
    assert_eq!(plan.scan_errors.len(), 1);
    assert!(plan.scan_errors[0].path.ends_with("locked"));
}

#[test]
fn the_plan_uses_the_chosen_zone_for_name_times() {
    let d = scratch_dir("plan_zone").expect("dir");
    write(&d, "IMG_20250105_220723.jpg", &images::jpeg(None, None)).expect("f");
    for (zone, offset) in [
        ("Asia/Ho_Chi_Minh", 7 * 3600),
        ("Europe/Berlin", 3600),
        ("America/New_York", -5 * 3600),
    ] {
        let plan = plan_folder(
            &d,
            &PipelineOptions::new(Zone::named(zone).expect("zone")),
            &JobControl::new(),
        )
        .expect("plan");
        let nd = plan.rows[0].name_date.expect("name date");
        assert_eq!(nd.offset_seconds, offset, "{zone}");
        assert_eq!(
            nd.unix,
            unix_utc(2025, 1, 5, 22, 7, 23) - i64::from(offset),
            "{zone}"
        );
        assert_eq!(plan.zone_name, zone);
    }
}

#[test]
fn cancel_stops_the_chain() {
    let d = scratch_dir("plan_cancel").expect("dir");
    write(&d, "a.jpg", b"x").expect("f");
    let ctl = JobControl::new();
    ctl.cancel();
    assert!(matches!(
        plan_folder(&d, &PipelineOptions::new(hcm()), &ctl),
        Err(retime_core::Error::Cancelled)
    ));
}
