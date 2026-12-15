//! One updating progress line on stderr, shown only when stderr is a terminal (CLI-4).

use retime_core::job::{Progress, Stage};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MIN_INTERVAL: Duration = Duration::from_millis(100);
const MAX_WIDTH: usize = 78;

struct State {
    last: Option<Instant>,
    shown: usize,
}

/// The progress line. When disabled every call does nothing.
pub struct Line {
    enabled: bool,
    state: Mutex<State>,
}

impl Line {
    pub fn new(enabled: bool) -> Arc<Line> {
        Arc::new(Line {
            enabled,
            state: Mutex::new(State { last: None, shown: 0 }),
        })
    }

    /// The callback to give to a `JobControl`.
    pub fn callback(self: &Arc<Self>) -> impl Fn(&Progress) + Send + Sync + 'static {
        let me = Arc::clone(self);
        move |p| me.update(p)
    }

    fn update(&self, p: &Progress) {
        if !self.enabled {
            return;
        }
        let Ok(mut st) = self.state.lock() else { return };
        let finished = p.total > 0 && p.done >= p.total;
        if !finished && st.last.is_some_and(|t| t.elapsed() < MIN_INTERVAL) {
            return;
        }
        st.last = Some(Instant::now());
        let text = render(p);
        let pad = st.shown.saturating_sub(text.chars().count());
        st.shown = text.chars().count();
        let mut err = std::io::stderr().lock();
        let _ = write!(err, "\r{text}{}", " ".repeat(pad));
        let _ = err.flush();
    }

    /// Erases the line so normal output can follow.
    pub fn clear(&self) {
        if !self.enabled {
            return;
        }
        let Ok(mut st) = self.state.lock() else { return };
        if st.shown > 0 {
            let mut err = std::io::stderr().lock();
            let _ = write!(err, "\r{}\r", " ".repeat(st.shown));
            let _ = err.flush();
            st.shown = 0;
        }
        st.last = None;
    }
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// The text of one progress value, at most `MAX_WIDTH` characters.
pub fn render(p: &Progress) -> String {
    let text = match p.stage {
        Stage::Scan => format!("Scanning: {} files", p.done),
        Stage::Read => format!("Reading dates: {}/{}", p.done, p.total),
        Stage::Plan => format!("Planning: {}/{}", p.done, p.total),
        Stage::Apply => {
            let pct = (p.done * 100).checked_div(p.total).unwrap_or(0);
            let mut t = format!("Applying {}/{} ({pct}%)", p.done, p.total);
            if let Some(eta) = p.eta() {
                t.push_str(&format!(" ETA {}", clock(eta)));
            }
            if let Some(name) = &p.current {
                t.push_str("  ");
                t.push_str(name);
            }
            t
        }
    };
    if text.chars().count() > MAX_WIDTH {
        let cut: String = text.chars().take(MAX_WIDTH - 3).collect();
        format!("{cut}...")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(stage: Stage, done: usize, total: usize, current: Option<&str>) -> Progress {
        Progress {
            stage,
            done,
            total,
            current: current.map(str::to_string),
            bytes_done: 0,
            bytes_total: 0,
            elapsed: Duration::from_secs(10),
        }
    }

    #[test]
    fn stages_render_their_counters() {
        assert_eq!(render(&p(Stage::Scan, 256, 0, None)), "Scanning: 256 files");
        assert_eq!(render(&p(Stage::Read, 200, 400, None)), "Reading dates: 200/400");
        assert_eq!(render(&p(Stage::Plan, 4, 4, None)), "Planning: 4/4");
        assert_eq!(
            render(&p(Stage::Apply, 1, 4, Some("a.jpg"))),
            "Applying 1/4 (25%) ETA 00:30  a.jpg"
        );
    }

    #[test]
    fn long_names_are_cut_to_the_width() {
        let long = "x".repeat(200);
        let t = render(&p(Stage::Apply, 0, 4, Some(&long)));
        assert_eq!(t.chars().count(), MAX_WIDTH);
        assert!(t.ends_with("..."));
    }
}
