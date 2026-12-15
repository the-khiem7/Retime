//! File-system helpers of the safe-write flow: temporary names next to the original, a copy that
//! may be edited, and the replacement of the original by a finished temporary file (SAF-1).

use crate::error::{Error, Result};
use crate::winfs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Windows errors a short-lived handle of another process causes: a sharing violation (32), a lock
/// violation (33) and "unable to remove the file to be replaced" (1175). Indexers, sync clients and
/// virus scanners open a new or changed file for a moment; these are retried (RTM-D45).
pub const TRANSIENT_OS_ERRORS: [i32; 3] = [32, 33, 1175];

/// Tries of one file-system step that meets a transient error (RTM-D45).
pub const BUSY_ATTEMPTS: u32 = 10;

/// The wait before try `n + 1` (n starting at 1): 25, 50, 100, 200 ms, then 300 ms. Nine waits add
/// up to 1 875 ms, under the cap of about 3 s.
pub fn busy_delay(retry: u32) -> Duration {
    Duration::from_millis(match retry {
        1 => 25,
        2 => 50,
        3 => 100,
        4 => 200,
        _ => 300,
    })
}

/// True for an error another process's short-lived handle causes.
pub fn is_transient(e: &std::io::Error) -> bool {
    e.raw_os_error().is_some_and(|c| TRANSIENT_OS_ERRORS.contains(&c))
}

/// Runs `step` until it succeeds, fails with a non-transient error, or `BUSY_ATTEMPTS` tries are
/// used. Returns the result and the number of extra tries.
pub fn retry_busy<T>(mut step: impl FnMut() -> std::io::Result<T>) -> (std::io::Result<T>, u32) {
    let mut retries = 0;
    loop {
        match step() {
            Err(e) if is_transient(&e) && retries + 1 < BUSY_ATTEMPTS => {
                retries += 1;
                std::thread::sleep(busy_delay(retries));
            }
            other => return (other, retries),
        }
    }
}

/// A temporary name in the folder of `original`: `.retime-<run>-<seq>-<purpose>.<ext>`. The folder
/// is the same so the replacement stays on one volume; the extension is kept so tools recognise the
/// format.
pub fn temp_path(original: &Path, run_id: &str, seq: u64, purpose: &str) -> PathBuf {
    let ext = original.extension().map(|e| e.to_string_lossy().into_owned());
    let short: String = run_id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(20)
        .collect();
    let name = match ext {
        Some(e) => format!(".retime-{short}-{seq}-{purpose}.{e}"),
        None => format!(".retime-{short}-{seq}-{purpose}"),
    };
    original.with_file_name(name)
}

/// Deletes a file, ignoring a file that is already gone; a file held open for a moment by another
/// process is retried (RTM-D45).
pub fn remove_quietly(path: &Path) {
    if let (Err(e), _) = retry_busy(|| std::fs::remove_file(path)) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(target: "retime::apply", path = %path.display(), error = %e, "cannot delete a temporary file");
        }
    }
}

/// Copies `original` to `copy` for a rewriting engine and clears the read-only attribute of the
/// copy so the engine can write it. The original is only read.
pub fn copy_for_edit(original: &Path, copy: &Path) -> Result<()> {
    std::fs::copy(original, copy).map_err(|e| Error::io(original, e))?;
    let mut perm = std::fs::metadata(copy)
        .map_err(|e| Error::io(copy, e))?
        .permissions();
    if perm.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        std::fs::set_permissions(copy, perm).map_err(|e| Error::io(copy, e))?;
    }
    Ok(())
}

/// Replaces `original` by the finished `temp` file in one step. The read-only attribute and the
/// creation time of the original survive (`ReplaceFileW`). A read-only original is made writable
/// for the call and set read-only again after it. On failure the original is untouched and the
/// temporary file is left for the caller to delete.
pub fn replace(original: &Path, temp: &Path) -> Result<()> {
    replace_counted(original, temp).map(|_| ())
}

/// `replace` that also returns how many extra tries a transient error (32, 33, 1175) needed
/// (RTM-D45). After `BUSY_ATTEMPTS` tries the last error is returned.
pub fn replace_counted(original: &Path, temp: &Path) -> Result<u32> {
    let (attempt, mut retries) = retry_busy(|| winfs::replace_file(original, temp));
    match attempt {
        Ok(()) => Ok(retries),
        Err(first) => {
            let meta = std::fs::metadata(original).map_err(|e| Error::io(original, e))?;
            let mut perm = meta.permissions();
            if !perm.readonly() {
                return Err(Error::io(original, first));
            }
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            std::fs::set_permissions(original, perm).map_err(|e| Error::io(original, e))?;
            let (second, more) = retry_busy(|| winfs::replace_file(original, temp));
            retries += more;
            // Whatever happened, the original goes back to read-only.
            let mut back = std::fs::metadata(original)
                .map_err(|e| Error::io(original, e))?
                .permissions();
            back.set_readonly(true);
            std::fs::set_permissions(original, back).map_err(|e| Error::io(original, e))?;
            second.map(|()| retries).map_err(|e| Error::io(original, e))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("retime-fsutil-tests").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    #[test]
    fn temp_names_stay_in_the_folder_and_keep_the_extension() {
        let p = Path::new("C:\\photos\\a b.jpg");
        let t = temp_path(p, "20261215T101500Z-ab12", 7, "w");
        assert_eq!(t.parent(), p.parent());
        assert_eq!(
            t.file_name().and_then(|n| n.to_str()),
            Some(".retime-20261215T101500Zab12-7-w.jpg")
        );
    }

    #[test]
    fn replace_swaps_the_content_and_removes_the_temp() {
        let d = scratch("replace");
        let o = d.join("o.bin");
        let t = d.join("t.bin");
        std::fs::write(&o, b"old").expect("write");
        std::fs::write(&t, b"new").expect("write");
        replace(&o, &t).expect("replace");
        assert_eq!(std::fs::read(&o).expect("read"), b"new");
        assert!(!t.exists());
    }

    #[test]
    fn replace_keeps_a_read_only_original_read_only() {
        let d = scratch("replace-ro");
        let o = d.join("o.bin");
        let t = d.join("t.bin");
        std::fs::write(&o, b"old").expect("write");
        std::fs::write(&t, b"new").expect("write");
        let mut perm = std::fs::metadata(&o).expect("meta").permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&o, perm).expect("ro");
        replace(&o, &t).expect("replace");
        assert_eq!(std::fs::read(&o).expect("read"), b"new");
        assert!(std::fs::metadata(&o).expect("meta").permissions().readonly());
    }

    #[test]
    fn a_failed_replace_leaves_the_original_alone() {
        let d = scratch("replace-fail");
        let o = d.join("o.bin");
        std::fs::write(&o, b"old").expect("write");
        let missing = d.join("missing.bin");
        assert!(replace(&o, &missing).is_err());
        assert_eq!(std::fs::read(&o).expect("read"), b"old");
    }

    /// Opens `p` without delete sharing, as an indexer or a virus scanner does, for `hold`.
    fn hold_open(p: &Path, hold: Duration) -> std::thread::JoinHandle<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let f = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1 | 2) // FILE_SHARE_READ | FILE_SHARE_WRITE, no FILE_SHARE_DELETE
            .open(p)
            .expect("open");
        std::thread::spawn(move || {
            std::thread::sleep(hold);
            drop(f);
        })
    }

    #[test]
    fn the_busy_waits_follow_the_schedule_and_stay_under_three_seconds() {
        let waits: Vec<u64> = (1..BUSY_ATTEMPTS)
            .map(|n| busy_delay(n).as_millis() as u64)
            .collect();
        assert_eq!(waits, [25, 50, 100, 200, 300, 300, 300, 300, 300]);
        assert_eq!(waits.iter().sum::<u64>(), 1875);
    }

    #[test]
    fn only_the_transient_errors_are_retried() {
        for c in [32, 33, 1175] {
            assert!(is_transient(&std::io::Error::from_raw_os_error(c)));
        }
        let mut calls = 0;
        let (r, retries) = retry_busy(|| {
            calls += 1;
            Err::<(), _>(std::io::Error::from_raw_os_error(5))
        });
        assert!(r.is_err());
        assert_eq!((calls, retries), (1, 0), "access denied is not retried");
        let mut calls = 0;
        let (r, retries) = retry_busy(|| {
            calls += 1;
            if calls < 3 {
                Err(std::io::Error::from_raw_os_error(1175))
            } else {
                Ok(7)
            }
        });
        assert_eq!((r.ok(), retries), (Some(7), 2));
    }

    #[test]
    fn a_handle_released_soon_is_waited_for() {
        let d = scratch("replace-busy");
        let o = d.join("o.bin");
        let t = d.join("t.bin");
        std::fs::write(&o, b"old").expect("write");
        std::fs::write(&t, b"new").expect("write");
        let h = hold_open(&o, Duration::from_millis(200));
        let retries = replace_counted(&o, &t).expect("replace");
        h.join().expect("join");
        assert!(retries > 0, "the first try met the open handle");
        assert_eq!(std::fs::read(&o).expect("read"), b"new");
        assert!(!t.exists());
    }

    #[test]
    fn a_handle_held_past_the_cap_fails_and_leaves_the_original_alone() {
        let d = scratch("replace-held");
        let o = d.join("o.bin");
        let t = d.join("t.bin");
        std::fs::write(&o, b"old").expect("write");
        std::fs::write(&t, b"new").expect("write");
        let h = hold_open(&o, Duration::from_millis(3500));
        let started = std::time::Instant::now();
        let r = replace_counted(&o, &t);
        let waited = started.elapsed();
        h.join().expect("join");
        assert!(r.is_err());
        assert!(
            waited >= Duration::from_millis(1875) && waited < Duration::from_secs(3),
            "{waited:?}"
        );
        assert_eq!(std::fs::read(&o).expect("read"), b"old");
        assert_eq!(
            std::fs::read(&t).expect("read"),
            b"new",
            "the caller deletes the temporary file"
        );
    }
}
