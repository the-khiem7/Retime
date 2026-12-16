---
baseline_schema: "3.1.0"
pack: "retime"
document: "sourcecode"
status: "draft"
updated: "2026-12-16"
code_ref: "611a603"
---

# Retime - architecture

Implemented for Phase 0 to Phase 3 (workspace, detection, scan, read, plan, writers, journal, undo, report) , Phase 4 (window), Phase 5 (command line) and Phase 6 (packaging); planned for the rest (the MSI of Phase 7). Choices were measured by the three spikes (`docs/spikes/`); the spike prototypes under `spikes/` stay as reference and are not workspace members (`exclude = ["spikes"]`).

## Workspace

A Cargo workspace (resolver 2, edition 2021, toolchain 1.100.1 from `rust-toolchain.toml`) with four crates under `crates/`:

- `retime-core`: library, no UI, no console output. All behavior lives here.
- `retime-app`: Slint GUI executable `retime.exe` (`retime.exe [folder]` scans the folder at start); see the GUI section. `build.rs` compiles `ui/app.slint` with style Fluent and embeds `assets/retime.ico` and the version resource with `winresource` (RTM-D47). Generated Slint code is wrapped in a module that is exempt from the project lints.
- `retime-cli`: headless executable `retime-cli.exe` (the name `retime.exe` belongs to the window, PKG-1), built with `clap` derive. Calls the same core functions as the window; modules below, usage and JSON schema in `retime.useguide.md`.
- `retime-fixtures`: dev crate and `gen-fixtures` binary. Builds tiny synthetic media in pure Rust (no external tool); core tests use it as a dev-dependency.

Other top-level files and folders: `docs/` (this pack and the spike reports), `scripts/` (`fetch-exiftool.ps1`, `check.ps1`, `make-real-fixtures.ps1`, `gui-smoke.ps1`, `gui-screenshots.ps1`, and for Phase 6 `package.ps1`, `verify-package.ps1`, `licenses.ps1`; see the Packaging section), `vendor/` (git-ignored, fetched tools), `tests/fixtures/generated/` (git-ignored, written by the fixture crate; `scratch/<test>/` holds one clean folder per test), `dist/` (git-ignored, packaging output), `clippy.toml` (`unwrap` and `print` allowed in tests), `rustfmt.toml` (`max_width = 110`).

Workspace lints: `unsafe_code = "deny"` (allowed only in the private module `winfs`, around `ReplaceFileW` and `GetDiskFreeSpaceExW`), `clippy::unwrap_used`, `dbg_macro` and `todo` denied, `print_stdout` and `print_stderr` warned (the CLI crate allows `print_stdout`). `scripts/check.ps1` runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`; on a machine whose execution policy blocks scripts, start it with `-ExecutionPolicy Bypass`.

## Modules of retime-core

Public API as built. Errors are `retime_core::Error` (`thiserror`): `NotAFolder`, `Cancelled`, `UnknownZone`, `SystemZone`, `InvalidPattern`, `ExifToolMissing`, `ExifToolVersion`, `ExifToolProcess`, `Damaged`, `Io`, `Time`, `WriteFailed`, `VerifyFailed`, `Changed` (a file differs from what the journal recorded), `Journal`.

- `kinds`: `Kind` (Image, Video, Audio), `Engine` (ExifTool, QuickTime, Audio, AudioAndQuickTime, FileTimesOnly), `Capability` and the table `CAPABILITIES` (26 extensions of SCN-5 with engine and written fields); `lookup(ext)`, `capability_of(name)`, `extension_of(name)`, `stem_of(name)` (SCN-9).
- `patterns`: `Pattern`, `PatternKind` (DateTime, EpochMillis, EpochSeconds, EpochAuto, DateOnly), `Precision`, `PatternSet::builtin()` (17 patterns, compiled once in a `OnceLock`), `PatternSet::with_custom(&[CustomPattern])` (custom first, unique ids), `CustomPattern::compile()` (group contract, aliases `y M d h m s`). Every body is wrapped as `(?:^|[^0-9])(?P<span>BODY)(?:$|[^0-9])`.
- `detect`: `detect(&PatternSet, file_name, &DetectContext) -> Detection` (all `Candidate` values, the winner index, the result or `FailReason`); `ParsedDate` (Local wall, Instant, DateOnly); `DetectContext { max_year }` (default current UTC year plus 1); `test_custom_pattern(&CustomPattern, samples, ctx) -> Vec<SampleResult>`. Emits `tracing` trace events per candidate under the target `retime::detect` (DET-11).
- `time`: `Zone` (`system()`, `named()`, `utc()`, `resolve_local()` with the `compatible` rule, `local()`, `offset_at()`), `Resolved`, `Local`, `DstWarning` (Gap, Fold), `wall()`, `instant_with_offset()`, `utc_wall()`, `max_accepted_year()`, `format_display()`, `format_exif()`, `format_offset()`. The only module that calls `jiff` conversions.
- `job`: `JobControl` (shared cancel flag and a progress callback, cheap to clone), `Progress`, `Stage` (Scan, Read, Plan, Apply).
- `scan`: `scan(root, &ScanOptions, &JobControl) -> ScanResult` (`files: Vec<ScannedFile>`, `errors: Vec<ScanError>`, counters, `cancelled`); `ScanOptions { recursive, kinds, extensions, include_hidden }` (a file passes when it matches the kind list or the extension list; both empty lists everything supported); `ScannedFile` (path, name, stem, ext, capability, hidden, size, created, modified); `ScanErrorKind` (AccessDenied, PathTooLong, NotFound, Other); `normalize_input_path()` strips pasted quotes. Walks with `walkdir` without following links.
- `engine::exiftool`: `locate()` (next to the executable, then `vendor/exiftool/exiftool.exe` upward from the executable and the working directory, never `PATH`), `check_version()` (13.68), `Session` (`start`, `start_with_timeout`, `exec(&[String]) -> Output { stdout, stderr, status }`, `close`), `PINNED_VERSION`, `DEFAULT_TIMEOUT`. One `-stay_open True -@ -` process, `-charset filename=utf8` on every command, `-echo4 RETIME_END:${status}` end marker, per-command timeout that kills the process, no console window. Write side (RTM-D42): `image_edits(ext, wall, offset) -> Vec<Edit>` (the tags of the capability matrix, never QuickTime), `write_copy(session, src, dst, edits)` (`-m -o <dst>`; success needs status 0, `1 image files created` and no `Error` line), `write_copy_retrying` with `ILOC_ERROR`, `ILOC_ATTEMPTS` (8) and `is_iloc_error` (RTM-D40), `read_tags(session, path, tags)` (`-j -G0 -a -m`), `same_date_text`.
- `engine::heif`: `item_payloads(path)` (item id to payload bytes from `meta/iloc`, construction methods 0 and 1), `same_image_items(original, written)` (every original item unchanged, the EXIF item excepted).
- `engine::qt`: read-side atom walker `scan(path) -> Scan { fields, keys, moov_at_end, moov_large_size }` with `Field` (kind Mvhd, Tkhd or Mdhd, file offset, width 4 or 8, creation and modification seconds since 1904), `KeysItem` for `com.apple.quicktime.creationdate`, `to_unix()`, `QT_EPOCH_DELTA`. A child that leaves its parent, a truncated file or a missing `moov` or `mvhd` is `Error::Damaged`. Write side: `Target { unix, wall, offset_seconds }`, `plan_patch(path, &Target) -> Patch` (no write; refuses a damaged tree and a date a version 0 atom cannot hold; a `Keys` string of unknown shape stays and adds a warning), `Patch { new_seconds, fields: Vec<FieldChange>, keys: Option<KeysChange>, warnings }` (serializable, journaled before the write), `write_patch` (fixed-width writes, re-scan, original values written back on any mismatch), `revert_patch` (idempotent undo; `Changed` when a field holds neither value), `shape_matched_string(old, &Target)` (RTM-D24), `to_qt_seconds`. A read-only file is made writable for the patch and read-only again.
- `engine::audio`: `AudioChange` (tag type, whether it existed, old date, old year, new text, ID3v2.3 flag), `date_text(wall)`, `plan`, `write_to_copy`, `read_date`, `restore_in_copy`. The WAV target is the RIFF INFO tag; an ID3v2.3 MP3 is saved with `use_id3v23(true)`.
- `filetimes`: `FileTimes { created, modified, accessed }` with `read`, `all(unix)`, `ticks()`, `from_ticks`; `set(path, &FileTimes)` through a `FILE_WRITE_ATTRIBUTES` (0x100) handle (RTM-D31); `to_ticks`, `from_ticks`, `from_unix`.
- `read`: `read_all(files, exiftool_path, &JobControl) -> Vec<ReadOutcome>`, `read_native_only()`, `read_with_exiftool()`; `MetaDate { value, raw, field, source }`, `MetaValue` (Instant, Wall with optional offset, Day, Year), `ReadSource` (NomExif, Lofty, NativeQuickTime, ExifTool), `ReadOutcome { date, error, attempts }`. Chains: EXIF images `nom-exif` then ExifTool; GIF, BMP, AVI, MKV, WEBM, MPG, MPEG and AAC ExifTool only; MP4, M4V, MOV and 3GP native scanner, then `nom-exif`, then ExifTool; MP3, FLAC, OGG and WAV `lofty` then ExifTool; M4A `lofty`, then the native scanner, then ExifTool. The ExifTool batch is one `-j -G1 -m` command per 200 paths.
- `plan`: `plan_row()`, `build_plan()`, `Plan` (rows, scan errors, zone name; `summary()`, `selected_count()`, `select_all()`, `select_none()`, `invert_selection()`, `select_flagged()`, `toggle()`), `PlanRow` (file, detection, `name_date`, `current`, `read_error`, `delta_seconds`, `status`, `rule`, `selectable`, `selected`, `engine`, `warnings`; `is_mismatched()`, `will_write()`), `RowStatus` (Ready, Flagged, Unchanged, NoMatch, Unsupported, FileTimesOnly, then Written, Skipped, Failed, Cancelled for apply), `SelectionRule`, `BogusReason`, `NameDate`, `TimeSource`, `PlanSummary`, `PlanOptions { zone, set_file_times }`, `COPY_STAMP_WINDOW`.
- `pipeline`: `plan_folder(root, &PipelineOptions, &JobControl) -> Plan` runs scan, detect (once per file), read and plan; both the window and the command line call it.
- `verify`: `verify_with(path, ext, &NameDate, &Zone, Option<&mut Session>) -> VerifyReport { difference_seconds, ok }` and `verify_file(path, &NameDate, &Zone)`: the product reader chain reads the file back and the instant must be within `TOLERANCE_SECONDS` (1) of the name date (SAF-1).
- `apply`: `ApplyOptions { zone, set_file_times, backup_original, dry_run, journal_dir, exiftool }` (`ApplyOptions::new(zone)`: file times on, backup off), `apply(&Plan, &ApplyOptions, &JobControl) -> ApplyReport`, `apply_with(.., on_file)` (a callback per finished file), `Outcome` (Written, Skipped, Unsupported, Failed(reason), Cancelled; `label()`), `FileOutcome { index, path, outcome, engine, fields, warnings, retries }`, `ApplyReport { run_id, dry_run, outcomes, warnings, journal, cancelled }` (`written()`, `failed()`, `apply_to_plan()`), `backup_path()` (`<stem>_original<.ext>`), `space_warnings()` (SAF-6). Per file: old file times, planned operations, journal `begin` (synced), then the engine: ExifTool and `lofty` write a temporary copy `.retime-<run>-<seq>-w.<ext>` in the same folder, the copy is checked and read back, `ReplaceFileW` swaps it in; the QuickTime patch writes in place and is re-scanned and read back; file times are set last and read back; journal `end`. A failure removes the temporary file and rolls back an in-place change.
- `journal` (RTM-D41): `journal_dir()`, `Journal` (`create`, `open_append`, `begin`, `end`, `end_with_retries`), `JournalEntry { seq, path, engine, ops, temp, backup, times_old, times_new }` (`fields()` gives the `(field, old, new)` list of WRT-9), `Op` (Exif, Quicktime, Audio), `TagChange`, `RunHeader`, `EntryStatus` (Pending, Done, Failed, RolledBack, Undone), `read_log() -> RunLog`, `LoggedEntry { entry, status, message, retries }`, `list_runs() -> Vec<RunSummary>`, `UndoOptions { journal_dir, exiftool }`, `undo_with`, `undo`, `recover_with`, `recover`, `UndoReport { restored, skipped, failed, stale_temps }`, `remove_stale_temps()`.
- `job` (also): `Progress` carries `bytes_done`, `bytes_total`, `elapsed` and `eta()` for apply; `ApplyJob::start(plan, opts)` runs apply on a thread named `retime-apply`, `cancel()`, `poll() -> Batch { progress, files, finished }` (the newest progress value and every finished file since the last call, for a 50 ms timer), `wait() -> ApplyReport`.
- `report`: `Report::from_plan`, `Report::from_run` (every plan row; `WouldWrite` for a dry run; unselected rows `Skipped`), `ReportRow` (the ten columns of RPT-2 plus `retries`), `Counters`, `updated_line()` (`Updated X of Y`), `parse_hint()`, `failures()`, `to_csv()` (UTF-8 BOM, CRLF, quoted cells), `write_csv()`, `CSV_HEADER`.
- Private: `fsutil` (temporary names, `copy_for_edit`, `replace` and `replace_counted` keeping a read-only original read-only, `retry_busy` with `TRANSIENT_OS_ERRORS` 32, 33, 1175, `BUSY_ATTEMPTS` 10 and `busy_delay` 25, 50, 100, 200, then 300 ms, RTM-D45; `FileOutcome::replace_retries` and the journal end record keep the count) and `winfs` (`ReplaceFileW`, `GetDiskFreeSpaceExW` on extended-length paths).

## Modules of retime-cli

Binary only (`anyhow`, no library target). Exit codes are `common::Code`; a run-ending error is classified by `common::code_of` (`UsageError`, `NotAFolder`, `UnknownZone`, `SystemZone`, `InvalidPattern` give 2; `ExifToolMissing`, `ExifToolVersion`, `ExifToolProcess` give 3; `Cancelled` gives 4; anything else gives 1).

- `main`: parses with clap (usage errors exit 2 by clap itself), builds `common::Mode`, installs Ctrl+C, runs the command, prints the error (and a JSON error document with `--json`), returns the exit code.
- `cli`: the clap definitions: `Cli` (global `--json`, `--quiet`, `--verbose`), `Command` (`Scan`, `Plan`, `Apply`, `Undo`, `Patterns`, `TestName`), `SourceArgs`, `PlanOpts` (`--file-times`/`--no-file-times`, `--select`, `--csv`), `SelectRule` (`default`, `all-detected`, `mismatched`), `JournalArgs`, `RecoverArgs`, help text with the exit code table and examples.
- `common`: `Code`, `UsageError`, `code_of`, `Mode`, `source()` (folder with quotes removed, zone, `--types`, `--pattern`, all checked before any work), `require_exiftool()` (`locate` plus `check_version`), `make_plan()` (the shared `pipeline::plan_folder` call with progress and the cancel flag), `select()` (applies a `SelectRule`; `default` keeps the plan's own SEL preselection).
- `scan_cmd`, `plan_cmd`, `apply_cmd`, `undo_cmd`, `info_cmd` (`patterns`, `test-name`): one `run` each. `apply_cmd::decide(yes, dry_run, interactive, answer)` is the rule of CLI-2 (`Go`, `Declined`, `Refuse`). `apply_cmd::run` calls `apply::apply_with` on the main thread with the shared cancel flag and a per-file callback for verbose output, then `Report::from_run`.
- `recover`: `offer()` lists runs with unfinished files (`journal::list_runs`), then rolls them back (`journal::recover_with`) on `--recover` or a Yes, and deletes stale temporary files only after a Yes or `--yes`.
- `prompt`: `confirm()` (only `y` or `yes` answers Yes), `ask()`, `interactive()` (stdin is a terminal, or the environment variable `RETIME_ASSUME_INTERACTIVE` is set; it exists for tests).
- `render`: `emit` and `note` (stdout and stderr lines that ignore a closed pipe), `emit_json`, `SCHEMA_VERSION` (1), the row, counter and candidate builders for the JSON documents, the text summary and row table.
- `progress`: `Line`, one updating stderr line (`\r`, at most every 100 ms, cut to 78 characters), enabled only when stderr is a terminal and not `--quiet`; `render()` is the text of a `Progress` value.
- `console`: the only module with `unsafe` (`windows-sys` feature `Win32_System_Console`): `install_ctrl_c()` (Ctrl+C and Ctrl+Break set the shared cancel flag and are swallowed) and `enable_ansi()` (colour only on a terminal, without `NO_COLOR`, and not with `--json`).

Also added for the window: `time::zone_names()` (sorted IANA names of the bundled database) and one `Progress` value per file from `journal::undo_with`. `settings` and `logging` live in the window crate (GUI section), not in the core.
## Data flow

```mermaid
graph LR
  A[scan] --> B[detect]
  B --> C[read]
  C --> D[plan]
  D --> E[apply]
  E --> F[journal]
  E --> G[verify]
  E --> H[report]
  F --> I[undo]
```

`pipeline::plan_folder` runs scan, detect, read and plan. Detection runs once per file and its result travels in the plan row to apply and report. Apply picks an engine by extension from `kinds`, writes, verifies, replaces, then sets file times last (after the last read), and appends to the journal before and after each file.

## Key types

- `Detection`: all `Candidate` values (pattern id, table index, kind, start, matched text, parsed date or reason), the winner, and the result (`ParsedDate` or `FailReason::{NoPattern, InvalidDate, OutOfRange}`).
- `MetaDate`: the current metadata date as the file stores it (instant, wall clock with optional offset, day or year) with its source reader.
- `PlanRow`: path data, detection, name date in the chosen zone, current metadata date, status, selection rule, engine, warnings.
- `Outcome`: `Written`, `Skipped`, `Unsupported`, `Failed(reason)`, `Cancelled`.

## Crates

Pinned exactly in the root `Cargo.toml` (`[workspace.dependencies]`; versions measured in the spikes):

| Crate | Version | Use |
|---|---|---|
| `slint` | `=1.19.1` | GUI; features `std`, `backend-winit`, `compat-1-2`, `renderer-femtovg`, `renderer-software`, `unstable-winit-030`, `raw-window-handle-06`; default features off; no Skia |
| `slint-build` | `=1.19.1` | build script; style Fluent |
| `jiff` | `=1.1.1` | dates, zones, offsets |
| `regex` | `=1.13.2` | detection patterns |
| `nom-exif` | `=3.8.0` | metadata read (pulls `chrono` as a transitive dependency; Retime code does not use it) |
| `lofty` | `=0.26.0` | audio tag read and write |
| `walkdir` | `=3.1.1` | folder walk |
| `thiserror` | `=2.0.21` | core error type |
| `anyhow` | `=1.0.105` | binaries only |
| `clap` | `=4.6.10` | CLI arguments (`derive`) |
| `serde_json` | `=1.0.157` | ExifTool JSON output; the JSON documents of the command line |
| `tracing` | `=0.1.45` | trace events |
| `serde` | `=1.0.230` | journal lines (`derive`) |
| `windows-sys` | `=0.101.0` | `ReplaceFileW`, `GetDiskFreeSpaceExW` (features `Win32_Foundation`, `Win32_Storage_FileSystem`; the command line adds `Win32_System_Console`) |

In the manifest since Phase 4: `rfd` `=0.18.0` (folder and save dialogs), `tracing-subscriber` `=0.3.24` (log file of JOB-5; features `fmt`, `std`, `registry`, `ansi`), `png` `=0.18.1` (the window's own screenshot hook; already in the tree through Slint). `chrono` and `little_exif` are not used by Retime code (RTM-D20, RTM-D25). `filetime` only if `std::fs::FileTimes` proves insufficient.

Release profile: `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip=true`, `#![windows_subsystem = "windows"]` for the GUI (no console; nothing prints with `println!`).

## Packaging

- `scripts/package.ps1 [-SkipChecks] [-SkipVerify]`: reads the version from `[workspace.package]`, runs `check.ps1`, `licenses.ps1 -Mode Check` and (when missing) `fetch-exiftool.ps1`, requires ExifTool 13.68, runs `cargo build --release -p retime-app -p retime-cli`, checks the PE subsystem (GUI 2, CLI 3), the icon group, the version resource and `retime-cli --version`, assembles `dist/Retime-<version>-win-x64/` (executables, `exiftool/`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, `THIRD_PARTY_LICENSES.txt`, `README.txt`), zips it (forward-slash entries, optimal compression), writes `<zip>.sha256` and calls `verify-package.ps1`.
- `scripts/verify-package.ps1 [-Zip path] [-Keep]`: unpacks into `%TEMP%\retime-verify-<id>`, removes ExifTool from PATH, runs the CLI flow and the two window hooks, prints the numbers, exits 1 on a failed check.
- scripts/licenses.ps1 -Mode Check|Write|Texts|Report: license review and the generated crate table (RTM-D47).
- Build dependency `winresource =0.1.34` (workspace dependency, used by `retime-app/build.rs` only); the Windows SDK `rc.exe` is needed to build the window.

## Tests

- `crates/retime-core/src/*`: unit tests for `kinds`, `patterns`, `time`, `read` text parsing.
- `crates/retime-core/tests/detect_cases.rs`: the 121 detection cases and the detection rules; `scan.rs`, `read.rs`, `plan.rs`: scan, read chains and plan rules on generated files (they need `vendor/exiftool/exiftool.exe`); `matrix.rs`: write, read back, undo, read back for each of the 26 extensions; `apply.rs`: interrupted runs, cancel, the background job, file times on and off, failed, locked, missing and read-only files, dry run, backup, undo safety, names and long paths, zones, `Keys` shapes, report and CSV, the HEIF retry, a file held open by another program for 1.2 s (written after retries) and for 4 s (failed, byte-identical); `common/mod.rs`: fixtures per extension and helpers.
- `tests/fixtures/real/`: `photo.heic` and `photo.avif` from real encoders, rebuilt by `scripts/make-real-fixtures.ps1` (RTM-D43).
- `crates/retime-fixtures/tests/fixtures.rs`: generator checks (size limit, determinism, checksums).
- `crates/retime-cli/tests/cli.rs` (26 tests): the command line on generated fixtures against the core (`plan_json_gives_the_rows_the_core_gives`, `apply_yes_writes_what_the_core_reads_back_and_undo_restores`), the prompt and refusal, exit codes 1 to 4, recovery, Ctrl+Break, `--select`, `--types`, custom patterns, CSV, `patterns`, `test-name` and the exact JSON key sets. Unit tests (10) sit in `common`, `console`, `progress`, `prompt` and `apply_cmd`.

## Threading

The GUI thread owns Slint. Scan, read and apply run on worker threads and send events through a channel; the worker keeps an atomic counter and a batch of finished row indices and the GUI receives them through `slint::invoke_from_event_loop` coalesced to at most one call every 50 ms (never per row). Cancel is an `AtomicBool` checked per file (`job::JobControl`, already used by scan and read). One ExifTool process serves a whole apply run. As built in the window: a 50 ms Slint `Timer` polls the worker (`job::ApplyJob::poll` for apply; `jobs::Bg` for scan, undo, recovery and the ExifTool check keeps only the newest `Progress` and a result channel), so the worker never calls into Slint; finished files call `row_changed` for their visible row.

## GUI

Built in Phase 4 in `crates/retime-app`.

- `main.rs`: `#![windows_subsystem = "windows"]`; reads the folder argument, the settings and the log, installs the test backend when `RETIME_AUTOTEST` is set, starts `app::App`.
- `app.rs`: `App` owns the window, the settings, `TableData`, the running job and the 50 ms timer. Start-up: `exiftool::locate` and `check_version` on a worker (a missing `exiftool/` next to the exe, or `vendor/exiftool/` above it in development, gives a blocking message whose only button quits); then `journal::list_runs` counts pending entries and, when there are any, asks before `journal::recover_with` (default Later), and offers to delete stale temporary files (`remove_stale_temps`). Scan runs `pipeline::plan_folder` on a worker with scan, read and plan progress and cancel (JOB-3). Apply asks for a confirmation summary (files per engine, zone, file times, `_original`, `space_warnings`, journal) whose default and Enter button is Cancel, runs `job::ApplyJob`, shows current file, files, bytes, elapsed and `eta()` with Cancel, then the result screen (`Report::from_run`, `updated_line`, `parse_hint`, per-file outcomes with a failures-only switch, CSV through `write_csv` and a parented save dialog, Undo this run through `journal::undo_with`). Dry run uses the same path with `dry_run`. The detail panel runs a one-row dry run to list the fields of WRT-9. Closing the window during a job cancels it first.
- `table.rs`: `TableData` (the plan, precomputed sort keys, `view: Vec<u32>`, inverse `pos`), `Column` (name, pattern, name date, metadata date, delta, precision, status), text filter on name and folder, mismatched only, `STATUS_FILTER_LABELS`, `select_shown`, `clear_shown`, `invert_shown`, `select_flagged`, `toggle`, `row_text`, `detail` (every candidate, the winner, `selection_reason` of the SEL rules), `format_delta`, `status_kind` (colour class).
- `model.rs`: `TableModel`, a `slint::Model` that builds a `RowItem` only when the `ListView` asks (RTM-D28).
- `jobs.rs`: `Bg<T>` worker with cancel flag, newest progress and result; `group`, `format_bytes`, `format_clock`, `eta_from`.
- `settings.rs`: `AppPaths` (`%LOCALAPPDATA%\Retime\logs`, `\journal`, settings in `%APPDATA%\Retime\settings.json`; `RETIME_DATA_DIR` moves all three into one folder), `Settings` (JOB-6 fields plus type filter and hidden switch; a missing or damaged file gives the defaults), `parse_extensions`, `scan_options`.
- `logging.rs`: one `tracing-subscriber` fmt layer writing `retime-YYYYMMDD.log`; Retime targets from DEBUG, other crates ERROR only, the `retime::detect` trace only while the verbose setting is on (JOB-5, DET-11).
- `autotest.rs`: test hook. `RETIME_AUTOTEST` = `apply-undo` (scan, select all selectable, apply, CSV, undo, rescan, JSON to `RETIME_AUTOTEST_OUT`, exit), `apply`, `progress`, `preview`, `confirm`, `empty`, `about`, `settings`, `patterns`. With the hook the window opens off-screen and not activated; `RETIME_SCREENSHOT=<png>` renders the state with `Window::take_snapshot` on the software renderer, saves it and exits.
- `ui/theme.slint`: `Theme` (light and dark status colours, spacing), `Cols` (shared column widths), `StatusChip` (dot plus word), `Counter`, `Tick`, `Modal`, `ButtonRow`. `ui/app.slint`: `MainWindow` (min 1300 x 600 logical px): folder row (Open folder, path field, Rescan, Custom patterns, Undo last run, Settings, About), options card (sub-folders, kinds, extra extensions, zone combo with the resolved name and offset, file times, `_original`), counter strip of PRV-4, filter row, table with sortable header and detail panel, action bar (Dry run, Apply N files), result page, and the modal dialogs confirm, message, progress, About (`AboutSlint`, licences, ExifTool notice, shortcuts), Settings, Custom patterns (live test against the selected names, else the first 50). Shortcuts: Ctrl+O, Ctrl+A, Delete, Space, Up, Down, F5, Esc. A drag over the window shows a drop highlight.
- Renderer: femtovg first, software as the fallback, picked by the winit backend; no Skia.
- Drag and drop: Slint's `DropArea` receives no OS file drags. The `unstable-winit-030` feature and `slint::winit_030::WinitWindowAccessor::on_winit_window_event` match `WindowEvent::DroppedFile` (a file opens its folder) and `HoveredFile`, `HoveredFileCancelled` for the highlight. The folder picker (`rfd::AsyncFileDialog` with `set_parent`) and the pasted path (SCN-1) are the stable path. `slint` is pinned exactly and the drop check reruns on each upgrade.
- Scripts: `scripts/gui-smoke.ps1` (synthetic folder under `%TEMP%`, `apply-undo` hook, WM_NULL through `SendMessageTimeout` every 200 ms, checks of the JSON, journal and log; `-Software` forces `winit-software`), `scripts/gui-screenshots.ps1` (seven states into `docs/screenshots/` through the snapshot hook; folders passed by a relative name so no local path shows).
- Tests (23 unit tests): `table` (row text, filters, sort both ways, SEL-4 commands on shown rows, toggle of an unselectable row, detail candidates and reason, view positions), `settings` (defaults of SCN-2, WRT-6, SAF-5, SCN-7, TZ-1, round trip with a Vietnamese path, damaged file, extensions, scan options, data folder), `logging` (filter, file name), `jobs` (formats, ETA, worker), `autotest` (modes, document, PNG round trip).
