//! Runs every DET-15 / DET-16 example plus extra real-world names and traps.
//! Prints a Markdown table (name, expected, got, winner, candidates).
use s3_patterns_time::*;

struct Case {
    group: &'static str,
    name: &'static str,
    expect: &'static str,
    winner: &'static str, // "" = no winner expected
}

const fn c(group: &'static str, name: &'static str, expect: &'static str, winner: &'static str) -> Case {
    Case { group, name, expect, winner }
}

fn cases() -> Vec<Case> {
    vec![
        // ---- examples of the pattern table (DET table, one per pattern) ----
        c("table", "IMG20250105220012.jpg", "2025-01-05 22:00:12", "prefixed-compact"),
        c("table", "VID20231226211714.mp4", "2023-12-26 21:17:14", "prefixed-compact"),
        c("table", "VID_20220130_220908.mp4", "2022-01-30 22:09:08", "prefixed-underscore"),
        c("table", "PXL_20250105_220723456.mp4", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("table", "20250105_220723.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("table", "20250105_220723(1).jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("table", "20250105220723.jpg", "2025-01-05 22:07:23", "compact-14"),
        c("table", "2025-01-05_22.07.23.jpg", "2025-01-05 22:07:23", "dashed-dot"),
        c("table", "Screenshot 2025-06-29 020900.png", "2025-06-29 02:09:00", "screenshot-space"),
        c("table", "Screenshot 2025-06-29 020900 (1).png", "2025-06-29 02:09:00", "screenshot-space"),
        c("table", "Screenshot_2025-06-29-02-09-00-123_com.app.png", "2025-06-29 02:09:00", "screenshot-dashed"),
        c("table", "Screenshot_20250629-020900.png", "2025-06-29 02:09:00", "screenshot-compact"),
        c("table", "WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg", "2025-09-08 16:29:32", "whatsapp-image"),
        c("table", "retouch_2025092312491695.jpg", "2025-09-23 12:49:16", "retouch"),
        c("table", "photo_2025-01-05_22-07-23.jpg", "2025-01-05 22:07:23", "telegram"),
        c("table", "DJI_20250105220723_0001_D.JPG", "2025-01-05 22:07:23", "dji"),
        c("table", "mmexport1736114843000.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-prefixed"),
        c("table", "Snapchat-1736114843.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-s-prefixed"),
        c("table", "IMG_1736114843000_999.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-bare"),
        c("table", "IMG-20250105-WA0001.jpg", "date-only 2025-01-05", "whatsapp-classic"),
        c("table", "WhatsApp Image 2025-09-08.jpeg", "date-only 2025-09-08", "whatsapp-image-date"),
        // ---- DET-15 ----
        c("DET-15", "PXL_20250105_220723.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("DET-15", "IMG20250923080339.heic", "2025-09-23 08:03:39", "prefixed-compact"),
        c("DET-15", "VID20250105215316.mp4", "2025-01-05 21:53:16", "prefixed-compact"),
        c("DET-15", "VID20250922170304.mp4", "2025-09-22 17:03:04", "prefixed-compact"),
        c("DET-15", "2025-02-30_10.00.00.jpg", "InvalidDate", ""),
        c("DET-15", "20251301_000000.jpg", "InvalidDate", ""),
        c("DET-15", "20250229_120000.jpg", "InvalidDate", ""),
        c("DET-15", "20240229_120000.jpg", "2024-02-29 12:00:00", "compact-underscore"),
        c("DET-15", "20250105_226000.jpg", "InvalidDate", ""),
        c("DET-15", "00000105_220723.jpg", "InvalidDate", ""),
        c("DET-15", "2025010522.jpg", "NoPattern", ""),
        c("DET-15", "holiday.jpg", "NoPattern", ""),
        c("DET-15", "12345678901234567.jpg", "NoPattern", ""),
        // ---- DET-16 (specificity) ----
        c("DET-16", "Screenshot_20250629-020900.png", "2025-06-29 02:09:00", "screenshot-compact"),
        c("DET-16", "IMG20250105220012.jpg", "2025-01-05 22:00:12", "prefixed-compact"),
        c("DET-16", "WhatsApp Image 2025-09-08 at 16.29.32.jpeg", "2025-09-08 16:29:32", "whatsapp-image"),
        // ---- camera and phone vendors ----
        c("camera", "IMG_20250105_220723.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "img_20250105_220723.JPG", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "IMG_20250105_220723 (1).jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "IMG_20250105_220723-edited.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "IMG_20250105_220723~2.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "IMG_20250105_220723_123.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "MVIMG_20250105_220723.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "PXL_20250105_220723456.NIGHT.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "PXL_20250105_220723456~2.mp4", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "VID_20250105_220723.mp4", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("camera", "20250105_220723_HDR.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20250105_220723-edited.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20250105_220723~2.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20250105-220723.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20250105_220723.jpg.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "IMG_20250105220723.jpg", "2025-01-05 22:07:23", "compact-14"),
        c("camera", "VID-20250105220723.mp4", "2025-01-05 22:07:23", "compact-14"),
        c("camera", "2025-01-05 22.07.23.jpg", "2025-01-05 22:07:23", "dashed-dot"),
        c("camera", "2025_01_05_22.07.23.jpg", "2025-01-05 22:07:23", "dashed-dot"),
        c("camera", "2025-01-05_22.07.23 (1).jpg", "2025-01-05 22:07:23", "dashed-dot"),
        c("camera", "DJI_20250105220723_0001_D.MP4", "2025-01-05 22:07:23", "dji"),
        c("camera", "DJI_20250105220723_0001.JPG", "2025-01-05 22:07:23", "dji"),
        c("camera", "Zalo_20250105_220723.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20250105_220723_to_20250106_080000.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "a.b.20250105_220723.mp4", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20250105_220723", "2025-01-05 22:07:23", "compact-underscore"),
        c("camera", "20000229_120000.jpg", "2000-02-29 12:00:00", "compact-underscore"),
        c("camera", "19700101_000000.jpg", "1970-01-01 00:00:00", "compact-underscore"),
        // ---- messengers and screenshots ----
        c("messenger", "WhatsApp Video 2025-09-08 at 16.29.32.mp4", "2025-09-08 16:29:32", "whatsapp-image"),
        c("messenger", "whatsapp image 2025-09-08 at 16.29.32 (1).jpeg", "2025-09-08 16:29:32", "whatsapp-image"),
        c("messenger", "WhatsApp Image 2025-09-08 at 4.29.32 PM.jpeg", "date-only 2025-09-08", "whatsapp-image-date"),
        c("messenger", "WhatsApp Video 2025-09-08.mp4", "date-only 2025-09-08", "whatsapp-image-date"),
        c("messenger", "IMG-20250105-WA0001 (1).jpg", "date-only 2025-01-05", "whatsapp-classic"),
        c("messenger", "VID-20250105-WA0003.mp4", "date-only 2025-01-05", "whatsapp-classic"),
        c("messenger", "photo_2025-01-05_22-07-23 (2).jpg", "2025-01-05 22:07:23", "telegram"),
        c("messenger", "video_2025-01-05_22-07-23.mp4", "2025-01-05 22:07:23", "telegram"),
        c("messenger", "mmexport1736114843000.mp4", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-prefixed"),
        c("messenger", "FB_IMG_1736114843000.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-prefixed"),
        c("messenger", "wx_camera_1736114843000.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-prefixed"),
        c("messenger", "Snapchat-1736114843000.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-prefixed"),
        c("messenger", "FB_IMG_1736114843.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-s-prefixed"),
        c("messenger", "1736114843000.jpg", "epoch 1736114843 = 2025-01-05 22:07:23Z", "epoch-ms-bare"),
        c("messenger", "Screenshot_2025-06-29-02-09-00.png", "2025-06-29 02:09:00", "screenshot-dashed"),
        c("messenger", "screenshot 2025-06-29 020900.png", "2025-06-29 02:09:00", "screenshot-space"),
        c("messenger", "Screenshot_20250629-020900_Chrome.jpg", "2025-06-29 02:09:00", "screenshot-compact"),
        // ---- Vietnamese diacritics and Unicode ----
        c("unicode", "Ảnh 20250105_220723.jpg", "2025-01-05 22:07:23", "compact-underscore"),
        c("unicode", "Hà Nội 2025-01-05_22.07.23.jpg", "2025-01-05 22:07:23", "dashed-dot"),
        c("unicode", "Kỷ niệm Đà Lạt IMG_20250105_220723.jpg", "2025-01-05 22:07:23", "prefixed-underscore"),
        c("unicode", "Chụp màn hình_20250105_220723.png", "2025-01-05 22:07:23", "compact-underscore"),
        c("unicode", "Ảnh chụp màn hình 2025-06-29 020900.png", "NoPattern", ""),
        c("unicode", "IMG_２０２５０１０５_２２０７２３.jpg", "NoPattern", ""),
        c("unicode", "IMG_٢٠٢٥٠١٠٥_٢٢٠٧٢٣.jpg", "NoPattern", ""),
        // ---- range and calendar traps ----
        c("trap", "IMG_20991231_235959.jpg", "OutOfRange", ""),
        c("trap", "IMG_19691231_235959.jpg", "OutOfRange", ""),
        c("trap", "20250230_120000.jpg", "InvalidDate", ""),
        c("trap", "20250431_120000.jpg", "InvalidDate", ""),
        c("trap", "20250105_240000.jpg", "InvalidDate", ""),
        c("trap", "20250105_220760.jpg", "InvalidDate", ""),
        c("trap", "21000229_120000.jpg", "InvalidDate", ""),
        c("trap", "mmexport0999999999999.jpg", "OutOfRange", ""),
        c("trap", "mmexport9999999999999.jpg", "OutOfRange", ""),
        // ---- false-positive traps: phone numbers, ids, counters ----
        c("trap", "0912345678.jpg", "NoPattern", ""),
        c("trap", "1736114843.jpg", "NoPattern", ""),
        c("trap", "84912345678901.jpg", "InvalidDate", ""),
        c("trap", "99991231235959.jpg", "OutOfRange", ""),
        c("trap", "1234567890123.jpg", "epoch 1234567890 = 2009-02-13 23:31:30Z", "epoch-ms-bare"),
        c("trap", "8934567890123.jpg", "OutOfRange", ""),
        c("trap", "ſcreenshot 2025-06-29 020900.png", "NoPattern", ""),
        c("trap", "12345678901234.jpg", "InvalidDate", ""),
        c("trap", "123456789012345.jpg", "NoPattern", ""),
        c("trap", "received_1234567890123456.jpeg", "NoPattern", ""),
        c("trap", "IMG_2025010522072300.jpg", "NoPattern", ""),
        c("trap", "IMG20250105220012123.jpg", "NoPattern", ""),
        c("trap", "IMG_20250105_2207231234.jpg", "NoPattern", ""),
        c("trap", "20250105_220723123.jpg", "NoPattern", ""),
        c("trap", "BURST20250105220723123_COVER.jpg", "NoPattern", ""),
        c("trap", "GOPR0001.JPG", "NoPattern", ""),
        c("trap", "GX010001.MP4", "NoPattern", ""),
        c("trap", "holiday 2025.jpg", "NoPattern", ""),
        // ---- formats outside the 17 patterns (documented gaps, DET-10 and DET-14) ----
        c("gap", "WIN_20250105_22_07_23_Pro.jpg", "NoPattern", ""),
        c("gap", "Screenshot 2025-06-29 at 14.30.05.png", "NoPattern", ""),
        c("gap", "signal-2025-01-05-22-07-23-123.jpg", "NoPattern", ""),
        c("gap", "2025-01-05 22-07-23.mkv", "NoPattern", ""),
        c("gap", "05-01-2025_22.07.23.jpg", "NoPattern", ""),
    ]
}

fn main() {
    let max_year = current_year() + 1;
    let table = table(false);
    let cs = cases();
    let mut bad = 0;
    println!("max accepted year: {max_year}; patterns: {}; cases: {}\n", table.len(), cs.len());
    println!("| # | group | name | expected | got | winner | candidates | ok |");
    println!("|---|---|---|---|---|---|---|---|");
    for (i, k) in cs.iter().enumerate() {
        let d = detect(&table, k.name, max_year);
        let got = d.result_text();
        let w = d.winner_name();
        let exp_w = if k.winner.is_empty() { "-" } else { k.winner };
        let ok = got == k.expect && w == exp_w;
        if !ok {
            bad += 1;
        }
        println!(
            "| {} | {} | `{}` | {} | {} | {} | {} | {} |",
            i + 1,
            k.group,
            k.name,
            k.expect,
            got,
            w,
            d.candidates_text(),
            if ok { "yes" } else { "**NO**" }
        );
    }
    println!("\nmismatches: {bad} of {}", cs.len());

    // Proposed table (ASCII-only case folding): report every case whose result differs.
    let ptable = s3_patterns_time::table(true);
    let mut diffs = 0;
    let mut pbad = 0;
    for k in &cs {
        let a = detect(&table, k.name, max_year);
        let b = detect(&ptable, k.name, max_year);
        if a.result_text() != b.result_text() || a.winner_name() != b.winner_name() {
            diffs += 1;
            println!("proposed table differs: `{}`: {} [{}] -> {} [{}]", k.name, a.result_text(), a.winner_name(), b.result_text(), b.winner_name());
        }
        let exp_w = if k.winner.is_empty() { "-" } else { k.winner };
        if b.result_text() != k.expect || b.winner_name() != exp_w {
            pbad += 1;
        }
    }
    println!("proposed table: {diffs} cases differ from the table as written; {pbad} mismatches against expectations");

    // Boundary invariant: no candidate span touches an ASCII digit on either side.
    let mut violations = 0;
    for k in &cs {
        let st = stem(k.name);
        for cand in &detect(&table, k.name, max_year).candidates {
            let before = st[..cand.start].chars().last();
            let after = st[cand.start + cand.span.len()..].chars().next();
            if before.is_some_and(|c| c.is_ascii_digit()) || after.is_some_and(|c| c.is_ascii_digit()) {
                violations += 1;
            }
        }
    }
    println!("boundary violations: {violations}");

    // Throughput: detect every case name 2000 times (single thread).
    let reps = 2000;
    let t0 = std::time::Instant::now();
    let mut sink = 0usize;
    for _ in 0..reps {
        for k in &cs {
            sink += detect(&table, k.name, max_year).candidates.len();
        }
    }
    let el = t0.elapsed();
    let n = reps * cs.len();
    println!(
        "throughput: {n} detections in {:.1} ms = {:.2} us per name (sink {sink})",
        el.as_secs_f64() * 1000.0,
        el.as_secs_f64() * 1e6 / n as f64
    );

    // Invariant of the Phase 1 gate: no two patterns share a body.
    let mut bodies: Vec<&str> = table.iter().map(|p| p.body.as_str()).collect();
    bodies.sort();
    bodies.dedup();
    println!("distinct bodies: {} of {}", bodies.len(), table.len());
    // Random 14-digit strings: how many pass strict validation under different year ranges (RTM-Q3).
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let trials = 20_000_000u64;
    let ranges = [("1970..=cur+1", 1970), ("1990..=cur+1", 1990), ("2000..=cur+1", 2000)];
    let mut pass = [0u64; 3];
    let mut calendar_only = 0u64;
    for _ in 0..trials {
        let v = next() % 100_000_000_000_000; // 14 uniformly random digits
        let (y, mo, d, h, mi, s) = ((v / 10_000_000_000) as i32, (v / 100_000_000 % 100) as u32, (v / 1_000_000 % 100) as u32, (v / 10_000 % 100) as u32, (v / 100 % 100) as u32, (v % 100) as u32);
        if validate(y, mo, d, h, mi, s, 9999).is_ok() {
            calendar_only += 1;
        }
        for (i, (_, lo)) in ranges.iter().enumerate() {
            if validate(y, mo, d, h, mi, s, max_year).is_ok() && y >= *lo {
                pass[i] += 1;
            }
        }
    }
    println!("random 14-digit strings: {trials} trials; valid calendar and clock (any year 1..9999): {} ({:.4}%)", calendar_only, calendar_only as f64 * 100.0 / trials as f64);
    for (i, (label, _)) in ranges.iter().enumerate() {
        println!("random 14-digit strings accepted with year range {label}: {} ({:.5}%)", pass[i], pass[i] as f64 * 100.0 / trials as f64);
    }

    if pbad > 0 {
        std::process::exit(1);
    }
}



