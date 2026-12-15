//! Time zone behaviour with `jiff`: system zone, naive local to UTC and offset,
//! ambiguous (fold) and skipped (gap) local times, epoch to local.
use jiff::{civil::DateTime, tz::TimeZone, Timestamp};
use s3_patterns_time::tzcases::{EPOCH, LOCAL};

fn off(secs: i32) -> String {
    let sign = if secs < 0 { '-' } else { '+' };
    let a = secs.abs();
    format!("{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)
}

fn utc(ts: Timestamp) -> String {
    ts.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn main() {
    println!("## jiff {}", "1.1.1");
    println!("### system zone");
    match TimeZone::try_system() {
        Ok(tz) => {
            println!("- try_system(): iana_name = {:?}", tz.iana_name());
            let now = Timestamp::now();
            println!("- offset now = {}", off(tz.to_offset(now).seconds()));
        }
        Err(e) => println!("- try_system() error: {e}"),
    }
    println!("- TZ env = {:?}", std::env::var("TZ").ok());

    println!("\n### naive local name time to UTC and offset");
    println!("| zone | case | kind | compatible (UTC) | offset | wall after | earlier (UTC) | later (UTC) |");
    println!("|---|---|---|---|---|---|---|---|");
    for (zone, label, (y, mo, d, h, mi, s)) in LOCAL {
        let tz = TimeZone::get(zone).expect("zone");
        let dt = DateTime::new(*y as i16, *mo as i8, *d as i8, *h as i8, *mi as i8, *s as i8, 0).unwrap();
        let amb = tz.to_ambiguous_timestamp(dt);
        let kind = format!("{:?}", amb.offset());
        let comp = amb.clone().compatible().unwrap();
        let earlier = amb.clone().earlier().unwrap();
        let later = amb.clone().later().unwrap();
        let o = tz.to_offset(comp);
        let after = tz.to_datetime(comp);
        println!(
            "| {zone} | {label} | {} | {} | {} | {} | {} | {} |",
            kind.replace('|', "/"),
            utc(comp),
            off(o.seconds()),
            after.strftime("%Y-%m-%d %H:%M:%S"),
            utc(earlier),
            utc(later)
        );
    }

    println!("\n### epoch to local");
    println!("| zone | epoch | local | offset |");
    println!("|---|---|---|---|");
    for (zone, secs) in EPOCH {
        let tz = TimeZone::get(zone).unwrap();
        let ts = Timestamp::from_second(*secs).unwrap();
        let z = tz.to_datetime(ts);
        println!("| {zone} | {secs} | {} | {} |", z.strftime("%Y-%m-%d %H:%M:%S"), off(tz.to_offset(ts).seconds()));
    }

    // Throughput: naive local to UTC for 1,000,000 conversions in Europe/Berlin.
    let tz = TimeZone::get("Europe/Berlin").unwrap();
    let t0 = std::time::Instant::now();
    let mut acc = 0i64;
    let n = 1_000_000;
    for i in 0..n {
        let dt = DateTime::new(2025, 1 + (i % 12) as i8, 1 + (i % 28) as i8, (i % 24) as i8, (i % 60) as i8, (i % 60) as i8, 0).unwrap();
        acc += tz.to_ambiguous_timestamp(dt).compatible().unwrap().as_second();
    }
    let el = t0.elapsed();
    println!("\n- throughput: {n} naive-to-UTC conversions (Europe/Berlin) in {:.1} ms = {:.0} ns each (acc {acc})", el.as_secs_f64() * 1e3, el.as_secs_f64() * 1e9 / n as f64);
}

