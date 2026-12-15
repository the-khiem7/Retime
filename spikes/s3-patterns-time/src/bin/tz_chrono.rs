//! Same checks as tz_jiff, with `chrono` + `chrono-tz` and `iana-time-zone`.
use chrono::{DateTime, Duration, Local, LocalResult, NaiveDate, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use s3_patterns_time::tzcases::{EPOCH, LOCAL};

fn off(secs: i32) -> String {
    let sign = if secs < 0 { '-' } else { '+' };
    let a = secs.abs();
    format!("{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)
}

fn utc(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn main() {
    println!("## chrono 0.4.46 + chrono-tz 0.10.4 + iana-time-zone 0.1.65");
    println!("### system zone");
    match iana_time_zone::get_timezone() {
        Ok(name) => {
            println!("- iana_time_zone::get_timezone() = {name:?}");
            match name.parse::<Tz>() {
                Ok(tz) => println!("- parsed by chrono-tz: {tz}"),
                Err(e) => println!("- chrono-tz parse error: {e}"),
            }
        }
        Err(e) => println!("- iana_time_zone error: {e}"),
    }
    println!("- chrono::Local offset now = {}", off(Local::now().offset().fix().local_minus_utc()));
    println!("- TZ env = {:?}", std::env::var("TZ").ok());

    println!("\n### naive local name time to UTC and offset");
    println!("| zone | case | kind | compatible (UTC) | offset | wall after | earlier (UTC) | later (UTC) |");
    println!("|---|---|---|---|---|---|---|---|");
    for (zone, label, (y, mo, d, h, mi, s)) in LOCAL {
        let tz: Tz = zone.parse().unwrap();
        let naive = NaiveDate::from_ymd_opt(*y, *mo, *d).unwrap().and_hms_opt(*h, *mi, *s).unwrap();
        let (kind, comp, earlier, later): (String, DateTime<Tz>, DateTime<Tz>, DateTime<Tz>) = match tz.from_local_datetime(&naive) {
            LocalResult::Single(t) => ("Single".into(), t, t, t),
            LocalResult::Ambiguous(a, b) => ("Ambiguous(earlier,later)".into(), a, a, b),
            LocalResult::None => {
                // chrono has no gap rule: shift forward by using the offset in force
                // before the gap (probed one day earlier) and let the zone re-render.
                let before = tz.offset_from_utc_datetime(&(naive - Duration::days(1))).fix().local_minus_utc();
                let utc_t = Utc.from_utc_datetime(&(naive - Duration::seconds(before as i64)));
                let before_t = utc_t.with_timezone(&tz);
                ("None (gap, manual shift)".into(), before_t, before_t, before_t)
            }
        };
        println!(
            "| {zone} | {label} | {kind} | {} | {} | {} | {} | {} |",
            utc(comp.with_timezone(&Utc)),
            off(comp.offset().fix().local_minus_utc()),
            comp.format("%Y-%m-%d %H:%M:%S"),
            utc(earlier.with_timezone(&Utc)),
            utc(later.with_timezone(&Utc))
        );
    }

    println!("\n### epoch to local");
    println!("| zone | epoch | local | offset |");
    println!("|---|---|---|---|");
    for (zone, secs) in EPOCH {
        let tz: Tz = zone.parse().unwrap();
        let t = DateTime::from_timestamp(*secs, 0).unwrap().with_timezone(&tz);
        println!("| {zone} | {secs} | {} | {} |", t.format("%Y-%m-%d %H:%M:%S"), off(t.offset().fix().local_minus_utc()));
    }

    let tz: Tz = "Europe/Berlin".parse().unwrap();
    let t0 = std::time::Instant::now();
    let mut acc = 0i64;
    let n = 1_000_000;
    for i in 0..n {
        let naive = NaiveDate::from_ymd_opt(2025, 1 + (i % 12) as u32, 1 + (i % 28) as u32)
            .unwrap()
            .and_hms_opt((i % 24) as u32, (i % 60) as u32, (i % 60) as u32)
            .unwrap();
        acc += match tz.from_local_datetime(&naive) {
            LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => t.timestamp(),
            LocalResult::None => 0,
        };
    }
    let el = t0.elapsed();
    println!("\n- throughput: {n} naive-to-UTC conversions (Europe/Berlin) in {:.1} ms = {:.0} ns each (acc {acc})", el.as_secs_f64() * 1e3, el.as_secs_f64() * 1e9 / n as f64);
}
