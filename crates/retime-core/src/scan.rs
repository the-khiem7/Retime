//! Folder walk (SCN-1 to SCN-9): recursion, type filter, hidden flag, collected errors.

use crate::error::{Error, Result};
use crate::job::{JobControl, Stage};
use crate::kinds::{capability_of, content_mismatch, extension_of, stem_of, Capability, Kind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::os::windows::MetadataExt;
use walkdir::WalkDir;

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_PATH_NOT_FOUND: i32 = 3;
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_FILENAME_EXCED_RANGE: i32 = 206;

/// What to list.
#[derive(Debug, Clone)]
pub struct ScanOptions {
    /// Descend into sub-folders (SCN-2, default on).
    pub recursive: bool,
    /// Kind filter (SCN-4). With `extensions`, a file passes when it matches either.
    /// `None` and `None` list every supported file.
    pub kinds: Option<Vec<Kind>>,
    /// Single-extension filter, lowercase, without a dot.
    pub extensions: Option<Vec<String>>,
    /// List hidden and system files, flagged `hidden` (SCN-7, default on).
    pub include_hidden: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            recursive: true,
            kinds: None,
            extensions: None,
            include_hidden: true,
        }
    }
}

impl ScanOptions {
    fn accepts(&self, cap: &Capability) -> bool {
        match (&self.kinds, &self.extensions) {
            (None, None) => true,
            (kinds, exts) => {
                kinds.as_ref().is_some_and(|k| k.contains(&cap.kind))
                    || exts
                        .as_ref()
                        .is_some_and(|e| e.iter().any(|x| x.eq_ignore_ascii_case(cap.ext)))
            }
        }
    }
}

/// One file found by the scan. The full path is the identity of a row (SCN-8).
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub path: PathBuf,
    /// File name with extension.
    pub name: String,
    /// Name without the last extension (SCN-9).
    pub stem: String,
    /// Lowercase extension without a dot. When the content is another format than the name says,
    /// this is the extension of the content (`jpg` for a JPEG named `.HEIC`), so every engine and
    /// reader treats the file as what it is.
    pub ext: String,
    /// The extension of the name, lowercase, when it does not match the content (`heic` above).
    pub named_ext: Option<String>,
    pub capability: &'static Capability,
    /// HIDDEN or SYSTEM attribute, a name starting with a dot, or a hidden folder above it (SCN-7).
    pub hidden: bool,
    pub size: u64,
    /// File system creation time, Unix seconds.
    pub created: Option<i64>,
    /// File system last-write time, Unix seconds.
    pub modified: Option<i64>,
}

/// Why an entry could not be listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanErrorKind {
    AccessDenied,
    PathTooLong,
    /// The entry vanished while the scan ran.
    NotFound,
    Other,
}

impl ScanErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ScanErrorKind::AccessDenied => "access denied",
            ScanErrorKind::PathTooLong => "path too long",
            ScanErrorKind::NotFound => "not found",
            ScanErrorKind::Other => "error",
        }
    }
}

/// An enumeration error, kept for the result and the report (SCN-6).
#[derive(Debug, Clone)]
pub struct ScanError {
    pub path: PathBuf,
    pub kind: ScanErrorKind,
    pub message: String,
}

/// The outcome of a scan.
#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub root: PathBuf,
    pub files: Vec<ScannedFile>,
    pub errors: Vec<ScanError>,
    /// Files skipped because their extension is not in the table.
    pub skipped_unsupported: usize,
    /// Files left out because `include_hidden` is off.
    pub skipped_hidden: usize,
    /// The job was cancelled; `files` holds what was found before.
    pub cancelled: bool,
}

/// Removes the quotes a user may paste around a path, and surrounding spaces (SCN-1).
pub fn normalize_input_path(text: &str) -> PathBuf {
    let t = text.trim();
    let t = t
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(t);
    PathBuf::from(t.trim())
}

fn classify(e: &std::io::Error) -> ScanErrorKind {
    match e.raw_os_error() {
        Some(ERROR_ACCESS_DENIED) => ScanErrorKind::AccessDenied,
        Some(ERROR_FILENAME_EXCED_RANGE) => ScanErrorKind::PathTooLong,
        Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => ScanErrorKind::NotFound,
        _ => match e.kind() {
            std::io::ErrorKind::PermissionDenied => ScanErrorKind::AccessDenied,
            std::io::ErrorKind::NotFound => ScanErrorKind::NotFound,
            _ => ScanErrorKind::Other,
        },
    }
}

fn is_hidden_attrs(attrs: u32, name: &str) -> bool {
    attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 || name.starts_with('.')
}

fn unix_secs(t: std::io::Result<SystemTime>) -> Option<i64> {
    let t = t.ok()?;
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).ok(),
        Err(e) => i64::try_from(e.duration().as_secs()).ok().map(|s| -s),
    }
}

/// Walks `root` and lists supported files. Enumeration errors are collected, never swallowed.
pub fn scan(root: &Path, opts: &ScanOptions, ctl: &JobControl) -> Result<ScanResult> {
    let meta = std::fs::metadata(root).map_err(|e| Error::io(root, e))?;
    if !meta.is_dir() {
        return Err(Error::NotAFolder {
            path: root.to_path_buf(),
        });
    }
    let mut result = ScanResult {
        root: root.to_path_buf(),
        ..ScanResult::default()
    };
    let max_depth = if opts.recursive { usize::MAX } else { 1 };
    // Whether each folder level above the current entry is hidden; index = depth of the folder.
    let mut hidden_dirs: Vec<bool> = vec![false];
    let mut seen = 0usize;
    for entry in WalkDir::new(root).follow_links(false).max_depth(max_depth) {
        if ctl.is_cancelled() {
            result.cancelled = true;
            break;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                let path = e.path().map_or_else(|| root.to_path_buf(), Path::to_path_buf);
                let (kind, message) = match e.io_error() {
                    Some(io) => (classify(io), io.to_string()),
                    None => (ScanErrorKind::Other, e.to_string()),
                };
                result.errors.push(ScanError { path, kind, message });
                continue;
            }
        };
        let depth = entry.depth();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_dir() {
            let hidden = if depth == 0 {
                false
            } else {
                match entry.metadata() {
                    Ok(m) => is_hidden_attrs(m.file_attributes(), &name),
                    Err(_) => name.starts_with('.'),
                }
            };
            hidden_dirs.truncate(depth);
            hidden_dirs.push(hidden);
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let Some(named_cap) = capability_of(&name) else {
            result.skipped_unsupported += 1;
            continue;
        };
        // Choose the writer from the content, not the name: a JPEG named `.HEIC` is a JPEG.
        let named = extension_of(&name).unwrap_or_default().to_ascii_lowercase();
        let (cap, ext, named_ext) = match content_mismatch(entry.path(), &named)
            .and_then(|c| crate::kinds::lookup(c).map(|cap| (cap, c)))
        {
            Some((cap, c)) => (cap, c.to_string(), Some(named)),
            None => (named_cap, named, None),
        };
        if !opts.accepts(cap) {
            continue;
        }
        let md = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                let kind = e.io_error().map_or(ScanErrorKind::Other, classify);
                result.errors.push(ScanError {
                    path: entry.path().to_path_buf(),
                    kind,
                    message: e.to_string(),
                });
                continue;
            }
        };
        let in_hidden_dir = hidden_dirs
            .iter()
            .skip(1)
            .take(depth.saturating_sub(1))
            .any(|h| *h);
        let hidden = in_hidden_dir || is_hidden_attrs(md.file_attributes(), &name);
        if hidden && !opts.include_hidden {
            result.skipped_hidden += 1;
            continue;
        }
        result.files.push(ScannedFile {
            path: entry.path().to_path_buf(),
            stem: stem_of(&name).to_string(),
            ext,
            named_ext,
            name,
            capability: cap,
            hidden,
            size: md.len(),
            created: unix_secs(md.created()),
            modified: unix_secs(md.modified()),
        });
        seen += 1;
        if seen.is_multiple_of(256) {
            ctl.report(Stage::Scan, seen, 0, None);
        }
    }
    ctl.report(Stage::Scan, result.files.len(), result.files.len(), None);
    Ok(result)
}
