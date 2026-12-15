//! The only module with `unsafe` code: two Win32 calls the standard library does not offer.
//!
//! - `ReplaceFileW` swaps a finished temporary file in for the original in one step (SAF-1).
//! - `GetDiskFreeSpaceExW` gives the free space of a volume for the disk check (SAF-6).
//!
//! Both take extended-length (`\\?\`) paths so a path over 260 characters works (PLT-5).
#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, ReplaceFileW};

fn wide(p: &Path) -> Vec<u16> {
    OsStr::new(p).encode_wide().chain(std::iter::once(0)).collect()
}

/// The extended-length form of an existing path (the file must exist).
pub fn extended(path: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(path)
}

/// Replaces `original` by `replacement` with `ReplaceFileW`: the content comes from the
/// replacement, the attributes (read-only included) and the creation time of the original are
/// kept, and the replacement file is gone afterwards. On failure the original is untouched.
pub fn replace_file(original: &Path, replacement: &Path) -> io::Result<()> {
    let o = wide(&extended(original)?);
    let r = wide(&extended(replacement)?);
    // SAFETY: both buffers are NUL-terminated UTF-16 strings that outlive the call; the backup
    // name, the two reserved pointers and the exclude/reserved arguments are null as documented.
    let ok = unsafe {
        ReplaceFileW(
            o.as_ptr(),
            r.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Free bytes available to the caller on the volume that holds `path` (a file or a folder).
pub fn free_space(path: &Path) -> io::Result<u64> {
    let dir = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().map(Path::to_path_buf).unwrap_or_default()
    };
    let w = wide(&extended(&dir)?);
    let mut free = 0u64;
    // SAFETY: `w` is a NUL-terminated UTF-16 string; the output pointer refers to a live u64 and
    // the two optional outputs are null.
    let ok =
        unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(free)
    }
}
