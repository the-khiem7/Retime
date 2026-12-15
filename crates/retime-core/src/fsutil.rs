//! File-system helpers of the safe-write flow: temporary names next to the original, a copy that
//! may be edited, and the replacement of the original by a finished temporary file (SAF-1).

use crate::error::{Error, Result};
use crate::winfs;
use std::path::{Path, PathBuf};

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

/// Deletes a file, ignoring a file that is already gone.
pub fn remove_quietly(path: &Path) {
    if let Err(e) = std::fs::remove_file(path) {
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
    let attempt = winfs::replace_file(original, temp);
    match attempt {
        Ok(()) => Ok(()),
        Err(first) => {
            let meta = std::fs::metadata(original).map_err(|e| Error::io(original, e))?;
            let mut perm = meta.permissions();
            if !perm.readonly() {
                return Err(Error::io(original, first));
            }
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            std::fs::set_permissions(original, perm).map_err(|e| Error::io(original, e))?;
            let second = winfs::replace_file(original, temp);
            // Whatever happened, the original goes back to read-only.
            let mut back = std::fs::metadata(original)
                .map_err(|e| Error::io(original, e))?
                .permissions();
            back.set_readonly(true);
            std::fs::set_permissions(original, back).map_err(|e| Error::io(original, e))?;
            second.map_err(|e| Error::io(original, e))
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
}
