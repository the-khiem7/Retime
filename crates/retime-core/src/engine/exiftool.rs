//! Process wrapper for the bundled ExifTool (`-stay_open`, one command per call).
//!
//! One `Session` serves the batch read fallback (READ-1) and the image writes (WRT-2): `exec` takes
//! any argument list, returns stdout, stderr and the exit status of the command, and enforces a
//! per-command timeout. The write helpers at the end of the file (`image_edits`, `write_copy`,
//! `read_tags`) build on it and never write QuickTime dates (RTM-D29). ExifTool is found next to
//! the executable or in `vendor/exiftool/` of a development checkout, never on `PATH` (PKG-2).
use crate::error::{Error, Result};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The pinned ExifTool version (RTM-D5, RTM-D33).
pub const PINNED_VERSION: &str = "13.68";

/// Default time one command may take.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

const END_MARKER: &str = "RETIME_END:";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn command(exe: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new(exe);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// Finds `exiftool.exe`: `exiftool/exiftool.exe` next to the running executable, then
/// `vendor/exiftool/exiftool.exe` in a parent folder of the executable or of the working
/// directory (a development checkout). `PATH` is never searched.
pub fn locate() -> Result<PathBuf> {
    let mut tried = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let next_to = dir.join("exiftool").join("exiftool.exe");
            if next_to.is_file() {
                return Ok(next_to);
            }
            tried.push(next_to.display().to_string());
            if let Some(found) = search_upwards(dir) {
                return Ok(found);
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = search_upwards(&cwd) {
            return Ok(found);
        }
        tried.push(
            cwd.join("vendor")
                .join("exiftool")
                .join("exiftool.exe")
                .display()
                .to_string(),
        );
    }
    Err(Error::ExifToolMissing {
        looked: tried.join("; "),
    })
}

fn search_upwards(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|a| a.join("vendor").join("exiftool").join("exiftool.exe"))
        .find(|p| p.is_file())
}

/// Runs `exiftool -ver` and checks the pinned version (PKG-2).
pub fn check_version(exe: &Path) -> Result<()> {
    let out = command(exe)
        .arg("-ver")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::ExifToolProcess(format!("cannot run {}: {e}", exe.display())))?;
    let got = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if got == PINNED_VERSION {
        Ok(())
    } else {
        Err(Error::ExifToolVersion {
            expected: PINNED_VERSION.to_string(),
            got,
        })
    }
}

/// The answer to one command.
#[derive(Debug, Clone, Default)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    /// The exit status ExifTool reported for the command (0 means success).
    pub status: i32,
}

/// One long-lived `exiftool -stay_open True -@ -` process.
pub struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    out: Receiver<Vec<u8>>,
    err: Receiver<Vec<u8>>,
    timeout: Duration,
    dead: bool,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("timeout", &self.timeout)
            .field("dead", &self.dead)
            .finish()
    }
}

fn pump<R: std::io::Read + Send + 'static>(reader: R) -> Receiver<Vec<u8>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut r = BufReader::new(reader);
        loop {
            let mut line = Vec::new();
            match r.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    });
    rx
}

fn text(mut line: Vec<u8>) -> String {
    while matches!(line.last(), Some(b'\n' | b'\r')) {
        line.pop();
    }
    String::from_utf8_lossy(&line).into_owned()
}

fn recv(rx: &Receiver<Vec<u8>>, deadline: Instant) -> std::result::Result<Vec<u8>, RecvTimeoutError> {
    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
}

impl Session {
    /// Starts a session with the default command timeout.
    pub fn start(exe: &Path) -> Result<Session> {
        Self::start_with_timeout(exe, DEFAULT_TIMEOUT)
    }

    /// Starts a session; every command may take at most `timeout`.
    pub fn start_with_timeout(exe: &Path, timeout: Duration) -> Result<Session> {
        let mut child = command(exe)
            .args(["-stay_open", "True", "-@", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::ExifToolProcess(format!("cannot start {}: {e}", exe.display())))?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(Error::ExifToolProcess(
                "process pipes are not available".to_string(),
            ));
        };
        Ok(Session {
            child,
            stdin: Some(stdin),
            out: pump(stdout),
            err: pump(stderr),
            timeout,
            dead: false,
        })
    }

    /// Sends one command: the arguments one per line, then `-echo4` with an end marker (so the
    /// stderr text is known to be complete) and `-execute`. UTF-8 file names are always declared.
    pub fn exec(&mut self, args: &[String]) -> Result<Output> {
        if self.dead {
            return Err(Error::ExifToolProcess(
                "the session is no longer usable".to_string(),
            ));
        }
        let mut msg = String::from("-charset\nfilename=utf8\n");
        for a in args {
            msg.push_str(a);
            msg.push('\n');
        }
        msg.push_str("-echo4\n");
        msg.push_str(END_MARKER);
        msg.push_str("${status}\n-execute\n");
        let Some(stdin) = self.stdin.as_mut() else {
            return Err(Error::ExifToolProcess("the session is closed".to_string()));
        };
        let sent = stdin.write_all(msg.as_bytes()).and_then(|()| stdin.flush());
        if let Err(e) = sent {
            self.kill();
            return Err(Error::ExifToolProcess(format!("cannot send a command: {e}")));
        }
        let deadline = Instant::now() + self.timeout;
        let mut out = Output::default();
        loop {
            let line = match recv(&self.out, deadline) {
                Ok(l) => text(l),
                Err(e) => return Err(self.fail(e, "stdout")),
            };
            if line == "{ready}" {
                break;
            }
            out.stdout.push_str(&line);
            out.stdout.push('\n');
        }
        loop {
            let line = match recv(&self.err, deadline) {
                Ok(l) => text(l),
                Err(e) => return Err(self.fail(e, "stderr")),
            };
            if let Some(code) = line.strip_prefix(END_MARKER) {
                out.status = code.trim().parse().unwrap_or(-1);
                break;
            }
            out.stderr.push_str(&line);
            out.stderr.push('\n');
        }
        Ok(out)
    }

    fn fail(&mut self, e: RecvTimeoutError, what: &str) -> Error {
        match e {
            RecvTimeoutError::Timeout => {
                self.kill();
                Error::ExifToolProcess(format!("timeout after {:?} waiting for {what}", self.timeout))
            }
            RecvTimeoutError::Disconnected => {
                self.dead = true;
                Error::ExifToolProcess(format!("the process ended while waiting for {what}"))
            }
        }
    }
    fn kill(&mut self) {
        self.dead = true;
        // A process that is already gone cannot be killed again; both outcomes leave it stopped.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Asks ExifTool to leave the stay-open loop and waits for the process.
    pub fn close(mut self) -> Result<()> {
        if self.dead {
            return Ok(());
        }
        if let Some(mut stdin) = self.stdin.take() {
            let sent = stdin
                .write_all(b"-stay_open\nFalse\n")
                .and_then(|()| stdin.flush());
            drop(stdin);
            if sent.is_err() {
                self.kill();
                return Ok(());
            }
        }
        self.child
            .wait()
            .map(|_| ())
            .map_err(|e| Error::ExifToolProcess(e.to_string()))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.dead {
            // Closing stdin ends the stay-open loop; killing guarantees no process is left behind.
            self.stdin.take();
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Image writes (WRT-2, RTM-D25, RTM-D26)

/// Offset tags written next to the EXIF dates (TZ-2).
const OFFSET_TAGS: [&str; 3] = [
    "EXIF:OffsetTime",
    "EXIF:OffsetTimeOriginal",
    "EXIF:OffsetTimeDigitized",
];
const EXIF_DATE_TAGS: [&str; 3] = ["EXIF:DateTimeOriginal", "EXIF:CreateDate", "EXIF:ModifyDate"];
const PNG_TAG: &str = "PNG:CreationTime";
const GIF_TAGS: [&str; 2] = ["XMP-xmp:CreateDate", "XMP-xmp:ModifyDate"];

/// One tag and the value to give it; `None` deletes the tag.
pub type Edit = (String, Option<String>);

/// The tags written for an image of extension `ext`, with their new values: EXIF dates and the
/// three `OffsetTime*` tags; PNG also `PNG:CreationTime`; GIF the XMP `CreateDate` and
/// `ModifyDate` with the offset in the value, because a GIF has no EXIF (RTM-D26).
/// `wall` is the wall clock text `yyyy:MM:dd HH:mm:ss` and `offset` the zone offset `+HH:MM`.
pub fn image_edits(ext: &str, wall: &str, offset: &str) -> Vec<Edit> {
    let set = |t: &str, v: &str| (t.to_string(), Some(v.to_string()));
    if ext.eq_ignore_ascii_case("gif") {
        let v = format!("{wall}{offset}");
        return GIF_TAGS.iter().map(|t| set(t, &v)).collect();
    }
    let mut v: Vec<Edit> = EXIF_DATE_TAGS.iter().map(|t| set(t, wall)).collect();
    v.extend(OFFSET_TAGS.iter().map(|t| set(t, offset)));
    if ext.eq_ignore_ascii_case("png") {
        v.push(set(PNG_TAG, wall));
    }
    v
}

/// The key ExifTool reports a tag under with `-G0` (family 0 group, then the name).
fn read_key(tag: &str) -> String {
    match tag.split_once(':') {
        Some((g, n)) if g.starts_with("XMP") => format!("XMP:{n}"),
        _ => tag.to_string(),
    }
}

/// Splits a date text into its digits and its zone suffix (`Z`, `+HHMM`, `-HHMM`), ignoring the
/// separators (`:`, `-`, `T`, space). A `-` or `+` at character 10 or later is a zone sign.
fn date_parts(s: &str) -> (String, String) {
    let cut = s
        .char_indices()
        .find(|(i, c)| *c == 'Z' || (*i >= 10 && (*c == '+' || *c == '-')))
        .map_or(s.len(), |(i, _)| i);
    let digits: String = s[..cut].chars().filter(char::is_ascii_digit).collect();
    let zone: String = s[cut..].chars().filter(|c| *c != ':').collect();
    (digits, zone)
}

/// Compares two date texts ignoring the separators, so `2025:01:05 22:07:23+07:00` equals
/// `2025-01-05T22:07:23+0700`. The zones must be equal (both absent or the same text).
pub fn same_date_text(a: &str, b: &str) -> bool {
    let (da, za) = date_parts(a);
    let (db, zb) = date_parts(b);
    da == db && za == zb
}
fn file_arg(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    abs.to_string_lossy().into_owned()
}

/// Reads the current values of `tags` of one file (`None` where the file has no such tag).
/// Tag names are written as for a write (`EXIF:DateTimeOriginal`, `XMP-xmp:CreateDate`).
pub fn read_tags(
    session: &mut Session,
    path: &Path,
    tags: &[String],
) -> Result<Vec<(String, Option<String>)>> {
    let mut args: Vec<String> = ["-j", "-G0", "-a", "-m"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    args.extend(tags.iter().map(|t| format!("-{t}")));
    args.push(file_arg(path));
    let out = session.exec(&args)?;
    if out.status != 0 && out.stdout.trim().is_empty() {
        return Err(Error::ExifToolProcess(format!(
            "cannot read {}: {}",
            path.display(),
            out.stderr.trim()
        )));
    }
    let json: serde_json::Value = serde_json::from_str(out.stdout.trim())
        .map_err(|e| Error::ExifToolProcess(format!("unreadable answer for {}: {e}", path.display())))?;
    let obj = json.get(0).and_then(serde_json::Value::as_object);
    Ok(tags
        .iter()
        .map(|t| {
            let v = obj.and_then(|o| o.get(&read_key(t))).map(|v| match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            });
            (t.clone(), v)
        })
        .collect())
}

/// Writes `edits` into a new copy `dst` of `src` (the original is never opened for writing).
/// Success needs exit status 0, the `1 image files created` line and no error text; a command that
/// only copied the file because nothing changed is a failure (SAF-3). Returns the warnings.
///
/// ExifTool takes the file type from the extension and refuses a file whose content is another
/// format (a JPEG named `.HEIC`). For such a file the write goes through a copy that carries the
/// extension of the content, and the result is moved to `dst`; the original keeps its name.
pub fn write_copy(session: &mut Session, src: &Path, dst: &Path, edits: &[Edit]) -> Result<Vec<String>> {
    let named = src.extension().and_then(|e| e.to_str()).unwrap_or_default();
    let Some(content) = crate::kinds::content_mismatch(src, named) else {
        return write_copy_direct(session, src, dst, edits);
    };
    let alias = |tag: &str| {
        let stem = dst
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        dst.with_file_name(format!("{stem}-{tag}.{content}"))
    };
    let (src_alias, dst_alias) = (alias("in"), alias("out"));
    crate::fsutil::remove_quietly(&src_alias);
    crate::fsutil::remove_quietly(&dst_alias);
    let result = (|| {
        std::fs::copy(src, &src_alias).map_err(|e| Error::io(&src_alias, e))?;
        let warnings = write_copy_direct(session, &src_alias, &dst_alias, edits).map_err(|e| match e {
            Error::WriteFailed { reason, .. } => Error::WriteFailed {
                path: src.to_path_buf(),
                reason,
            },
            other => other,
        })?;
        std::fs::rename(&dst_alias, dst).map_err(|e| Error::io(dst, e))?;
        Ok(warnings)
    })();
    crate::fsutil::remove_quietly(&src_alias);
    crate::fsutil::remove_quietly(&dst_alias);
    result
}

fn write_copy_direct(session: &mut Session, src: &Path, dst: &Path, edits: &[Edit]) -> Result<Vec<String>> {
    let fail = |reason: String| Error::WriteFailed {
        path: src.to_path_buf(),
        reason,
    };
    let mut args: Vec<String> = vec!["-m".to_string(), "-o".to_string(), file_arg(dst)];
    for (tag, value) in edits {
        args.push(format!("-{tag}={}", value.as_deref().unwrap_or("")));
    }
    args.push(file_arg(src));
    let out = session.exec(&args)?;
    let err_text = out.stderr.trim();
    if out.status != 0 {
        return Err(fail(format!(
            "ExifTool exit status {}: {}",
            out.status,
            if err_text.is_empty() {
                out.stdout.trim()
            } else {
                err_text
            }
        )));
    }
    if err_text.lines().any(|l| l.trim_start().starts_with("Error")) {
        return Err(fail(format!("ExifTool reported: {err_text}")));
    }
    if !out.stdout.contains("1 image files created") {
        return Err(fail(format!(
            "ExifTool wrote nothing ({})",
            out.stdout.trim().replace('\n', "; ")
        )));
    }
    Ok(err_text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

/// The ExifTool 13.68 error that its HEIF writer returns at random on some layouts (RTM-D40).
pub const ILOC_ERROR: &str = "Chunk offset in iloc atom is outside media data";

/// Attempts of one HEIF write when ExifTool returns `ILOC_ERROR` (RTM-D40).
pub const ILOC_ATTEMPTS: u32 = 8;

/// True for the write failure that a retry can cure (RTM-D40).
pub fn is_iloc_error(e: &Error) -> bool {
    matches!(e, Error::WriteFailed { reason, .. } if reason.contains(ILOC_ERROR))
}

/// `write_copy`, repeated in the same session up to `ILOC_ATTEMPTS` times when ExifTool answers
/// `ILOC_ERROR` and nothing else (RTM-D40). Each try writes a fresh `dst`. Returns the warnings
/// and the number of retries (zero when the first try worked).
pub fn write_copy_retrying(
    session: &mut Session,
    src: &Path,
    dst: &Path,
    edits: &[Edit],
) -> Result<(Vec<String>, u32)> {
    let mut retries = 0;
    loop {
        if dst.exists() {
            std::fs::remove_file(dst).map_err(|e| Error::io(dst, e))?;
        }
        match write_copy(session, src, dst, edits) {
            Ok(w) => return Ok((w, retries)),
            Err(e) if is_iloc_error(&e) && retries + 1 < ILOC_ATTEMPTS => {
                tracing::debug!(target: "retime::exiftool", path = %src.display(), retries, "retrying a HEIF write");
                retries += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_texts_compare_without_separators_but_with_zones() {
        assert!(same_date_text(
            "2025:01:05 22:07:23+07:00",
            "2025-01-05T22:07:23+0700"
        ));
        assert!(same_date_text("2025:01:05 22:07:23", "2025-01-05T22:07:23"));
        assert!(!same_date_text("2025:01:05 22:07:23", "2025:01:05 22:07:24"));
        assert!(!same_date_text(
            "2025:01:05 22:07:23+07:00",
            "2025:01:05 22:07:23"
        ));
        assert!(!same_date_text(
            "2025:01:05 22:07:23-07:00",
            "2025:01:05 22:07:23+07:00"
        ));
    }

    #[test]
    fn image_edits_follow_the_capability_matrix() {
        let names = |ext: &str| -> Vec<String> {
            image_edits(ext, "2025:01:05 22:07:23", "+07:00")
                .into_iter()
                .map(|(t, _)| t)
                .collect()
        };
        assert_eq!(
            names("jpg"),
            [
                "EXIF:DateTimeOriginal",
                "EXIF:CreateDate",
                "EXIF:ModifyDate",
                "EXIF:OffsetTime",
                "EXIF:OffsetTimeOriginal",
                "EXIF:OffsetTimeDigitized"
            ]
        );
        assert_eq!(names("png").last().map(String::as_str), Some("PNG:CreationTime"));
        assert_eq!(names("png").len(), 7);
        assert_eq!(names("gif"), ["XMP-xmp:CreateDate", "XMP-xmp:ModifyDate"]);
        let gif = image_edits("gif", "2025:01:05 22:07:23", "+07:00");
        assert_eq!(gif[0].1.as_deref(), Some("2025:01:05 22:07:23+07:00"));
        for ext in ["jpg", "png", "gif", "heic", "webp", "tiff", "avif"] {
            assert!(
                names(ext)
                    .iter()
                    .all(|t| !t.starts_with("QuickTime") && !t.starts_with("XMP") || ext == "gif"),
                "{ext}: never QuickTime, XMP only for GIF (RTM-D26, RTM-D29)"
            );
        }
    }

    #[test]
    fn only_the_iloc_error_is_retried() {
        let e = Error::WriteFailed {
            path: PathBuf::from("a.heic"),
            reason: format!("ExifTool exit status 1: Error: {ILOC_ERROR} - a.heic"),
        };
        assert!(is_iloc_error(&e));
        let other = Error::WriteFailed {
            path: PathBuf::from("a.heic"),
            reason: "ExifTool exit status 1: Error: Format error in file".to_string(),
        };
        assert!(!is_iloc_error(&other));
        assert_eq!(ILOC_ATTEMPTS, 8);
    }
}
