//! Error type of the core library.

use std::path::PathBuf;

/// Result alias used across the core.
pub type Result<T> = std::result::Result<T, Error>;

/// Every failure the core reports to a caller.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The folder given to a scan is not a readable directory.
    #[error("not a folder: {path}")]
    NotAFolder { path: PathBuf },

    /// An operation was cancelled through the job control flag.
    #[error("cancelled")]
    Cancelled,

    /// A time zone name is not known to the time zone database.
    #[error("unknown time zone '{name}'")]
    UnknownZone { name: String },

    /// The system time zone could not be resolved.
    #[error("cannot resolve the system time zone: {reason}")]
    SystemZone { reason: String },

    /// A custom pattern failed to compile or does not meet the group contract.
    #[error("invalid pattern '{id}': {reason}")]
    InvalidPattern { id: String, reason: String },

    /// The bundled ExifTool is missing.
    #[error("ExifTool not found (looked at {looked})")]
    ExifToolMissing { looked: String },

    /// The bundled ExifTool answered a version other than the pinned one.
    #[error("ExifTool version mismatch: expected {expected}, got '{got}'")]
    ExifToolVersion { expected: String, got: String },

    /// The ExifTool process failed to start, died, or did not answer in time.
    #[error("ExifTool process error: {0}")]
    ExifToolProcess(String),

    /// A file or atom tree is damaged or not of the expected format.
    #[error("damaged or unsupported file {path}: {reason}")]
    Damaged { path: PathBuf, reason: String },

    /// An input/output failure with the path it concerns.
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// A date or time value cannot be represented or converted.
    #[error("time conversion failed: {0}")]
    Time(String),

    /// A write was refused or did not take effect; the original file is unchanged.
    #[error("write failed for {path}: {reason}")]
    WriteFailed { path: PathBuf, reason: String },

    /// The read-back of a written file did not match the intended value.
    #[error("verification failed for {path}: {reason}")]
    VerifyFailed { path: PathBuf, reason: String },

    /// A file differs from what the journal recorded, so an undo would overwrite foreign changes.
    #[error("{path} changed since the run: {reason}")]
    Changed { path: PathBuf, reason: String },

    /// The journal cannot be read or written.
    #[error("journal error: {0}")]
    Journal(String),
}

impl Error {
    /// Wraps an I/O error with the path it concerns.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }
}
