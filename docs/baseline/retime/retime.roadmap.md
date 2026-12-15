---
baseline_schema: "3.1.0"
pack: "retime"
document: "roadmap"
status: "draft"
updated: "2026-12-15"
code_ref: "3ce3df0"
---

# Retime - roadmap

Status of every phase: not started. Nothing is implemented. Requirement IDs refer to `retime.introduction.md`; reasons live in `retime.hallucination.md`.

## Phase table

| Phase | Name | Depends on | Status |
|---|---|---|---|
| Phase 0 | Workspace skeleton and tooling | - | not started |
| Phase 1 | Detection core and tests | Phase 0 | not started |
| Phase 2 | Metadata read and plan | Phase 1 | not started |
| Phase 3 | Writers, journal and undo | Phase 2 | not started |
| Phase 4 | Slint GUI | Phase 3 | not started |
| Phase 5 | CLI | Phase 3 | not started |
| Phase 6 | Packaging | Phase 4, Phase 5 | not started |
| Phase 7 | MSI installer (later) | Phase 6 | not started |

## Phase 0: Workspace skeleton and tooling

- Scope: Cargo workspace with `retime-core`, `retime-app`, `retime-cli`; pinned toolchain; `cargo fmt`, `cargo clippy`, `cargo test` wired to one script; ExifTool fetch script with SHA-256 check into `vendor/`; synthetic fixture generator skeleton; Spike S2 (Slint 1.19 large table and background progress) as a throw-away prototype.
- Gate: `cargo build --workspace` and `cargo test --workspace` pass on a clean checkout; the fetch script downloads ExifTool 13.68, verifies the hash and `exiftool -ver` prints 13.68; Spike S2 numbers are recorded and the open question about table scale is closed.

## Phase 1: Detection core and tests

- Scope: `kinds`, `patterns`, `detect`, `time` basics; all 17 patterns; strict calendar validation; specificity rule; date-only class; unit tests for every example of DET-15 and DET-16; Spike S3 pattern part.
- Gate: every example in DET-15 and DET-16 passes as a `cargo test`; a test shows that no two patterns have identical bodies; the open question about year range is closed.

## Phase 2: Metadata read and plan

- Scope: `scan` with error collection, `read` (`nom-exif`, ExifTool batch fallback), `plan` with selection rules (SEL-1 to SEL-3) and bogus-date rules; time zone and DST rules; Spike S3 time-zone part; Spike S1 engine comparison finished before Phase 3 starts.
- Gate: plan tests on synthetic fixtures cover missing, bogus, equal and differing metadata dates; scan errors are reported; Spike S1 results fill the capability matrix and close the engine-replacement question; the time library and ambiguous-time questions are closed.

## Phase 3: Writers, journal and undo

- Scope: `engine::exiftool` with `-stay_open`, `engine::qt` native patch, `engine::audio` with `lofty`, `filetimes`, `apply` pipeline (temp, verify, replace, `_original` option), `journal` with recovery and undo, background job with progress and cancel.
- Gate: for every row of the capability matrix, write then read back then undo then read back passes on fixtures; an interrupted run is recovered; cancel leaves no half-written file; file times are correct with the option on and unchanged with it off; a failed write leaves the original byte-identical.

## Phase 4: Slint GUI

- Scope: folder picker and drag and drop, options, virtualized table with sorting and filters, row detail, custom pattern test, apply button and confirmation summary, progress and cancel, result screen, CSV export, settings, About dialog with the Slint attribution.
- Gate: a manual run on a folder of 10 000 synthetic files scans, previews, applies and undoes with a responsive window; every item of PRV, SEL, JOB and RPT has a check in a written test script.

## Phase 5: CLI

- Scope: `retime-cli` with `scan`, `plan`, `apply`, `undo`, flags and exit codes of CLI-1 to CLI-4.
- Gate: CLI integration tests on fixtures give the same results as the core tests; exit codes match CLI-3; `apply` without `--yes` defaults to No.

## Phase 6: Packaging

- Scope: packaging script that builds release binaries, copies `exiftool/`, `LICENSE` and `THIRD_PARTY_NOTICES.md` into a portable zip; start-up ExifTool self-check; crate license review; README usage section; changelog and first version tag.
- Gate: the zip unpacked on a clean Windows machine runs the GUI and the CLI with no installed ExifTool and no console window flashes; `THIRD_PARTY_NOTICES.md` matches the dependency list.

## Phase 7: MSI installer (later)

- Scope: MSI package of the same content.
- Gate: install, upgrade and uninstall succeed and leave no files besides user data folders.

## Final evidence

None yet.

## Risks

See the Risks and Spikes sections of `retime.hallucination.md`.

## Next action

Phase 0: create the Cargo workspace with the three crates, run `cargo build --workspace`, then write the ExifTool fetch script.
