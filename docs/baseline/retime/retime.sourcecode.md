---
baseline_schema: "3.1.0"
pack: "retime"
document: "sourcecode"
status: "draft"
updated: "2026-12-15"
code_ref: "55b2ce5"
---

# Retime - architecture

Implemented for Phase 0 to Phase 3 (workspace, detection, scan, read, plan, writers, journal, undo, report) and Phase 5 (command line); planned for the rest. Choices were measured by the three spikes (`docs/spikes/`); the spike prototypes under `spikes/` stay as reference and are not workspace members (`exclude = ["spikes"]`).

## Workspace

A Cargo workspace (resolver 2, edition 2021, toolchain 1.100.1 from `rust-toolchain.toml`) with four crates under `crates/`:

- `retime-core`: library, no UI, no console output. All behavior lives here.
- `retime-app`: Slint GUI executable `retime.exe`. Phase 0 shell: a window with the version and `AboutSlint` (`ui/app.slint`, `src/main.rs`, `build.rs` with style Fluent). Generated Slint code is wrapped in a module that is exempt from the project lints.
- `retime-cli`: headless executable `retime-cli.exe` (the name `retime.exe` belongs to the window, PKG-1), built with `clap` derive. Calls the same core functions as the window; modules below, usage and JSON schema in `retime.useguide.md`.
- `retime-fixtures`: dev crate and `gen-fixtures` binary. Builds tiny synthetic media in pure Rust (no external tool); core tests use it as a dev-dependency.

Other top-level files and folders: `docs/` (this pack and the spike reports), `scripts/` (`fetch-exiftool.ps1`, `check.ps1`, `make-real-fixtures.ps1`; the packaging script comes in Phase 6), `vendor/` (git-ignored, fetched tools), `tests/fixtures/generated/` (git-ignored, written by the fixture crate; `scratch/<test>/` holds one clean folder per test), `dist/` (git-ignored, packaging output), `clippy.toml` (`unwrap` and `print` allowed in tests), `rustfmt.toml` (`max_width = 110`).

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
- Private: `fsutil` (temporary names, `copy_for_edit`, `replace` keeping a read-only original read-only) and `winfs` (`ReplaceFileW`, `GetDiskFreeSpaceExW` on extended-length paths).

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

Planned modules, not yet present: `settings`, `logging` (Phase 4 and Phase 5).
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

Pinned with `cargo search` on 2026-12-15 and added to the manifest in the phase that first uses them: `rfd` `=0.18.0` (Phase 4 folder dialog), `tracing-subscriber` `=0.3.24` (log file of JOB-5, added with the binaries). `chrono` and `little_exif` are not used by Retime code (RTM-D20, RTM-D25). `filetime` only if `std::fs::FileTimes` proves insufficient.

Release profile: `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip=true`, `#![windows_subsystem = "windows"]` for the GUI (no console; nothing prints with `println!`).

## Tests

- `crates/retime-core/src/*`: unit tests for `kinds`, `patterns`, `time`, `read` text parsing.
- `crates/retime-core/tests/detect_cases.rs`: the 121 detection cases and the detection rules; `scan.rs`, `read.rs`, `plan.rs`: scan, read chains and plan rules on generated files (they need `vendor/exiftool/exiftool.exe`); `matrix.rs`: write, read back, undo, read back for each of the 26 extensions; `apply.rs`: interrupted runs, cancel, the background job, file times on and off, failed, locked, missing and read-only files, dry run, backup, undo safety, names and long paths, zones, `Keys` shapes, report and CSV, the HEIF retry; `common/mod.rs`: fixtures per extension and helpers.
- `tests/fixtures/real/`: `photo.heic` and `photo.avif` from real encoders, rebuilt by `scripts/make-real-fixtures.ps1` (RTM-D43).
- `crates/retime-fixtures/tests/fixtures.rs`: generator checks (size limit, determinism, checksums).
- `crates/retime-cli/tests/cli.rs` (26 tests): the command line on generated fixtures against the core (`plan_json_gives_the_rows_the_core_gives`, `apply_yes_writes_what_the_core_reads_back_and_undo_restores`), the prompt and refusal, exit codes 1 to 4, recovery, Ctrl+Break, `--select`, `--types`, custom patterns, CSV, `patterns`, `test-name` and the exact JSON key sets. Unit tests (10) sit in `common`, `console`, `progress`, `prompt` and `apply_cmd`.

## Threading

The GUI thread owns Slint. Scan, read and apply run on worker threads and send events through a channel; the worker keeps an atomic counter and a batch of finished row indices and the GUI receives them through `slint::invoke_from_event_loop` coalesced to at most one call every 50 ms (never per row). Cancel is an `AtomicBool` checked per file (`job::JobControl`, already used by scan and read). One ExifTool process serves a whole apply run. Planned for Phase 4.

## GUI

Planned for Phase 4.

- Renderer: femtovg first, software as the fallback, picked by the winit backend; no Skia.
- Table: a header row of clickable cells and a `ListView` with one row component per row (real check box, status styling, detail action); not `StandardTableView`.
- Model: a custom `slint::Model` over a Rust-owned `Vec<RowData>`, a `Vec<u32>` view of data indices after filter and sort, and an inverse position map; filter and sort rebuild the view and call `reset()`; a toggle or a finished row calls `row_changed`; sort keys are precomputed per column.
- Drag and drop: Slint's `DropArea` receives no OS file drags. The `unstable-winit-030` feature and `slint::winit_030::WinitWindowAccessor::on_winit_window_event` match `WindowEvent::DroppedFile` (and `HoveredFile`, `HoveredFileCancelled` for a highlight). Several dropped items arrive as several events. The folder picker and the pasted path (SCN-1) are the stable path. `slint` is pinned exactly and the drop check reruns on each upgrade.
