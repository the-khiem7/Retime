//! Command-line definition (CLI-1): commands, flags and help text.

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

const ABOUT: &str = "Writes the date found in a media file name into its metadata and file times.";

const LONG_ABOUT: &str = "\
Writes the date found in a media file name into its metadata and file times.

Retime reads the capture date out of names such as IMG_20250105_220723.jpg or
VID20250105215316.mp4, compares it with the date stored in the file, and writes it
where a photo library looks for it. The command line shares every rule with the
Retime window: the same patterns, selection rules, writers, undo journal and report.

Nothing is written by 'scan' or 'plan'. 'apply' asks before it writes (default No)
unless --yes is given, and 'apply --dry-run' shows what would be written.";

const AFTER_HELP: &str = "\
EXIT CODES:
  0  success
  1  some files failed (apply, undo)
  2  invalid arguments or path, or apply refused without --yes on a non-interactive input
  3  ExifTool missing or not version 13.68
  4  cancelled (Ctrl+C, or No at the apply prompt)

EXAMPLES:
  retime-cli scan D:\\Photos --recursive
  retime-cli plan D:\\Photos -r --tz Asia/Ho_Chi_Minh --json
  retime-cli apply D:\\Photos -r --dry-run
  retime-cli apply D:\\Photos -r --yes --csv result.csv
  retime-cli undo --list
  retime-cli undo 20261215T101530Z-0a1b
  retime-cli test-name IMG_20250105_220723.jpg 20250229_120000.jpg";

/// Retime command-line tool.
#[derive(Parser, Debug)]
#[command(
    name = "retime-cli",
    bin_name = "retime-cli",
    version,
    about = ABOUT,
    long_about = LONG_ABOUT,
    after_help = AFTER_HELP,
    propagate_version = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Print one JSON document on stdout instead of text (schema in the usage guide).
    #[arg(long, global = true)]
    pub json: bool,

    /// Print only the final line, and errors.
    #[arg(short, long, global = true, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Print one line per file.
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// List the media files of a folder with the date found in each name (no metadata read).
    Scan(ScanArgs),
    /// Read the metadata of every file and show what apply would do (writes nothing).
    Plan(PlanArgs),
    /// Write the name dates into the files, with an undo journal.
    Apply(ApplyArgs),
    /// Restore the files of an earlier run from its journal, or list the runs.
    Undo(UndoArgs),
    /// List the built-in name patterns with an example and its result.
    Patterns(PatternsArgs),
    /// Show the detection result and every candidate for one or more file names.
    TestName(TestNameArgs),
}

/// What to look at: the folder and how to scan and read names.
#[derive(Args, Debug)]
pub struct SourceArgs {
    /// The folder to scan. Surrounding quotes of a pasted path are removed.
    pub folder: String,

    /// Also scan sub-folders.
    #[arg(short, long)]
    pub recursive: bool,

    /// Only these types: image, video, audio, or single extensions such as jpg (comma separated).
    #[arg(long, value_name = "LIST", value_delimiter = ',')]
    pub types: Vec<String>,

    /// Time zone of the names: an IANA name such as Asia/Bangkok, or 'system'.
    #[arg(long, value_name = "ZONE", default_value = "system")]
    pub tz: String,

    /// Leave out hidden and system files (they are listed, and never preselected, by default).
    #[arg(long)]
    pub exclude_hidden: bool,

    /// A custom pattern, `ID=REGEX` or just `REGEX` (repeatable). The expression needs the named
    /// groups year, mon, day and hour, minute, second (or none for a date-only name), or epoch.
    #[arg(long, value_name = "PATTERN")]
    pub pattern: Vec<String>,
}

/// How a plan is made and shown.
#[derive(Args, Debug)]
pub struct PlanOpts {
    /// Set creation, last-write and last-access times to the name date (default).
    #[arg(long, overrides_with = "no_file_times")]
    pub file_times: bool,

    /// Leave the file times as they are.
    #[arg(long, overrides_with = "file_times")]
    pub no_file_times: bool,

    /// Which rows to write: the preselection rules, every detected row, or only the rows whose
    /// metadata date differs from the name date.
    #[arg(long, value_enum, default_value_t = SelectRule::Default)]
    pub select: SelectRule,

    /// Write the report as a CSV file (UTF-8 with a byte order mark).
    #[arg(long, value_name = "PATH")]
    pub csv: Option<PathBuf>,
}

impl PlanOpts {
    pub fn set_file_times(&self) -> bool {
        !self.no_file_times
    }
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectRule {
    /// Missing or bogus dates are selected; a valid differing date is flagged and not selected;
    /// hidden files are not selected.
    Default,
    /// Every row that can be written, flagged and hidden rows included.
    AllDetected,
    /// Every writable row whose metadata date differs from the name date (flagged rows
    /// included, rows that already match excluded).
    Mismatched,
}

impl SelectRule {
    pub fn name(self) -> &'static str {
        match self {
            SelectRule::Default => "default",
            SelectRule::AllDetected => "all-detected",
            SelectRule::Mismatched => "mismatched",
        }
    }
}

#[derive(Args, Debug)]
pub struct ScanArgs {
    #[command(flatten, next_help_heading = "What to scan")]
    pub source: SourceArgs,
}

#[derive(Args, Debug)]
pub struct PlanArgs {
    #[command(flatten, next_help_heading = "What to scan")]
    pub source: SourceArgs,
    #[command(flatten, next_help_heading = "Plan")]
    pub opts: PlanOpts,
}

/// Where the undo journal lives.
#[derive(Args, Debug)]
pub struct JournalArgs {
    /// The journal folder (default %LOCALAPPDATA%\Retime\journal).
    #[arg(long, value_name = "DIR")]
    pub journal: Option<PathBuf>,
}

/// What to do about an interrupted run found at the start.
#[derive(Args, Debug)]
pub struct RecoverArgs {
    /// Roll back an interrupted run found at the start without asking.
    #[arg(long, conflicts_with = "no_recover")]
    pub recover: bool,

    /// Do not offer to roll back an interrupted run.
    #[arg(long)]
    pub no_recover: bool,
}

#[derive(Args, Debug)]
pub struct ApplyArgs {
    #[command(flatten, next_help_heading = "What to scan")]
    pub source: SourceArgs,
    #[command(flatten, next_help_heading = "Plan")]
    pub opts: PlanOpts,
    #[command(flatten, next_help_heading = "Journal and recovery")]
    pub journal: JournalArgs,
    #[command(flatten, next_help_heading = "Journal and recovery")]
    pub recover: RecoverArgs,

    /// Copy each original beside it as NAME_original.EXT before writing.
    #[arg(long, alias = "backup", help_heading = "Apply")]
    pub keep_original: bool,

    /// Show what would be written and write nothing, not even a journal.
    #[arg(long, help_heading = "Apply")]
    pub dry_run: bool,

    /// Do not ask for confirmation.
    #[arg(short, long, help_heading = "Apply")]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct UndoArgs {
    /// The run to restore (default: the newest run).
    pub run_id: Option<String>,

    /// List the runs of the journal and stop.
    #[arg(long)]
    pub list: bool,

    #[command(flatten, next_help_heading = "Journal and recovery")]
    pub journal: JournalArgs,

    /// Delete the temporary files an interrupted run left behind, without asking.
    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct PatternsArgs {
    /// Time zone used to show the example results.
    #[arg(long, value_name = "ZONE", default_value = "UTC")]
    pub tz: String,

    /// A custom pattern to list first, `ID=REGEX` or `REGEX` (repeatable).
    #[arg(long, value_name = "PATTERN")]
    pub pattern: Vec<String>,
}

#[derive(Args, Debug)]
pub struct TestNameArgs {
    /// File names to test (names only, no folders).
    #[arg(required = true)]
    pub names: Vec<String>,

    /// Time zone of the names: an IANA name, or 'system'.
    #[arg(long, value_name = "ZONE", default_value = "system")]
    pub tz: String,

    /// A custom pattern, `ID=REGEX` or just `REGEX` (repeatable).
    #[arg(long, value_name = "PATTERN")]
    pub pattern: Vec<String>,
}
