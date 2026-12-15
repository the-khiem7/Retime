//! ExifTool driver: one long-lived `-stay_open True -@ -` process, and a cold single run.

use anyhow::{anyhow, bail, Result};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct Exec {
    pub stdout: String,
    pub stderr: String,
    pub ms: f64,
}

pub struct Et {
    child: Child,
    stdin: ChildStdin,
    out: Receiver<String>,
    err: Receiver<String>,
}

fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

impl Et {
    pub fn start(exe: &Path) -> Result<Et> {
        let mut child = command(exe)
            .args(["-stay_open", "True", "-@", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take().unwrap();
        let (to, out) = channel();
        let (te, err) = channel();
        let so = child.stdout.take().unwrap();
        let se = child.stderr.take().unwrap();
        std::thread::spawn(move || {
            for l in BufReader::new(so).lines().map_while(|l| l.ok()) {
                if to.send(l).is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            for l in BufReader::new(se).lines().map_while(|l| l.ok()) {
                if te.send(l).is_err() {
                    break;
                }
            }
        });
        Ok(Et { child, stdin, out, err })
    }

    /// Sends one command (one argument per line, then `-execute`) and waits for the stdout `{ready}`
    /// line and for the stderr marker that `-echo4` prints after processing.
    pub fn exec(&mut self, args: &[String]) -> Result<Exec> {
        let t = Instant::now();
        let mut msg = String::new();
        for a in args {
            msg.push_str(a);
            msg.push('\n');
        }
        msg.push_str("-echo4\nRETIME_ERR_DONE\n-execute\n");
        self.stdin.write_all(msg.as_bytes())?;
        self.stdin.flush()?;
        let mut r = Exec::default();
        loop {
            let l = self.out.recv_timeout(Duration::from_secs(120)).map_err(|e| anyhow!("stdout wait: {e}"))?;
            if l == "{ready}" {
                break;
            }
            r.stdout.push_str(&l);
            r.stdout.push('\n');
        }
        loop {
            let l = self.err.recv_timeout(Duration::from_secs(120)).map_err(|e| anyhow!("stderr wait: {e}"))?;
            if l == "RETIME_ERR_DONE" {
                break;
            }
            r.stderr.push_str(&l);
            r.stderr.push('\n');
        }
        r.ms = t.elapsed().as_secs_f64() * 1000.0;
        Ok(r)
    }

    pub fn close(mut self) -> Result<()> {
        self.stdin.write_all(b"-stay_open\nFalse\n")?;
        self.stdin.flush()?;
        drop(self.stdin);
        self.child.wait()?;
        Ok(())
    }
}

/// One process per call (what a naive integration costs).
pub fn cold(exe: &Path, args: &[String], envs: &[(&str, &str)]) -> Result<Exec> {
    let t = Instant::now();
    let mut c = command(exe);
    c.args(args).stdin(Stdio::null());
    for (k, v) in envs {
        c.env(k, v);
    }
    let o = c.output()?;
    Ok(Exec {
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        ms: t.elapsed().as_secs_f64() * 1000.0,
    })
}

pub fn must_ver(exe: &Path) -> Result<()> {
    let e = cold(exe, &["-ver".into()], &[])?;
    if e.stdout.trim() != "13.68" {
        bail!("exiftool -ver gave {:?}", e.stdout);
    }
    Ok(())
}
