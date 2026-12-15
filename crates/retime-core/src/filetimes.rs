//! File times: read the three Windows times, set them last through an attribute-only handle
//! (WRT-6, WRT-7, RTM-D31).
//!
//! The handle is opened with access mode `FILE_WRITE_ATTRIBUTES` (0x100) so a read-only file
//! needs no attribute change. Times travel through the journal as Windows ticks (100 ns units
//! since 1601-01-01 UTC), which is the exact unit of the file system.

use crate::error::{Error, Result};
use std::fs::{File, FileTimes as StdFileTimes, OpenOptions};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, SystemTime};

const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
/// Seconds between 1601-01-01 and 1970-01-01.
const WINDOWS_EPOCH_DELTA: u64 = 11_644_473_600;
const TICKS_PER_SECOND: u64 = 10_000_000;

/// Creation, last-write and last-access time of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileTimes {
    pub created: SystemTime,
    pub modified: SystemTime,
    pub accessed: SystemTime,
}

/// Windows ticks of a time (100 ns units since 1601-01-01 UTC); zero for a time before 1601.
pub fn to_ticks(t: SystemTime) -> u64 {
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => {
            let secs = d.as_secs() + WINDOWS_EPOCH_DELTA;
            secs * TICKS_PER_SECOND + u64::from(d.subsec_nanos() / 100)
        }
        Err(e) => {
            let d = e.duration();
            (WINDOWS_EPOCH_DELTA * TICKS_PER_SECOND)
                .saturating_sub(d.as_secs() * TICKS_PER_SECOND + u64::from(d.subsec_nanos() / 100))
        }
    }
}

/// The time of a tick count; the inverse of `to_ticks`.
pub fn from_ticks(ticks: u64) -> SystemTime {
    let secs = ticks / TICKS_PER_SECOND;
    let sub = Duration::from_nanos((ticks % TICKS_PER_SECOND) * 100);
    if secs >= WINDOWS_EPOCH_DELTA {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs - WINDOWS_EPOCH_DELTA) + sub
    } else {
        SystemTime::UNIX_EPOCH - Duration::from_secs(WINDOWS_EPOCH_DELTA - secs) + sub
    }
}

/// The time of a Unix second count.
pub fn from_unix(secs: i64) -> SystemTime {
    if secs >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs.unsigned_abs())
    } else {
        SystemTime::UNIX_EPOCH - Duration::from_secs(secs.unsigned_abs())
    }
}

impl FileTimes {
    /// All three times set to one Unix instant (the name date).
    pub fn all(unix: i64) -> FileTimes {
        let t = from_unix(unix);
        FileTimes {
            created: t,
            modified: t,
            accessed: t,
        }
    }

    /// Reads the three times of a file. Reading metadata does not move the access time.
    pub fn read(path: &Path) -> Result<FileTimes> {
        let m = std::fs::metadata(path).map_err(|e| Error::io(path, e))?;
        let get = |r: std::io::Result<SystemTime>| r.map_err(|e| Error::io(path, e));
        Ok(FileTimes {
            created: get(m.created())?,
            modified: get(m.modified())?,
            accessed: get(m.accessed())?,
        })
    }

    /// The three times as ticks, in the order created, modified, accessed.
    pub fn ticks(&self) -> [u64; 3] {
        [
            to_ticks(self.created),
            to_ticks(self.modified),
            to_ticks(self.accessed),
        ]
    }

    /// The inverse of `ticks`.
    pub fn from_ticks(t: [u64; 3]) -> FileTimes {
        FileTimes {
            created: from_ticks(t[0]),
            modified: from_ticks(t[1]),
            accessed: from_ticks(t[2]),
        }
    }
}

fn open_for_times(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().access_mode(FILE_WRITE_ATTRIBUTES).open(path)
}

/// Sets creation, last-write and last-access time. The file is opened with attribute-write access
/// only, so a read-only file works and no data handle touches the content. Call it as the very
/// last operation on a file (RTM-D31).
pub fn set(path: &Path, times: &FileTimes) -> Result<()> {
    let f = open_for_times(path).map_err(|e| Error::io(path, e))?;
    f.set_times(
        StdFileTimes::new()
            .set_created(times.created)
            .set_modified(times.modified)
            .set_accessed(times.accessed),
    )
    .map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_round_trip_exactly() {
        let t = from_unix(1_736_114_843) + Duration::from_nanos(1_234_500);
        assert_eq!(from_ticks(to_ticks(t)), t);
        assert_eq!(to_ticks(SystemTime::UNIX_EPOCH), 116_444_736_000_000_000);
    }

    #[test]
    fn ticks_before_the_unix_epoch_round_trip() {
        let t = from_unix(-86_400);
        assert_eq!(from_ticks(to_ticks(t)), t);
    }

    #[test]
    fn all_sets_one_instant() {
        let f = FileTimes::all(1_736_114_843);
        assert_eq!(f.created, f.modified);
        assert_eq!(f.modified, f.accessed);
        assert_eq!(to_ticks(f.created), (1_736_114_843 + 11_644_473_600) * 10_000_000);
    }
}
