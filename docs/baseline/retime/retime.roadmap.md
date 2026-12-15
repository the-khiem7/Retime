---
baseline_schema: "3.1.0"
pack: "retime"
document: "roadmap"
status: "draft"
updated: "2026-12-15"
code_ref: "d4f6c8d"
---

# Retime - roadmap

Status of every phase: not started, except the spike parts that are done. No product code is implemented. Requirement IDs refer to `retime.introduction.md`; reasons live in `retime.hallucination.md`.

## Phase table

| Phase | Name | Depends on | Status |
|---|---|---|---|
| Phase 0 | Workspace skeleton and tooling | - | not started (Spike S2 and the fetch script done) |
| Phase 1 | Detection core and tests | Phase 0 | not started (Spike S3 pattern part done) |
| Phase 2 | Metadata read and plan | Phase 1 | not started (Spike S3 time-zone part done) |
| Phase 3 | Writers, journal and undo | Phase 2 | not started (Spike S1 done) |
| Phase 4 | Slint GUI | Phase 3 | not started |
| Phase 5 | CLI | Phase 3 | not started |
| Phase 6 | Packaging | Phase 4, Phase 5 | not started |
| Phase 7 | MSI installer (later) | Phase 6 | not started |

## Spikes

The prototypes under `spikes/` (`s1-engine`, `s2-slint-table`, `s3-patterns-time`) stay as reference. They are standalone cargo projects and are not workspace members of the product workspace. Cleanup note: do not add them to the workspace, do not delete them when the product crates start; remove or archive them only after Phase 6, once the product tests cover what they measure. Their raw results stay under each `results/` folder.

| Spike | Report | Result | Closes |
|---|---|---|---|
| S1 write engines | `docs/spikes/S1-write-engines.md` | done: matrix measured, QuickTime patch verified, ExifTool and `lofty` rows verified | RTM-D24, RTM-D25, RTM-D26, RTM-D29, RTM-D33 |
| S2 Slint table | `docs/spikes/S2-slint-table.md` | done: 50 000 rows, femtovg frame CPU 1.3 to 1.8 ms mean, max 5.2 ms | RTM-D28 |
| S3 patterns, time, file times | `docs/spikes/S3-patterns-time.md` | done: 121 of 121 cases pass with `(?i-u:`; `jiff` equals `chrono` on 26 of 26 cases; NTFS file times exact | RTM-D20 to RTM-D23, RTM-D27, RTM-D30, RTM-D31, RTM-D32 |

## Phase 0: Workspace skeleton and tooling

- Scope: Cargo workspace with `retime-core`, `retime-app`, `retime-cli`; pinned toolchain; `cargo fmt`, `cargo clippy`, `cargo test` wired to one script; ExifTool fetch script (`scripts/fetch-exiftool.ps1`, done in the spikes: mirror fallback, SHA-256, rename to `exiftool.exe`) into `vendor/`; synthetic fixture generator skeleton; crate versions pinned as listed in `retime.sourcecode.md`.
- Done: Spike S2 (Slint 1.19.1 large table and background progress) as a throw-away prototype; evidence `docs/spikes/S2-slint-table.md`. The fetch script printed `13.68` from `-ver` and a second run changed nothing (Spike S1).
- Gate: `cargo build --workspace` and `cargo test --workspace` pass on a clean checkout; the fetch script downloads ExifTool 13.68, verifies the hash and `exiftool -ver` prints 13.68.

## Phase 1: Detection core and tests

- Scope: `kinds`, `patterns`, `detect`, `time` basics (`jiff` only); all 17 patterns with `(?i-u:` literals; strict calendar validation; specificity rule with the position tie-break; date-only class; unit tests for every example of DET-15 and DET-16 and for the 121 cases of Spike S3.
- Done: Spike S3 pattern part, 121 of 121 cases pass with the fixed table, 17 of 17 distinct bodies, 0 boundary violations, 9.55 us per name.
- Gate: every example in DET-15 and DET-16 passes as a `cargo test`; the 121 cases of Spike S3 pass; a test shows that no two patterns have identical bodies; the year range is 1970 to the current year plus 1 (RTM-D22).

## Phase 2: Metadata read and plan

- Scope: `scan` with error collection and the hidden flag, `read` (`nom-exif`, native QuickTime scanner, ExifTool batch fallback for the gaps of READ-1), `plan` with selection rules (SEL-1 to SEL-6) and bogus-date rules; time zone and DST rules (RTM-D21).
- Done: Spike S3 time-zone part (`jiff` 1.1.1 chosen, gap and fold rule confirmed on Berlin, New York and Lord Howe); Spike S1 engine comparison finished before Phase 3 starts (matrix in `retime.introduction.md`).
- Gate: plan tests on synthetic fixtures cover missing, bogus, equal and differing metadata dates and hidden rows; scan errors are reported; fold and gap rows carry a warning; the read fallback is tested for each gap of READ-1.

## Phase 3: Writers, journal and undo

- Scope: `engine::exiftool` with one `-stay_open` session per run, one command per file, `-echo4` end marker and a per-command timeout (images only); `engine::qt` native patch (MP4, MOV, 3GP, M4V, M4A; `Keys:CreationDate` by shape match); `engine::audio` with `lofty` (WAV through the explicit RIFF INFO tag); `filetimes` through an attribute-only handle; `apply` pipeline (temp, verify, replace, `_original` option, file times last); `journal` with recovery and undo; background job with progress and cancel.
- Done: Spike S1 prototype verified every row of the matrix on synthetic fixtures, except the items below.
- Gate: for every row of the capability matrix, write then read back then undo then read back passes on fixtures; the HEIC row passes on a file produced by a real encoder, not only the minimal synthetic container; `webm`, `mpg` and `mpeg` are measured and confirmed as file times only; file times on a FAT32 and an exFAT volume are written and read back, or the limit is documented; file times are set after the last read of the file; an interrupted run is recovered; cancel leaves no half-written file; file times are correct with the option on and unchanged with it off; a failed write leaves the original byte-identical; a damaged atom tree is refused and the file stays byte-identical.

## Phase 4: Slint GUI

- Scope: folder picker (`rfd`) and drag and drop through `unstable-winit-030`, options, custom `ListView` table with a custom index model, sorting and filters, row detail, custom pattern test, apply button and confirmation summary, progress (coalesced to 50 ms) and cancel, result screen, CSV export, settings, About dialog with `AboutSlint` reachable from the top-level menu, "Made with Slint" badge image in the README and on the release page.
- Done: Spike S2 measured the table at 50 000 rows and the 50 ms feed; the winit drop hook logged `DroppedFile` for a folder.
- Gate: a manual run on a folder of 10 000 synthetic files scans, previews, applies and undoes with a responsive window; every item of PRV, SEL, JOB and RPT has a check in a written test script; a folder dropped on the window from Explorer starts a scan, and after each Slint upgrade the drop check (`droptest.ps1` of Spike S2) still logs `DroppedFile`; the app starts with the software renderer when OpenGL is unavailable (`SLINT_BACKEND=winit-software`, on a machine or VM without GPU drivers); the folder picker opens parented to the window and the About dialog shows the attribution.

## Phase 5: CLI

- Scope: `retime-cli` with `scan`, `plan`, `apply`, `undo`, flags and exit codes of CLI-1 to CLI-4.
- Gate: CLI integration tests on fixtures give the same results as the core tests; exit codes match CLI-3; `apply` without `--yes` defaults to No.

## Phase 6: Packaging

- Scope: packaging script that builds release binaries, copies `exiftool/` (with `exiftool.exe` and `exiftool_files/`), `LICENSE` and `THIRD_PARTY_NOTICES.md` into a portable zip; start-up ExifTool self-check; crate license review; README usage section and badge; changelog and first version tag.
- Gate: the zip unpacked on a clean Windows machine runs the GUI and the CLI with no installed ExifTool and no console window flashes; `THIRD_PARTY_NOTICES.md` matches the dependency list.

## Phase 7: MSI installer (later)

- Scope: MSI package of the same content.
- Gate: install, upgrade and uninstall succeed and leave no files besides user data folders.

## Later-phase items

- Extra vendor patterns suggested by Spike S3: `WIN_`, `signal-` and the Vietnamese Windows screenshot prefix `Ảnh chụp màn hình ` (RTM-D32). Not in version 1; each needs its own tests before it joins the table.
- Pick the DST fold occurrence closest to an existing valid metadata instant (RTM-D21).

## Final evidence

Spike reports `docs/spikes/S1-write-engines.md`, `docs/spikes/S2-slint-table.md` and `docs/spikes/S3-patterns-time.md`; raw results under `spikes/*/results/`. No product evidence yet.

## Risks

See the Risks and Spikes sections of `retime.hallucination.md`.

## Next action

Phase 0: create the Cargo workspace with the three crates (leave `spikes/` out of the workspace), pin the crate versions of `retime.sourcecode.md`, run `cargo build --workspace`, then move the fetch script into the build and test flow.
