---
baseline_schema: "3.1.0"
pack: "retime"
document: "sourcecode"
status: "draft"
updated: "2026-12-15"
code_ref: "f6f39eb"
---

# Retime - architecture

Implemented for Phase 0 to Phase 2 (workspace, detection, scan, read, plan); planned for the rest. Choices were measured by the three spikes (`docs/spikes/`); the spike prototypes under `spikes/` stay as reference and are not workspace members (`exclude = ["spikes"]`).

## Workspace

A Cargo workspace (resolver 2, edition 2021, toolchain 1.100.1 from `rust-toolchain.toml`) with four crates under `crates/`:

- `retime-core`: library, no UI, no console output. All behavior lives here.
- `retime-app`: Slint GUI executable `retime.exe`. Phase 0 shell: a window with the version and `AboutSlint` (`ui/app.slint`, `src/main.rs`, `build.rs` with style Fluent). Generated Slint code is wrapped in a module that is exempt from the project lints.
- `retime-cli`: headless executable `retime-cli.exe`, built with `clap`. Phase 0 shell: `--version` and `--help`. Calls the same core functions from Phase 5.
- `retime-fixtures`: dev crate and `gen-fixtures` binary. Builds tiny synthetic media in pure Rust (no external tool); core tests use it as a dev-dependency.

Other top-level files and folders: `docs/` (this pack and the spike reports), `scripts/` (`fetch-exiftool.ps1`, `check.ps1`; the packaging script comes in Phase 6), `vendor/` (git-ignored, fetched tools), `tests/fixtures/generated/` (git-ignored, written by the fixture crate; `scratch/<test>/` holds one clean folder per test), `dist/` (git-ignored, packaging output), `clippy.toml` (`unwrap` and `print` allowed in tests), `rustfmt.toml` (`max_width = 110`).

Workspace lints: `unsafe_code = "deny"` (Phase 3 allows it only around `ReplaceFileW` and attribute handles), `clippy::unwrap_used`, `dbg_macro` and `todo` denied, `print_stdout` and `print_stderr` warned (the CLI crate allows `print_stdout`). `scripts/check.ps1` runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`; on a machine whose execution policy blocks scripts, start it with `-ExecutionPolicy Bypass`.

## Modules of retime-core

Public API as built. Errors are `retime_core::Error` (`thiserror`): `NotAFolder`, `Cancelled`, `UnknownZone`, `SystemZone`, `InvalidPattern`, `ExifToolMissing`, `ExifToolVersion`, `ExifToolProcess`, `Damaged`, `Io`, `Time`, `NotImplemented`.

- `kinds`: `Kind` (Image, Video, Audio), `Engine` (ExifTool, QuickTime, Audio, AudioAndQuickTime, FileTimesOnly), `Capability` and the table `CAPABILITIES` (26 extensions of SCN-5 with engine and written fields); `lookup(ext)`, `capability_of(name)`, `extension_of(name)`, `stem_of(name)` (SCN-9).
- `patterns`: `Pattern`, `PatternKind` (DateTime, EpochMillis, EpochSeconds, EpochAuto, DateOnly), `Precision`, `PatternSet::builtin()` (17 patterns, compiled once in a `OnceLock`), `PatternSet::with_custom(&[CustomPattern])` (custom first, unique ids), `CustomPattern::compile()` (group contract, aliases `y M d h m s`). Every body is wrapped as `(?:^|[^0-9])(?P<span>BODY)(?:$|[^0-9])`.
- `detect`: `detect(&PatternSet, file_name, &DetectContext) -> Detection` (all `Candidate` values, the winner index, the result or `FailReason`); `ParsedDate` (Local wall, Instant, DateOnly); `DetectContext { max_year }` (default current UTC year plus 1); `test_custom_pattern(&CustomPattern, samples, ctx) -> Vec<SampleResult>`. Emits `tracing` trace events per candidate under the target `retime::detect` (DET-11).
- `time`: `Zone` (`system()`, `named()`, `utc()`, `resolve_local()` with the `compatible` rule, `local()`, `offset_at()`), `Resolved`, `Local`, `DstWarning` (Gap, Fold), `wall()`, `instant_with_offset()`, `utc_wall()`, `max_accepted_year()`, `format_display()`, `format_exif()`, `format_offset()`. The only module that calls `jiff` conversions.
- `job`: `JobControl` (shared cancel flag and a progress callback, cheap to clone), `Progress`, `Stage` (Scan, Read, Plan, Apply).
- `scan`: `scan(root, &ScanOptions, &JobControl) -> ScanResult` (`files: Vec<ScannedFile>`, `errors: Vec<ScanError>`, counters, `cancelled`); `ScanOptions { recursive, kinds, extensions, include_hidden }` (a file passes when it matches the kind list or the extension list; both empty lists everything supported); `ScannedFile` (path, name, stem, ext, capability, hidden, size, created, modified); `ScanErrorKind` (AccessDenied, PathTooLong, NotFound, Other); `normalize_input_path()` strips pasted quotes. Walks with `walkdir` without following links.
- `engine::exiftool`: `locate()` (next to the executable, then `vendor/exiftool/exiftool.exe` upward from the executable and the working directory, never `PATH`), `check_version()` (13.68), `Session` (`start`, `start_with_timeout`, `exec(&[String]) -> Output { stdout, stderr, status }`, `close`), `PINNED_VERSION`, `DEFAULT_TIMEOUT`. One `-stay_open True -@ -` process, `-charset filename=utf8` on every command, `-echo4 RETIME_END:${status}` end marker, per-command timeout that kills the process, no console window. Phase 3 writes through the same `exec`.
- `engine::qt`: read-side atom walker `scan(path) -> Scan { fields, keys, moov_at_end, moov_large_size }` with `Field` (kind Mvhd, Tkhd or Mdhd, file offset, width 4 or 8, creation and modification seconds since 1904), `KeysItem` for `com.apple.quicktime.creationdate`, `to_unix()`, `QT_EPOCH_DELTA`. A child that leaves its parent, a truncated file or a missing `moov` or `mvhd` is `Error::Damaged`. Phase 3 adds the in-place patch with these offsets.
- `read`: `read_all(files, exiftool_path, &JobControl) -> Vec<ReadOutcome>`, `read_native_only()`, `read_with_exiftool()`; `MetaDate { value, raw, field, source }`, `MetaValue` (Instant, Wall with optional offset, Day, Year), `ReadSource` (NomExif, Lofty, NativeQuickTime, ExifTool), `ReadOutcome { date, error, attempts }`. Chains: EXIF images `nom-exif` then ExifTool; GIF, BMP, AVI, MKV, WEBM, MPG, MPEG and AAC ExifTool only; MP4, M4V, MOV and 3GP native scanner, then `nom-exif`, then ExifTool; MP3, FLAC, OGG and WAV `lofty` then ExifTool; M4A `lofty`, then the native scanner, then ExifTool. The ExifTool batch is one `-j -G1 -m` command per 200 paths.
- `plan`: `plan_row()`, `build_plan()`, `Plan` (rows, scan errors, zone name; `summary()`, `selected_count()`, `select_all()`, `select_none()`, `invert_selection()`, `select_flagged()`, `toggle()`), `PlanRow` (file, detection, `name_date`, `current`, `read_error`, `delta_seconds`, `status`, `rule`, `selectable`, `selected`, `engine`, `warnings`; `is_mismatched()`, `will_write()`), `RowStatus` (Ready, Flagged, Unchanged, NoMatch, Unsupported, FileTimesOnly, then Written, Skipped, Failed, Cancelled for apply), `SelectionRule`, `BogusReason`, `NameDate`, `TimeSource`, `PlanSummary`, `PlanOptions { zone, set_file_times }`, `COPY_STAMP_WINDOW`.
- `pipeline`: `plan_folder(root, &PipelineOptions, &JobControl) -> Plan` runs scan, detect (once per file), read and plan; both the window and the command line call it.
- `apply`, `journal`, `verify`: typed placeholders for Phase 3. `apply::apply(&Plan, &ApplyOptions, &JobControl) -> Result<ApplyReport>`, `journal::undo(run_id, ctl)`, `journal::recover(ctl)`, `journal::journal_dir()`, `verify::verify_file(path, &NameDate, &Zone)`; each returns `Error::NotImplemented { what, phase: "Phase 3" }`. `Outcome` (Written, Skipped, Unsupported, Failed, Cancelled), `FileOutcome`, `ApplyReport`, `JournalEntry`, `EntryStatus` and `UndoReport` are final types.

Planned modules, not yet present: `engine::qt` patch, `engine::audio`, `filetimes`, `report`, `settings`, `logging` (Phase 3 to Phase 5).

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
| `lofty` | `=0.26.0` | audio tag read (Phase 3 writes) |
| `walkdir` | `=3.1.1` | folder walk |
| `thiserror` | `=2.0.21` | core error type |
| `anyhow` | `=1.0.105` | binaries only |
| `clap` | `=4.6.10` | CLI arguments (`derive`) |
| `serde_json` | `=1.0.157` | ExifTool JSON output |
| `tracing` | `=0.1.45` | trace events |

Pinned with `cargo search` on 2026-12-15 and added to the manifest in the phase that first uses them: `rfd` `=0.18.0` (Phase 4 folder dialog), `serde` `=1.0.230` with `derive` (Phase 3 journal and Phase 4 settings), `tracing-subscriber` `=0.3.24` (Phase 3 log file), `windows-sys` `=0.101.0` (Phase 3 `ReplaceFileW`). `chrono` and `little_exif` are not used by Retime code (RTM-D20, RTM-D25). `filetime` only if `std::fs::FileTimes` proves insufficient.

Release profile: `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip=true`, `#![windows_subsystem = "windows"]` for the GUI (no console; nothing prints with `println!`).

## Tests

- `crates/retime-core/src/*`: unit tests for `kinds`, `patterns`, `time`, `read` text parsing.
- `crates/retime-core/tests/detect_cases.rs`: the 121 detection cases and the detection rules; `scan.rs`, `read.rs`, `plan.rs`: scan, read chains and plan rules on generated files (they need `vendor/exiftool/exiftool.exe`); `stubs.rs`: the Phase 3 placeholders.
- `crates/retime-fixtures/tests/fixtures.rs`: generator checks (size limit, determinism, checksums).
- `crates/retime-cli/tests/cli.rs`: `--version` and `--help`.

## Threading

The GUI thread owns Slint. Scan, read and apply run on worker threads and send events through a channel; the worker keeps an atomic counter and a batch of finished row indices and the GUI receives them through `slint::invoke_from_event_loop` coalesced to at most one call every 50 ms (never per row). Cancel is an `AtomicBool` checked per file (`job::JobControl`, already used by scan and read). One ExifTool process serves a whole apply run. Planned for Phase 4.

## GUI

Planned for Phase 4.

- Renderer: femtovg first, software as the fallback, picked by the winit backend; no Skia.
- Table: a header row of clickable cells and a `ListView` with one row component per row (real check box, status styling, detail action); not `StandardTableView`.
- Model: a custom `slint::Model` over a Rust-owned `Vec<RowData>`, a `Vec<u32>` view of data indices after filter and sort, and an inverse position map; filter and sort rebuild the view and call `reset()`; a toggle or a finished row calls `row_changed`; sort keys are precomputed per column.
- Drag and drop: Slint's `DropArea` receives no OS file drags. The `unstable-winit-030` feature and `slint::winit_030::WinitWindowAccessor::on_winit_window_event` match `WindowEvent::DroppedFile` (and `HoveredFile`, `HoveredFileCancelled` for a highlight). Several dropped items arrive as several events. The folder picker and the pasted path (SCN-1) are the stable path. `slint` is pinned exactly and the drop check reruns on each upgrade.
