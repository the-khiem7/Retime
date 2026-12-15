---
baseline_schema: "3.1.0"
pack: "retime"
document: "sourcecode"
status: "draft"
updated: "2026-12-15"
code_ref: "3ce3df0"
---

# Retime - architecture

Planned architecture. No code exists yet; this is the target layout.

## Workspace

A Cargo workspace with three crates:

- `retime-core`: library, no UI, no console output. All behavior lives here.
- `retime-app`: Slint GUI executable `retime.exe`. Thin: view models, callbacks, background-thread glue.
- `retime-cli`: headless executable `retime-cli.exe`, built with `clap`. Calls the same core functions.

Other top-level folders: `docs/` (this pack), `scripts/` (ExifTool fetch script, packaging script), `vendor/` (git-ignored, fetched tools), `tests/fixtures/` (synthetic media and a generator), `dist/` (git-ignored, packaging output).

## Modules of retime-core

- `kinds`: extension table (extension, kind, engine, capability); the capability matrix as data.
- `scan`: folder walk (`walkdir`), Recurse, type filter, hidden flag, collection of enumeration errors.
- `patterns`: built-in pattern table (id, label, body, example, precision class), compiled regexes, custom patterns and their group-name contract.
- `detect`: runs all patterns on a stem, validates calendar and range, returns all candidates, the winner and the failure reason.
- `time`: zone handling, local to UTC and back, offset strings, ambiguous-time rule, date formatting.
- `read`: current metadata date reader (`nom-exif`, `lofty`, ExifTool batch fallback).
- `plan`: builds one row per file: detection, current date, delta, status, selection rule, engine.
- `engine::exiftool`: process management for the bundled ExifTool (`-stay_open`, argument file, UTF-8 file names, exit code and stderr handling).
- `engine::qt`: native QuickTime atom walker and in-place patcher.
- `engine::audio`: `lofty` writer.
- `filetimes`: set and restore creation, write and access times.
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

Detection runs once per file and its result travels in the plan row to apply and report. Apply picks an engine by extension from `kinds`, writes, verifies, replaces, then sets file times, and appends to the journal before and after each file.

## Key types

- `PatternMatch`: pattern id, matched text, parsed date or reason.
- `Detection`: all `PatternMatch` values, the winner, the failure reason (`NoPattern`, `InvalidDate`, `OutOfRange`).
- `PlanRow`: path, detection, current metadata date, status, selected, engine.
- `Outcome`: `Written`, `Skipped`, `Unsupported`, `Failed(reason)`, `Cancelled`.

## Crates planned

`regex`, `walkdir`, `lofty`, `nom-exif`, a time crate (`jiff` or `chrono`, see the open question), `rfd` for the folder dialog, `slint`, `clap`, `serde` with `serde_json`, `tracing` with `tracing-subscriber`, `windows-sys` for `ReplaceFileW` and zone lookup. `filetime` only if `std::fs::FileTimes` proves insufficient.

## Threading

The GUI thread owns Slint. Scan, read and apply run on worker threads and send events through a channel; the GUI forwards them with `slint::invoke_from_event_loop`. A shared atomic flag carries cancel. One ExifTool process serves a whole apply run.
