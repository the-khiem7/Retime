//! Shared pieces of the commands: exit codes, argument checks, the plan and the selection rules.

use crate::cli::{SelectRule, SourceArgs};
use crate::progress::Line;
use anyhow::Result;
use retime_core::engine::exiftool;
use retime_core::job::JobControl;
use retime_core::kinds::{self, Kind};
use retime_core::patterns::{CustomPattern, PatternSet};
use retime_core::pipeline::{plan_folder, PipelineOptions};
use retime_core::plan::Plan;
use retime_core::scan::{self, ScanOptions};
use retime_core::time::Zone;
use retime_core::Error as CoreError;
use std::path::PathBuf;
use std::sync::Arc;

/// The exit codes of CLI-3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Success = 0,
    SomeFailed = 1,
    Usage = 2,
    ExifTool = 3,
    Cancelled = 4,
}

/// A wrong argument or path (exit code 2).
#[derive(Debug)]
pub struct UsageError(pub String);

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

pub fn usage(msg: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(UsageError(msg.into()))
}

/// The exit code for an error that ended a command.
pub fn code_of(err: &anyhow::Error) -> Code {
    if err.downcast_ref::<UsageError>().is_some() {
        return Code::Usage;
    }
    match err.downcast_ref::<CoreError>() {
        Some(
            CoreError::NotAFolder { .. }
            | CoreError::UnknownZone { .. }
            | CoreError::SystemZone { .. }
            | CoreError::InvalidPattern { .. },
        ) => Code::Usage,
        Some(
            CoreError::ExifToolMissing { .. }
            | CoreError::ExifToolVersion { .. }
            | CoreError::ExifToolProcess(_),
        ) => Code::ExifTool,
        Some(CoreError::Cancelled) => Code::Cancelled,
        _ => Code::SomeFailed,
    }
}

/// Output switches shared by every command.
#[derive(Debug, Clone, Copy)]
pub struct Mode {
    pub json: bool,
    pub quiet: bool,
    pub verbose: bool,
    /// ANSI colour on stdout.
    pub color: bool,
}

/// The time zone named by `--tz`.
pub fn parse_zone(text: &str) -> Result<Zone> {
    if text.eq_ignore_ascii_case("system") {
        Ok(Zone::system()?)
    } else {
        Ok(Zone::named(text)?)
    }
}

/// The pattern set of the built-ins plus the custom patterns of `--pattern`.
pub fn parse_patterns(items: &[String]) -> Result<PatternSet> {
    if items.is_empty() {
        return Ok(PatternSet::builtin());
    }
    let custom: Vec<CustomPattern> = items
        .iter()
        .enumerate()
        .map(|(i, text)| split_pattern(i + 1, text))
        .collect();
    Ok(PatternSet::with_custom(&custom)?)
}

/// `ID=REGEX` when the text before the first `=` is a plain identifier, else the whole text is
/// the expression and the id is `custom-N`.
fn split_pattern(n: usize, text: &str) -> CustomPattern {
    if let Some((id, body)) = text.split_once('=') {
        let plain = !id.is_empty()
            && id.starts_with(|c: char| c.is_ascii_alphabetic())
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if plain {
            return CustomPattern::new(id, id, body);
        }
    }
    let id = format!("custom-{n}");
    CustomPattern::new(id.clone(), id, text)
}

/// The kind and extension filters of `--types`.
/// The kind list and the extension list of `--types`; `None` means no filter of that sort.
type TypeFilter = (Option<Vec<Kind>>, Option<Vec<String>>);

fn parse_types(items: &[String]) -> Result<TypeFilter> {
    let mut kinds_list = Vec::new();
    let mut exts = Vec::new();
    for raw in items {
        let t = raw.trim().trim_start_matches('.').to_ascii_lowercase();
        match t.as_str() {
            "" => {}
            "image" | "images" => kinds_list.push(Kind::Image),
            "video" | "videos" => kinds_list.push(Kind::Video),
            "audio" => kinds_list.push(Kind::Audio),
            ext if kinds::lookup(ext).is_some() => exts.push(ext.to_string()),
            other => {
                return Err(usage(format!(
                    "unknown type '{other}': use image, video, audio or a supported extension such as jpg"
                )))
            }
        }
    }
    Ok((
        (!kinds_list.is_empty()).then_some(kinds_list),
        (!exts.is_empty()).then_some(exts),
    ))
}

/// The checked arguments of a source folder.
pub struct Source {
    pub folder: PathBuf,
    pub zone: Zone,
    pub scan: ScanOptions,
    pub patterns: PatternSet,
}

/// Checks the folder, zone, types and patterns; every failure is a usage error (exit 2).
pub fn source(args: &SourceArgs) -> Result<Source> {
    let folder = scan::normalize_input_path(&args.folder);
    if !folder.is_dir() {
        return Err(usage(format!("not a folder: {}", folder.display())));
    }
    let (kinds_list, extensions) = parse_types(&args.types)?;
    let scan = ScanOptions {
        recursive: args.recursive,
        kinds: kinds_list,
        extensions,
        include_hidden: !args.exclude_hidden,
    };
    Ok(Source {
        folder,
        zone: parse_zone(&args.tz)?,
        scan,
        patterns: parse_patterns(&args.pattern)?,
    })
}

/// The bundled ExifTool, checked for the pinned version (PKG-2); errors are exit code 3.
pub fn require_exiftool() -> Result<PathBuf> {
    let exe = exiftool::locate()?;
    exiftool::check_version(&exe)?;
    Ok(exe)
}

/// Scans, detects, reads and plans, with progress and the shared cancel flag.
pub fn make_plan(
    src: &Source,
    set_file_times: bool,
    exiftool_exe: PathBuf,
    progress: &Arc<Line>,
    cancel: &Arc<std::sync::atomic::AtomicBool>,
) -> Result<Plan> {
    let mut opts = PipelineOptions::new(src.zone.clone());
    opts.scan = src.scan.clone();
    opts.set_file_times = set_file_times;
    opts.patterns = src.patterns.clone();
    opts.exiftool = Some(exiftool_exe);
    let ctl = JobControl::new()
        .with_cancel_flag(Arc::clone(cancel))
        .with_progress(progress.callback());
    let plan = plan_folder(&src.folder, &opts, &ctl);
    progress.clear();
    Ok(plan?)
}

/// Sets the `selected` flag of every row by `rule`. `Default` keeps the preselection of the plan.
pub fn select(plan: &mut Plan, rule: SelectRule) {
    match rule {
        SelectRule::Default => {}
        SelectRule::AllDetected => plan.select_all(),
        SelectRule::Mismatched => {
            for r in &mut plan.rows {
                r.selected = r.selectable && r.is_mismatched();
            }
        }
    }
}

/// Whether to show the progress line: stderr is a terminal and output is not quiet.
pub fn progress_enabled(mode: &Mode) -> bool {
    use std::io::IsTerminal;
    !mode.quiet && std::io::stderr().is_terminal()
}

/// ANSI styling of status words, only when `color` is on.
pub fn paint(color: bool, code: &str, text: &str) -> String {
    if color {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

/// Colour code of a status word.
pub fn status_color(status: &str) -> &'static str {
    match status {
        "Written" | "WouldWrite" | "Ready" => "32",
        "Flagged" | "FileTimesOnly" | "Cancelled" => "33",
        "Failed" | "ScanError" => "31",
        _ => "2",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_ids_are_split_only_before_a_plain_identifier() {
        let a = split_pattern(1, "mine=(?P<year>[0-9]{4})");
        assert_eq!(a.id, "mine");
        assert_eq!(a.body, "(?P<year>[0-9]{4})");
        let b = split_pattern(2, "(?P<year>[0-9]{4})=x");
        assert_eq!(b.id, "custom-2");
        assert_eq!(b.body, "(?P<year>[0-9]{4})=x");
    }

    #[test]
    fn types_accept_kinds_and_extensions_and_reject_others() {
        let (k, e) = parse_types(&["Image".into(), ".MP3".into()]).expect("types");
        assert_eq!(k, Some(vec![Kind::Image]));
        assert_eq!(e, Some(vec!["mp3".to_string()]));
        let err = parse_types(&["txt".into()]).expect_err("txt is not supported");
        assert_eq!(code_of(&err), Code::Usage);
    }

    #[test]
    fn errors_map_to_the_exit_codes_of_cli_3() {
        let e = |c: CoreError| anyhow::Error::new(c);
        assert_eq!(
            code_of(&e(CoreError::NotAFolder { path: "x".into() })),
            Code::Usage
        );
        assert_eq!(
            code_of(&e(CoreError::UnknownZone { name: "x".into() })),
            Code::Usage
        );
        assert_eq!(
            code_of(&e(CoreError::ExifToolMissing { looked: "x".into() })),
            Code::ExifTool
        );
        assert_eq!(
            code_of(&e(CoreError::ExifToolVersion {
                expected: "13.68".into(),
                got: "1".into()
            })),
            Code::ExifTool
        );
        assert_eq!(code_of(&e(CoreError::Cancelled)), Code::Cancelled);
        assert_eq!(code_of(&e(CoreError::Journal("x".into()))), Code::SomeFailed);
        assert_eq!(code_of(&usage("bad")), Code::Usage);
    }
}
