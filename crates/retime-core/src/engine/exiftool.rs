//! Process wrapper for the bundled ExifTool (`-stay_open`, one command per call).
//!
//! Phase 2 uses it for the batch read fallback (READ-1). Phase 3 extends the same `Session` with
//! write commands: `exec` already takes any argument list, returns stdout, stderr and the exit
//! status of the command, and enforces a per-command timeout (WRT-2). ExifTool is found next to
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
