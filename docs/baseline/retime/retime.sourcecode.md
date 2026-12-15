---
baseline_schema: "3.1.0"
pack: "retime"
document: "sourcecode"
status: "draft"
updated: "2026-12-15"
code_ref: "d4f6c8d"
---

# Retime - architecture

Planned architecture. No product code exists yet; this is the target layout, with the choices measured by the three spikes (`docs/spikes/`). The spike prototypes under `spikes/` stay as reference and are not workspace members.

## Workspace

A Cargo workspace with three crates:

- `retime-core`: library, no UI, no console output. All behavior lives here.
- `retime-app`: Slint GUI executable `retime.exe`. Thin: view models, callbacks, background-thread glue.
- `retime-cli`: headless executable `retime-cli.exe`, built with `clap`. Calls the same core functions.

Other top-level folders: `docs/` (this pack), `scripts/` (ExifTool fetch script, packaging script), `vendor/` (git-ignored, fetched tools), `tests/fixtures/` (synthetic media and a generator), `dist/` (git-ignored, packaging output).

## Modules of retime-core

- `kinds`: extension table (extension, kind, engine, capability); the capability matrix as data.
- `scan`: folder walk (`walkdir`), Recurse, type filter, hidden flag, collection of enumeration errors.
- `patterns`: built-in pattern table (id, label, body, example, precision class), compiled regexes with `(?i-u:` literals, custom patterns and their group-name contract.
- `detect`: runs all patterns on a stem (searching again one character after each match start), validates calendar and clock first and the year range second, returns all candidates, the winner (longest span, then table order, then earlier position) and the failure reason (longest failed span).
- `time`: wraps `jiff` only: zone handling, system zone, local to UTC and back, offset strings, the gap and fold rule (`compatible`) with the warning kind, date formatting.
- `read`: current metadata date reader (`nom-exif`, `lofty`, the native QuickTime scanner for raw atom seconds, ExifTool batch fallback for the gaps of READ-1).
- `plan`: builds one row per file: detection, current date, delta, status, selection rule, engine.
- `engine::exiftool`: process management for the bundled ExifTool (one `-stay_open` session per run, one command per file, `-echo4` end marker, per-command timeout, argument file, UTF-8 file names, exit code and stderr handling). Writes images only and serves the batch read; never writes QuickTime dates and never gets `-api QuickTimeUTC`.
- `engine::qt`: native QuickTime atom walker and in-place patcher for MP4, MOV, 3GP, M4V and M4A (version 0 and 1 atoms, 64-bit sizes, `moov` first or last, refuses damaged trees); `Keys:CreationDate` by shape match. UTC seconds come from `time`.
- `engine::audio`: `lofty` writer (ID3v2, Vorbis, MP4 `(c)day`, WAV through an explicit RIFF INFO tag).
- `filetimes`: set and restore creation, write and access times through a handle opened with `FILE_WRITE_ATTRIBUTES`.
- `apply`: the safe-write pipeline (temp, verify, replace; backup copy; file times; per-file outcome) and the background job with progress events and a cancel flag.
- `journal`: JSON-lines undo journal, recovery of interrupted runs, undo.
- `report`: counters, failure list, CSV export.
- `settings`: JSON settings in `%APPDATA%\Retime\`.
- `logging`: `tracing` setup writing to `%LOCALAPPDATA%\Retime\logs\`.

## Data flow

```mermaid
graph LR
  A[scan] --> B[detect]
  B --> C[read]
  C --> D[plan]
  D --> E[apply]
  E --> F[journal]
  E --> G[report]
  F --> H[undo]
```

Detection runs once per file and its result travels in the plan row to apply and report. Apply picks an engine by extension from `kinds`, writes, verifies, replaces, then sets file times last (after the last read), and appends to the journal before and after each file.

## Key types

- `PatternMatch`: pattern id, matched text, parsed date or reason.
- `Detection`: all `PatternMatch` values, the winner, the failure reason (`NoPattern`, `InvalidDate`, `OutOfRange`).
- `PlanRow`: path, detection, current metadata date, status, selected, engine.
- `Outcome`: `Written`, `Skipped`, `Unsupported`, `Failed(reason)`, `Cancelled`.

## Crates

Pinned exactly in `Cargo.toml` (versions measured in the spikes):

| Crate | Version | Use |
|---|---|---|
| `slint` | `=1.19.1` | GUI; features `std`, `backend-winit`, `compat-1-2`, `renderer-femtovg`, `renderer-software`, `unstable-winit-030`, `raw-window-handle-06`; default features off; no Skia |
| `slint-build` | `=1.19.1` | build script; style Fluent |
| `jiff` | `=1.1.1` | dates, zones, offsets |
| `regex` | `=1.13.2` | detection patterns |
| `nom-exif` | `=3.8.0` | metadata read |
| `lofty` | `=0.26.0` | audio tags |
| `rfd` | `=0.18.0` | folder dialog, parented to the window |

Other crates, pinned with a `cargo search` in Phase 0: `walkdir`, `clap`, `serde` with `serde_json`, `tracing` with `tracing-subscriber`, `windows-sys` for `ReplaceFileW`. `chrono` and `little_exif` are not used (RTM-D20, RTM-D25). `filetime` only if `std::fs::FileTimes` proves insufficient.

Release profile: `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip=true`, `#![windows_subsystem = "windows"]` for the GUI (no console; nothing prints with `println!`).

## Threading

The GUI thread owns Slint. Scan, read and apply run on worker threads and send events through a channel; the worker keeps an atomic counter and a batch of finished row indices and the GUI receives them through `slint::invoke_from_event_loop` coalesced to at most one call every 50 ms (never per row). Cancel is an `AtomicBool` checked per file. One ExifTool process serves a whole apply run.

## GUI

- Renderer: femtovg first, software as the fallback, picked by the winit backend; no Skia.
- Table: a header row of clickable cells and a `ListView` with one row component per row (real check box, status styling, detail action); not `StandardTableView`.
- Model: a custom `slint::Model` over a Rust-owned `Vec<RowData>`, a `Vec<u32>` view of data indices after filter and sort, and an inverse position map; filter and sort rebuild the view and call `reset()`; a toggle or a finished row calls `row_changed`; sort keys are precomputed per column.
- Drag and drop: Slint's `DropArea` receives no OS file drags. The `unstable-winit-030` feature and `slint::winit_030::WinitWindowAccessor::on_winit_window_event` match `WindowEvent::DroppedFile` (and `HoveredFile`, `HoveredFileCancelled` for a highlight). Several dropped items arrive as several events. The folder picker and the pasted path (SCN-1) are the stable path. `slint` is pinned exactly and the drop check reruns on each upgrade.