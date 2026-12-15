//! Time zones and instants. The only module that touches `jiff` conversions (DET-7, TZ-1 to TZ-6).
//!
//! A name time is a naive wall clock. It becomes an instant in exactly one place,
//! `resolve_local`, with the `compatible` rule of RTM-D21: a repeated local time takes the
//! earlier occurrence, a skipped local time moves forward by the length of the gap.

use crate::error::{Error, Result};
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::Timestamp;

/// A naive wall-clock date and time.
pub type Wall = DateTime;

/// A chosen time zone with the name to show the user.
#[derive(Debug, Clone)]
pub struct Zone {
    tz: TimeZone,
    name: String,
}

/// What a name time did at a daylight saving change (TZ-4, RTM-D21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DstWarning {
    /// The local time was skipped; the instant moved forward by the length of the gap.
    Gap,
    /// The local time occurred twice; the earlier occurrence was taken.
    Fold,
}

impl DstWarning {
    pub fn message(self) -> &'static str {
        match self {
            DstWarning::Gap => "local time falls in a daylight saving gap; moved forward",
            DstWarning::Fold => "local time occurs twice at a daylight saving change; earlier one used",
        }
    }
}

/// A local wall time resolved in a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    /// The instant, Unix seconds.
    pub unix: i64,
    /// The zone offset at that instant, seconds east of UTC.
    pub offset_seconds: i32,
    /// The wall clock of the instant in the zone (differs from the input in a gap).
    pub wall: Wall,
    /// Set when the input was in a gap or a fold.
    pub warning: Option<DstWarning>,
}

/// An instant shown in a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub unix: i64,
    pub offset_seconds: i32,
    pub wall: Wall,
}

impl Zone {
    /// The Windows system zone, honouring `TZ` (TZ-1).
    pub fn system() -> Result<Zone> {
        let tz = TimeZone::try_system().map_err(|e| Error::SystemZone {
            reason: e.to_string(),
        })?;
        let name = tz
            .iana_name()
            .map_or_else(|| "system".to_string(), str::to_string);
        Ok(Zone { tz, name })
    }

    /// A zone by IANA name, for example `Asia/Ho_Chi_Minh`.
    pub fn named(name: &str) -> Result<Zone> {
        let tz = TimeZone::get(name).map_err(|_| Error::UnknownZone {
            name: name.to_string(),
        })?;
        Ok(Zone {
            tz,
            name: name.to_string(),
        })
    }

    /// UTC.
    pub fn utc() -> Zone {
        Zone {
            tz: TimeZone::UTC,
            name: "UTC".to_string(),
        }
    }

    /// The name shown to the user (IANA name when known).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The offset in seconds east of UTC at an instant.
    pub fn offset_at(&self, unix: i64) -> Result<i32> {
        let ts = timestamp(unix)?;
        Ok(self.tz.to_offset(ts).seconds())
    }

    /// Shows an instant as wall clock and offset in this zone.
    pub fn local(&self, unix: i64) -> Result<Local> {
        let ts = timestamp(unix)?;
        Ok(Local {
            unix,
            offset_seconds: self.tz.to_offset(ts).seconds(),
            wall: self.tz.to_datetime(ts),
        })
    }

    /// Converts a naive local time to an instant with the `compatible` rule (RTM-D21).
    pub fn resolve_local(&self, wall: Wall) -> Result<Resolved> {
        let amb = self.tz.to_ambiguous_timestamp(wall);
        let warning = match amb.offset() {
            AmbiguousOffset::Unambiguous { .. } => None,
            AmbiguousOffset::Gap { .. } => Some(DstWarning::Gap),
            AmbiguousOffset::Fold { .. } => Some(DstWarning::Fold),
        };
        let ts = amb.compatible().map_err(|e| Error::Time(e.to_string()))?;
        Ok(Resolved {
            unix: ts.as_second(),
            offset_seconds: self.tz.to_offset(ts).seconds(),
            wall: self.tz.to_datetime(ts),
            warning,
        })
    }
}

fn timestamp(unix: i64) -> Result<Timestamp> {
    Timestamp::from_second(unix).map_err(|e| Error::Time(e.to_string()))
}

/// Builds a wall time from numbers; `None` when a field is out of range.
pub fn wall(year: i32, mon: u32, day: u32, hour: u32, minute: u32, second: u32) -> Option<Wall> {
    DateTime::new(
        i16::try_from(year).ok()?,
        i8::try_from(mon).ok()?,
        i8::try_from(day).ok()?,
        i8::try_from(hour).ok()?,
        i8::try_from(minute).ok()?,
        i8::try_from(second).ok()?,
        0,
    )
    .ok()
}

/// The instant of a wall time read with a fixed offset (seconds east of UTC).
pub fn instant_with_offset(wall: Wall, offset_seconds: i32) -> Result<i64> {
    let off = Offset::from_seconds(offset_seconds).map_err(|e| Error::Time(e.to_string()))?;
    let ts = TimeZone::fixed(off)
        .to_timestamp(wall)
        .map_err(|e| Error::Time(e.to_string()))?;
    Ok(ts.as_second())
}

/// The wall clock of an instant in UTC.
pub fn utc_wall(unix: i64) -> Result<Wall> {
    Ok(TimeZone::UTC.to_datetime(timestamp(unix)?))
}

/// The current calendar year in UTC, from the system clock.
pub fn current_year() -> i32 {
    i32::from(TimeZone::UTC.to_datetime(Timestamp::now()).year())
}

/// The IANA names the time zone database offers, sorted, for a zone selector (TZ-1).
pub fn zone_names() -> Vec<String> {
    let mut names: Vec<String> = jiff::tz::db()
        .available()
        .map(|n| n.as_str().to_string())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The newest accepted year: the current year plus 1 (RTM-D22).
pub fn max_accepted_year() -> i32 {
    current_year() + 1
}

/// Display format `yyyy-MM-dd HH:mm:ss` (TZ-6).
pub fn format_display(w: Wall) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        w.year(),
        w.month(),
        w.day(),
        w.hour(),
        w.minute(),
        w.second()
    )
}

/// ExifTool and EXIF text format `yyyy:MM:dd HH:mm:ss` (TZ-6).
pub fn format_exif(w: Wall) -> String {
    format!(
        "{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
        w.year(),
        w.month(),
        w.day(),
        w.hour(),
        w.minute(),
        w.second()
    )
}

/// An offset as `+HH:MM` (TZ-2).
pub fn format_offset(offset_seconds: i32) -> String {
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let a = offset_seconds.unsigned_abs();
    format!("{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Wall {
        wall(y, mo, d, h, mi, s).expect("valid wall time")
    }

    fn check(zone: &str, input: Wall, unix: i64, offset: i32, shown: Wall, warn: Option<DstWarning>) {
        let z = Zone::named(zone).expect("zone");
        let r = z.resolve_local(input).expect("resolve");
        assert_eq!(r.unix, unix, "{zone} {input} instant");
        assert_eq!(r.offset_seconds, offset, "{zone} {input} offset");
        assert_eq!(r.wall, shown, "{zone} {input} wall");
        assert_eq!(r.warning, warn, "{zone} {input} warning");
    }

    #[test]
    fn ho_chi_minh_is_plus_seven() {
        // 2025-01-05 22:07:23 +07:00 = 15:07:23 UTC = 1736089643
        check(
            "Asia/Ho_Chi_Minh",
            w(2025, 1, 5, 22, 7, 23),
            1_736_089_643,
            7 * 3600,
            w(2025, 1, 5, 22, 7, 23),
            None,
        );
    }

    #[test]
    fn berlin_gap_moves_forward_one_hour() {
        // 2025-03-30 02:30 does not exist; compatible gives 03:30 +02:00 = 01:30 UTC.
        check(
            "Europe/Berlin",
            w(2025, 3, 30, 2, 30, 0),
            1_743_298_200,
            7200,
            w(2025, 3, 30, 3, 30, 0),
            Some(DstWarning::Gap),
        );
    }

    #[test]
    fn berlin_fold_takes_the_earlier_occurrence() {
        // 2025-10-26 02:30 occurs twice; the earlier one is +02:00 = 00:30 UTC.
        check(
            "Europe/Berlin",
            w(2025, 10, 26, 2, 30, 0),
            1_761_438_600,
            7200,
            w(2025, 10, 26, 2, 30, 0),
            Some(DstWarning::Fold),
        );
    }

    #[test]
    fn berlin_gap_end_and_fold_end_are_valid() {
        check(
            "Europe/Berlin",
            w(2025, 3, 30, 3, 0, 0),
            1_743_296_400,
            7200,
            w(2025, 3, 30, 3, 0, 0),
            None,
        );
        check(
            "Europe/Berlin",
            w(2025, 10, 26, 3, 0, 0),
            1_761_444_000,
            3600,
            w(2025, 10, 26, 3, 0, 0),
            None,
        );
    }

    #[test]
    fn new_york_gap_and_fold() {
        // 2025-03-09 02:30 -> 03:30 -04:00 = 07:30 UTC
        check(
            "America/New_York",
            w(2025, 3, 9, 2, 30, 0),
            1_741_505_400,
            -4 * 3600,
            w(2025, 3, 9, 3, 30, 0),
            Some(DstWarning::Gap),
        );
        // 2025-11-02 01:30 occurs twice; earlier is -04:00 = 05:30 UTC
        check(
            "America/New_York",
            w(2025, 11, 2, 1, 30, 0),
            1_762_061_400,
            -4 * 3600,
            w(2025, 11, 2, 1, 30, 0),
            Some(DstWarning::Fold),
        );
    }

    #[test]
    fn lord_howe_gap_is_thirty_minutes() {
        // 2025-10-05 02:15 skipped; the 30 minute gap moves it to 02:45 +11:00 = 15:45 UTC on the 4th.
        let z = Zone::named("Australia/Lord_Howe").expect("zone");
        let r = z.resolve_local(w(2025, 10, 5, 2, 15, 0)).expect("resolve");
        assert_eq!(r.warning, Some(DstWarning::Gap));
        assert_eq!(r.wall, w(2025, 10, 5, 2, 45, 0));
        assert_eq!(r.offset_seconds, 11 * 3600);
    }

    #[test]
    fn lord_howe_fold_is_thirty_minutes() {
        let z = Zone::named("Australia/Lord_Howe").expect("zone");
        let r = z.resolve_local(w(2025, 4, 6, 1, 45, 0)).expect("resolve");
        assert_eq!(r.warning, Some(DstWarning::Fold));
        assert_eq!(
            r.offset_seconds,
            11 * 3600,
            "earlier occurrence is still on daylight time"
        );
    }

    #[test]
    fn epoch_shows_in_zone() {
        let z = Zone::named("Asia/Tokyo").expect("zone");
        let l = z.local(1_736_114_843).expect("local");
        assert_eq!(format_display(l.wall), "2025-01-06 07:07:23");
        assert_eq!(l.offset_seconds, 9 * 3600);
        let utc = Zone::utc().local(1_736_114_843).expect("local");
        assert_eq!(format_display(utc.wall), "2025-01-05 22:07:23");
    }

    #[test]
    fn bangkok_and_ho_chi_minh_differ_before_1975() {
        let a = Zone::named("Asia/Bangkok")
            .expect("zone")
            .resolve_local(w(1970, 6, 1, 12, 0, 0))
            .expect("a");
        let b = Zone::named("Asia/Ho_Chi_Minh")
            .expect("zone")
            .resolve_local(w(1970, 6, 1, 12, 0, 0))
            .expect("b");
        assert_ne!(a.unix, b.unix);
    }

    #[test]
    fn formats() {
        assert_eq!(format_display(w(2025, 1, 5, 2, 7, 3)), "2025-01-05 02:07:03");
        assert_eq!(format_exif(w(2025, 1, 5, 2, 7, 3)), "2025:01:05 02:07:03");
        assert_eq!(format_offset(7 * 3600), "+07:00");
        assert_eq!(format_offset(-(3 * 3600 + 30 * 60)), "-03:30");
        assert_eq!(format_offset(0), "+00:00");
    }

    #[test]
    fn the_system_zone_resolves_and_has_a_name() {
        let z = Zone::system().expect("system zone");
        assert!(!z.name().is_empty());
        let r = z.resolve_local(w(2025, 1, 5, 22, 7, 23)).expect("resolve");
        assert_eq!(r.wall, w(2025, 1, 5, 22, 7, 23));
    }

    #[test]
    fn unknown_zone_is_an_error() {
        assert!(matches!(
            Zone::named("Nowhere/Land"),
            Err(Error::UnknownZone { .. })
        ));
    }

    #[test]
    fn instant_with_offset_round_trips() {
        let unix = instant_with_offset(w(2025, 1, 5, 22, 7, 23), 7 * 3600).expect("instant");
        assert_eq!(unix, 1_736_089_643);
    }

    #[test]
    fn wall_rejects_out_of_range_fields() {
        assert!(wall(2025, 2, 30, 0, 0, 0).is_none());
        assert!(wall(2025, 13, 1, 0, 0, 0).is_none());
        assert!(wall(2025, 1, 1, 24, 0, 0).is_none());
        assert!(wall(2024, 2, 29, 0, 0, 0).is_some());
    }

    #[test]
    fn year_limit_is_current_plus_one() {
        assert_eq!(max_accepted_year(), current_year() + 1);
        assert!(current_year() >= 2026);
    }

    #[test]
    fn zone_names_lists_the_database_sorted_with_the_zones_of_the_spec() {
        let names = zone_names();
        assert!(names.len() > 300, "{} names", names.len());
        assert!(names.windows(2).all(|w| w[0] < w[1]));
        for n in ["Asia/Bangkok", "Asia/Ho_Chi_Minh", "Europe/Berlin", "UTC"] {
            assert!(names.iter().any(|x| x == n), "{n} missing");
        }
        assert!(names.iter().all(|n| Zone::named(n).is_ok()));
    }
}
