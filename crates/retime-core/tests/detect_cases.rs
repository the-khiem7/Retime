//! The 121 detection cases of the pattern table: one per example of DET-15 and DET-16, the
//! examples of the pattern table, and real-world names and traps (Phase 1 gate, TST-2).
//! Each row is (group, file name, expected result text, expected winning pattern id or "").

use retime_core::detect::{detect, DetectContext, Detection, ParsedDate};
use retime_core::patterns::PatternSet;
use retime_core::time;

type Case = (&'static str, &'static str, &'static str, &'static str);

const CASES: &[Case] = &[
    (
        "table",
        "IMG20250105220012.jpg",
        "2025-01-05 22:00:12",
        "prefixed-compact",
    ),
    (
        "table",
        "VID20231226211714.mp4",
        "2023-12-26 21:17:14",
        "prefixed-compact",
    ),
    (
        "table",
        "VID_20220130_220908.mp4",
        "2022-01-30 22:09:08",
        "prefixed-underscore",
    ),
    (
        "table",
        "PXL_20250105_220723456.mp4",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "table",
        "20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "table",
        "20250105_220723(1).jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    ("table", "20250105220723.jpg", "2025-01-05 22:07:23", "compact-14"),
    (
        "table",
        "2025-01-05_22.07.23.jpg",
        "2025-01-05 22:07:23",
        "dashed-dot",
    ),
    (
        "table",
        "Screenshot 2025-06-29 020900.png",
        "2025-06-29 02:09:00",
        "screenshot-space",
    ),
    (
        "table",
        "Screenshot 2025-06-29 020900 (1).png",
        "2025-06-29 02:09:00",
        "screenshot-space",
    ),
    (
        "table",
        "Screenshot_2025-06-29-02-09-00-123_com.app.png",
        "2025-06-29 02:09:00",
        "screenshot-dashed",
    ),
    (
        "table",
        "Screenshot_20250629-020900.png",
        "2025-06-29 02:09:00",
        "screenshot-compact",
    ),
    (
        "table",
        "WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg",
        "2025-09-08 16:29:32",
        "whatsapp-image",
    ),
    (
        "table",
        "retouch_2025092312491695.jpg",
        "2025-09-23 12:49:16",
        "retouch",
    ),
    (
        "table",
        "photo_2025-01-05_22-07-23.jpg",
        "2025-01-05 22:07:23",
        "telegram",
    ),
    (
        "table",
        "DJI_20250105220723_0001_D.JPG",
        "2025-01-05 22:07:23",
        "dji",
    ),
    (
        "table",
        "mmexport1736114843000.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-prefixed",
    ),
    (
        "table",
        "Snapchat-1736114843.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-s-prefixed",
    ),
    (
        "table",
        "IMG_1736114843000_999.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-bare",
    ),
    (
        "table",
        "IMG-20250105-WA0001.jpg",
        "date-only 2025-01-05",
        "whatsapp-classic",
    ),
    (
        "table",
        "WhatsApp Image 2025-09-08.jpeg",
        "date-only 2025-09-08",
        "whatsapp-image-date",
    ),
    (
        "DET-15",
        "PXL_20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "DET-15",
        "IMG20250923080339.heic",
        "2025-09-23 08:03:39",
        "prefixed-compact",
    ),
    (
        "DET-15",
        "VID20250105215316.mp4",
        "2025-01-05 21:53:16",
        "prefixed-compact",
    ),
    (
        "DET-15",
        "VID20250922170304.mp4",
        "2025-09-22 17:03:04",
        "prefixed-compact",
    ),
    ("DET-15", "2025-02-30_10.00.00.jpg", "InvalidDate", ""),
    ("DET-15", "20251301_000000.jpg", "InvalidDate", ""),
    ("DET-15", "20250229_120000.jpg", "InvalidDate", ""),
    (
        "DET-15",
        "20240229_120000.jpg",
        "2024-02-29 12:00:00",
        "compact-underscore",
    ),
    ("DET-15", "20250105_226000.jpg", "InvalidDate", ""),
    ("DET-15", "00000105_220723.jpg", "InvalidDate", ""),
    ("DET-15", "2025010522.jpg", "NoPattern", ""),
    ("DET-15", "holiday.jpg", "NoPattern", ""),
    ("DET-15", "12345678901234567.jpg", "NoPattern", ""),
    (
        "DET-16",
        "Screenshot_20250629-020900.png",
        "2025-06-29 02:09:00",
        "screenshot-compact",
    ),
    (
        "DET-16",
        "IMG20250105220012.jpg",
        "2025-01-05 22:00:12",
        "prefixed-compact",
    ),
    (
        "DET-16",
        "WhatsApp Image 2025-09-08 at 16.29.32.jpeg",
        "2025-09-08 16:29:32",
        "whatsapp-image",
    ),
    (
        "camera",
        "IMG_20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "img_20250105_220723.JPG",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "IMG_20250105_220723 (1).jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "IMG_20250105_220723-edited.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "IMG_20250105_220723~2.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "IMG_20250105_220723_123.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "MVIMG_20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "PXL_20250105_220723456.NIGHT.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "PXL_20250105_220723456~2.mp4",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "VID_20250105_220723.mp4",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "camera",
        "20250105_220723_HDR.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20250105_220723-edited.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20250105_220723~2.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20250105-220723.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20250105_220723.jpg.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "IMG_20250105220723.jpg",
        "2025-01-05 22:07:23",
        "compact-14",
    ),
    (
        "camera",
        "VID-20250105220723.mp4",
        "2025-01-05 22:07:23",
        "compact-14",
    ),
    (
        "camera",
        "2025-01-05 22.07.23.jpg",
        "2025-01-05 22:07:23",
        "dashed-dot",
    ),
    (
        "camera",
        "2025_01_05_22.07.23.jpg",
        "2025-01-05 22:07:23",
        "dashed-dot",
    ),
    (
        "camera",
        "2025-01-05_22.07.23 (1).jpg",
        "2025-01-05 22:07:23",
        "dashed-dot",
    ),
    (
        "camera",
        "DJI_20250105220723_0001_D.MP4",
        "2025-01-05 22:07:23",
        "dji",
    ),
    (
        "camera",
        "DJI_20250105220723_0001.JPG",
        "2025-01-05 22:07:23",
        "dji",
    ),
    (
        "camera",
        "Zalo_20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20250105_220723_to_20250106_080000.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "a.b.20250105_220723.mp4",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20250105_220723",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "camera",
        "20000229_120000.jpg",
        "2000-02-29 12:00:00",
        "compact-underscore",
    ),
    (
        "camera",
        "19700101_000000.jpg",
        "1970-01-01 00:00:00",
        "compact-underscore",
    ),
    (
        "messenger",
        "WhatsApp Video 2025-09-08 at 16.29.32.mp4",
        "2025-09-08 16:29:32",
        "whatsapp-image",
    ),
    (
        "messenger",
        "whatsapp image 2025-09-08 at 16.29.32 (1).jpeg",
        "2025-09-08 16:29:32",
        "whatsapp-image",
    ),
    (
        "messenger",
        "WhatsApp Image 2025-09-08 at 4.29.32 PM.jpeg",
        "date-only 2025-09-08",
        "whatsapp-image-date",
    ),
    (
        "messenger",
        "WhatsApp Video 2025-09-08.mp4",
        "date-only 2025-09-08",
        "whatsapp-image-date",
    ),
    (
        "messenger",
        "IMG-20250105-WA0001 (1).jpg",
        "date-only 2025-01-05",
        "whatsapp-classic",
    ),
    (
        "messenger",
        "VID-20250105-WA0003.mp4",
        "date-only 2025-01-05",
        "whatsapp-classic",
    ),
    (
        "messenger",
        "photo_2025-01-05_22-07-23 (2).jpg",
        "2025-01-05 22:07:23",
        "telegram",
    ),
    (
        "messenger",
        "video_2025-01-05_22-07-23.mp4",
        "2025-01-05 22:07:23",
        "telegram",
    ),
    (
        "messenger",
        "mmexport1736114843000.mp4",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-prefixed",
    ),
    (
        "messenger",
        "FB_IMG_1736114843000.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-prefixed",
    ),
    (
        "messenger",
        "wx_camera_1736114843000.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-prefixed",
    ),
    (
        "messenger",
        "Snapchat-1736114843000.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-prefixed",
    ),
    (
        "messenger",
        "FB_IMG_1736114843.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-s-prefixed",
    ),
    (
        "messenger",
        "1736114843000.jpg",
        "epoch 1736114843 = 2025-01-05 22:07:23Z",
        "epoch-ms-bare",
    ),
    (
        "messenger",
        "Screenshot_2025-06-29-02-09-00.png",
        "2025-06-29 02:09:00",
        "screenshot-dashed",
    ),
    (
        "messenger",
        "screenshot 2025-06-29 020900.png",
        "2025-06-29 02:09:00",
        "screenshot-space",
    ),
    (
        "messenger",
        "Screenshot_20250629-020900_Chrome.jpg",
        "2025-06-29 02:09:00",
        "screenshot-compact",
    ),
    (
        "unicode",
        "Ảnh 20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "unicode",
        "Hà Nội 2025-01-05_22.07.23.jpg",
        "2025-01-05 22:07:23",
        "dashed-dot",
    ),
    (
        "unicode",
        "Kỷ niệm Đà Lạt IMG_20250105_220723.jpg",
        "2025-01-05 22:07:23",
        "prefixed-underscore",
    ),
    (
        "unicode",
        "Chụp màn hình_20250105_220723.png",
        "2025-01-05 22:07:23",
        "compact-underscore",
    ),
    (
        "unicode",
        "Ảnh chụp màn hình 2025-06-29 020900.png",
        "NoPattern",
        "",
    ),
    (
        "unicode",
        "IMG_２０２５０１０５_２２０７２３.jpg",
        "NoPattern",
        "",
    ),
    ("unicode", "IMG_٢٠٢٥٠١٠٥_٢٢٠٧٢٣.jpg", "NoPattern", ""),
    ("trap", "IMG_20991231_235959.jpg", "OutOfRange", ""),
    ("trap", "IMG_19691231_235959.jpg", "OutOfRange", ""),
    ("trap", "20250230_120000.jpg", "InvalidDate", ""),
    ("trap", "20250431_120000.jpg", "InvalidDate", ""),
    ("trap", "20250105_240000.jpg", "InvalidDate", ""),
    ("trap", "20250105_220760.jpg", "InvalidDate", ""),
    ("trap", "21000229_120000.jpg", "InvalidDate", ""),
    ("trap", "mmexport0999999999999.jpg", "OutOfRange", ""),
    ("trap", "mmexport9999999999999.jpg", "OutOfRange", ""),
    ("trap", "0912345678.jpg", "NoPattern", ""),
    ("trap", "1736114843.jpg", "NoPattern", ""),
    ("trap", "84912345678901.jpg", "InvalidDate", ""),
    ("trap", "99991231235959.jpg", "OutOfRange", ""),
    (
        "trap",
        "1234567890123.jpg",
        "epoch 1234567890 = 2009-02-13 23:31:30Z",
        "epoch-ms-bare",
    ),
    ("trap", "8934567890123.jpg", "OutOfRange", ""),
    ("trap", "ſcreenshot 2025-06-29 020900.png", "NoPattern", ""),
    ("trap", "12345678901234.jpg", "InvalidDate", ""),
    ("trap", "123456789012345.jpg", "NoPattern", ""),
    ("trap", "received_1234567890123456.jpeg", "NoPattern", ""),
    ("trap", "IMG_2025010522072300.jpg", "NoPattern", ""),
    ("trap", "IMG20250105220012123.jpg", "NoPattern", ""),
    ("trap", "IMG_20250105_2207231234.jpg", "NoPattern", ""),
    ("trap", "20250105_220723123.jpg", "NoPattern", ""),
    ("trap", "BURST20250105220723123_COVER.jpg", "NoPattern", ""),
    ("trap", "GOPR0001.JPG", "NoPattern", ""),
    ("trap", "GX010001.MP4", "NoPattern", ""),
    ("trap", "holiday 2025.jpg", "NoPattern", ""),
    ("gap", "WIN_20250105_22_07_23_Pro.jpg", "NoPattern", ""),
    ("gap", "Screenshot 2025-06-29 at 14.30.05.png", "NoPattern", ""),
    ("gap", "signal-2025-01-05-22-07-23-123.jpg", "NoPattern", ""),
    ("gap", "2025-01-05 22-07-23.mkv", "NoPattern", ""),
    ("gap", "05-01-2025_22.07.23.jpg", "NoPattern", ""),
];

fn text(d: &Detection) -> String {
    match &d.result {
        Ok(ParsedDate::Local(w)) => time::format_display(*w),
        Ok(ParsedDate::Instant(t)) => {
            let w = time::utc_wall(*t).expect("instant in range");
            format!("epoch {t} = {}Z", time::format_display(w))
        }
        Ok(ParsedDate::DateOnly(d)) => format!("date-only {:04}-{:02}-{:02}", d.year(), d.month(), d.day()),
        Err(r) => r.as_str().to_string(),
    }
}

fn winner_id(d: &Detection) -> &str {
    d.winner().map_or("", |c| c.pattern_id.as_str())
}

#[test]
fn the_table_has_121_cases() {
    assert_eq!(CASES.len(), 121);
}

#[test]
fn all_121_cases_pass() {
    let set = PatternSet::builtin();
    let ctx = DetectContext::default();
    let mut failures = Vec::new();
    for (group, name, expect, winner) in CASES {
        let d = detect(&set, name, &ctx);
        let got = text(&d);
        let got_winner = winner_id(&d);
        if got != *expect || got_winner != *winner {
            failures.push(format!(
                "[{group}] {name}: expected '{expect}' by '{winner}', got '{got}' by '{got_winner}'"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases failed:\n{}",
        failures.len(),
        CASES.len(),
        failures.join("\n")
    );
}

#[test]
fn no_candidate_starts_or_ends_inside_a_digit_run() {
    let set = PatternSet::builtin();
    let ctx = DetectContext::default();
    let mut checked = 0;
    for (_, name, _, _) in CASES {
        let stem = retime_core::kinds::stem_of(name);
        for c in detect(&set, name, &ctx).candidates {
            let before = stem[..c.start].chars().last();
            let after = stem[c.start + c.matched.len()..].chars().next();
            assert!(
                !before.is_some_and(|ch| ch.is_ascii_digit()),
                "{name}: digit before {}",
                c.matched
            );
            assert!(
                !after.is_some_and(|ch| ch.is_ascii_digit()),
                "{name}: digit after {}",
                c.matched
            );
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} candidates were checked");
}

#[test]
fn adjacent_tokens_sharing_a_boundary_are_both_found() {
    let d = detect(
        &PatternSet::builtin(),
        "20250105_220723_20250106_080000.jpg",
        &DetectContext::default(),
    );
    let found: Vec<&str> = d
        .candidates
        .iter()
        .filter(|c| c.pattern_id == "compact-underscore")
        .map(|c| c.matched.as_str())
        .collect();
    assert_eq!(found, ["20250105_220723", "20250106_080000"]);
    assert_eq!(
        text(&d),
        "2025-01-05 22:07:23",
        "the earlier position wins the tie"
    );
}

#[test]
fn the_winner_is_the_longest_span_then_table_order_then_position() {
    let set = PatternSet::builtin();
    let ctx = DetectContext::default();
    // Longest span: the prefixed pattern beats the bare numeric one on the same digits.
    let d = detect(&set, "IMG20250105220012.jpg", &ctx);
    assert_eq!(winner_id(&d), "prefixed-compact");
    assert!(
        d.candidates.iter().any(|c| c.pattern_id == "compact-14"),
        "the bare pattern is still a candidate"
    );
    // Date and time beats date only on the same name.
    let d = detect(&set, "WhatsApp Image 2025-09-08 at 16.29.32.jpeg", &ctx);
    assert_eq!(winner_id(&d), "whatsapp-image");
    assert!(d.candidates.iter().any(|c| c.pattern_id == "whatsapp-image-date"));
}

#[test]
fn year_range_is_1970_to_current_year_plus_one() {
    let ctx = DetectContext::default();
    assert_eq!(ctx.max_year, time::current_year() + 1);
    let set = PatternSet::builtin();
    let at = |y: i32| format!("{y:04}0615_120000.jpg");
    assert_eq!(text(&detect(&set, &at(1970), &ctx)), "1970-06-15 12:00:00");
    assert_eq!(text(&detect(&set, &at(1969), &ctx)), "OutOfRange");
    assert_eq!(
        text(&detect(&set, &at(ctx.max_year), &ctx)),
        format!("{}-06-15 12:00:00", ctx.max_year)
    );
    assert_eq!(text(&detect(&set, &at(ctx.max_year + 1), &ctx)), "OutOfRange");
    assert_eq!(
        text(&detect(&set, &at(0), &ctx)),
        "InvalidDate",
        "year 0000 is invalid, not out of range"
    );
}

#[test]
fn year_range_follows_the_context() {
    let set = PatternSet::builtin();
    let ctx = DetectContext { max_year: 2030 };
    assert_eq!(
        text(&detect(&set, "20301231_235959.jpg", &ctx)),
        "2030-12-31 23:59:59"
    );
    assert_eq!(text(&detect(&set, "20310101_000000.jpg", &ctx)), "OutOfRange");
}

#[test]
fn calendar_is_checked_before_the_year_range() {
    let set = PatternSet::builtin();
    let ctx = DetectContext::default();
    assert_eq!(text(&detect(&set, "99991331_120000.jpg", &ctx)), "InvalidDate");
    assert_eq!(text(&detect(&set, "19690230_120000.jpg", &ctx)), "InvalidDate");
}

#[test]
fn leap_years_follow_the_gregorian_rule() {
    let set = PatternSet::builtin();
    let ctx = DetectContext::default();
    assert_eq!(
        text(&detect(&set, "20240229_120000.jpg", &ctx)),
        "2024-02-29 12:00:00"
    );
    assert_eq!(text(&detect(&set, "20250229_120000.jpg", &ctx)), "InvalidDate");
    assert_eq!(
        text(&detect(&set, "20000229_120000.jpg", &ctx)),
        "2000-02-29 12:00:00"
    );
    assert_eq!(text(&detect(&set, "21000229_120000.jpg", &ctx)), "InvalidDate");
}

#[test]
fn epoch_range_starts_at_one_billion_seconds_and_ends_with_the_newest_year() {
    let set = PatternSet::builtin();
    let ctx = DetectContext { max_year: 2030 };
    assert_eq!(
        text(&detect(&set, "mmexport1000000000000.jpg", &ctx)),
        "epoch 1000000000 = 2001-09-09 01:46:40Z"
    );
    assert_eq!(
        text(&detect(&set, "mmexport0999999999999.jpg", &ctx)),
        "OutOfRange"
    );
    // 2031-01-01 00:00:00 UTC is 1924992000.
    assert_eq!(
        text(&detect(&set, "mmexport1924991999000.jpg", &ctx)),
        "epoch 1924991999 = 2030-12-31 23:59:59Z"
    );
    assert_eq!(
        text(&detect(&set, "mmexport1924992000000.jpg", &ctx)),
        "OutOfRange"
    );
    assert_eq!(
        text(&detect(&set, "Snapchat-1000000000.jpg", &ctx)),
        "epoch 1000000000 = 2001-09-09 01:46:40Z"
    );
}

#[test]
fn custom_pattern_beats_a_built_in_with_the_same_span() {
    use retime_core::patterns::CustomPattern;
    let body = "(?P<year>[0-9]{4})(?P<mon>[0-9]{2})(?P<day>[0-9]{2})_(?P<hour>[0-9]{2})(?P<minute>[0-9]{2})(?P<second>[0-9]{2})";
    let set = PatternSet::with_custom(&[CustomPattern::new("mine", "Mine", body)]).expect("set");
    let d = detect(&set, "20250105_220723.jpg", &DetectContext::default());
    assert_eq!(winner_id(&d), "mine");
    assert_eq!(text(&d), "2025-01-05 22:07:23");
    assert!(d.candidates.iter().any(|c| c.pattern_id == "compact-underscore"));
}

#[test]
fn custom_pattern_live_test_reports_date_or_reason_per_sample() {
    use retime_core::detect::{test_custom_pattern, FailReason};
    use retime_core::patterns::CustomPattern;
    let custom = CustomPattern::new(
        "cam",
        "Camera",
        "CAM(?P<y>[0-9]{4})-(?P<M>[0-9]{2})-(?P<d>[0-9]{2})@(?P<h>[0-9]{2})h(?P<m>[0-9]{2})m(?P<s>[0-9]{2})s",
    );
    let samples = [
        "CAM2025-01-05@22h07m23s.jpg",
        "CAM2025-02-30@22h07m23s.jpg",
        "CAM1960-01-05@22h07m23s.jpg",
        "other.jpg",
    ];
    let r = test_custom_pattern(&custom, &samples, &DetectContext::default()).expect("pattern compiles");
    assert_eq!(r.len(), 4);
    assert_eq!(r[0].matched.as_deref(), Some("CAM2025-01-05@22h07m23s"));
    assert_eq!(r[0].outcome.map(|p| matches!(p, ParsedDate::Local(_))), Ok(true));
    assert_eq!(r[1].outcome.err(), Some(FailReason::InvalidDate));
    assert_eq!(r[2].outcome.err(), Some(FailReason::OutOfRange));
    assert_eq!(r[3].outcome.err(), Some(FailReason::NoPattern));
    assert!(r[3].matched.is_none());
    let bad = CustomPattern::new("bad", "", "(?P<year>[0-9]{4})");
    assert!(test_custom_pattern(&bad, &["x"], &DetectContext::default()).is_err());
}

#[test]
fn stem_is_the_name_without_the_last_extension_only() {
    let d = detect(
        &PatternSet::builtin(),
        "a.b.20250105_220723.mp4",
        &DetectContext::default(),
    );
    assert_eq!(text(&d), "2025-01-05 22:07:23");
    // The text after the last dot is the extension, not part of the stem.
    let d = detect(
        &PatternSet::builtin(),
        "holiday.20250105_220723",
        &DetectContext::default(),
    );
    assert_eq!(d.reason(), Some(retime_core::detect::FailReason::NoPattern));
}
