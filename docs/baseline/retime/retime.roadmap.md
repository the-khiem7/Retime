---
baseline_schema: "3.1.0"
pack: "retime"
document: "roadmap"
status: "draft"
updated: "2026-12-15"
code_ref: "8bfc116"
---

# Retime - roadmap

Phase 0 to Phase 3 are implemented and meet their gates (evidence below), with two gate items recorded as open risks in Phase 3 (FAT32 and exFAT file times; HEIC on a camera file). Phase 4 to Phase 7 are not started. Requirement IDs refer to `retime.introduction.md`; reasons live in `retime.hallucination.md`; modules live in `retime.sourcecode.md`.

## Phase table

| Phase | Name | Depends on | Status |
|---|---|---|---|
| Phase 0 | Workspace skeleton and tooling | - | done |
| Phase 1 | Detection core and tests | Phase 0 | done |
| Phase 2 | Metadata read and plan | Phase 1 | done |
| Phase 3 | Writers, journal and undo | Phase 2 | done (FAT32 and exFAT file times open as a risk) |
| Phase 4 | Slint GUI | Phase 3 | not started (a window with the version and the Slint attribution builds) |
| Phase 5 | CLI | Phase 3 | not started (`--version` and `--help` work) |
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

- Scope: Cargo workspace with `retime-core`, `retime-app`, `retime-cli` and the dev crate `retime-fixtures`; pinned toolchain; `cargo fmt`, `cargo clippy`, `cargo test` wired to one script; ExifTool fetch script (`scripts/fetch-exiftool.ps1`, mirror fallback, SHA-256, rename to `exiftool.exe`) into `vendor/`; synthetic fixture generator; crate versions pinned as listed in `retime.sourcecode.md`.
- Status: done. `rust-toolchain.toml` pins 1.100.1; `[workspace.lints]` deny `unsafe_code`, `unwrap_used`, `dbg_macro` and `todo`; `scripts/check.ps1` runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` and fetches ExifTool first when `vendor/exiftool/exiftool.exe` is missing; `spikes/` stays out of the workspace (`exclude = ["spikes"]`). `retime.exe` opens a Slint window titled Retime that shows the version and the `AboutSlint` attribution (the process answered with a responding window); `retime-cli --version` prints `retime-cli 0.1.0` and `--help` prints usage. `retime-fixtures` builds 20 files in pure Rust (JPEG, PNG, TIFF, WebP, GIF, BMP, MP4, MOV, 3GP, M4V, M4A, MP3, FLAC, OGG, WAV, AAC, AVI, MKV, MPEG), each under 50 KB, and `gen-fixtures` writes them to `tests/fixtures/generated/corpus/` (git-ignored); ExifTool 13.68 read the dates of every generated file that carries one (it reports a format error for the MPEG stub).
- Gate: `cargo build --workspace` and `cargo test --workspace` pass on a clean checkout; the fetch script downloads ExifTool 13.68, verifies the hash and `exiftool -ver` prints 13.68.
- Gate evidence: a fresh `git clone` of the repository, then `scripts/fetch-exiftool.ps1`: the main-site URL answered 404, the SourceForge mirror was used, `SHA-256 verified: 5A8826D52ECBF52147AD97326B00B35E00168B83FA068931F11BE3984295B7BF`, `OK: vendor/exiftool/exiftool.exe reports 13.68`; a second run printed `ExifTool 13.68 already present at vendor/exiftool/exiftool.exe`; in that clone `cargo build --workspace` finished and `cargo test --workspace` passed 107 tests, 0 failed. `scripts/check.ps1` ended with `All checks passed.`

## Phase 1: Detection core and tests

- Scope: `kinds`, `patterns`, `detect`, `time` basics (`jiff` only); all 17 patterns with `(?i-u:` literals; strict calendar validation; specificity rule with the position tie-break; date-only class; custom pattern compile and live test API; unit tests for every example of DET-15 and DET-16 and for the 121 cases of Spike S3.
- Status: done. `crates/retime-core/tests/detect_cases.rs` holds the 121 cases of Spike S3 verbatim (group, name, expected text, expected winner) plus rule tests. Release-build throughput on a mix of six names: 120 000 names in 423 ms, 3.53 us per name (Spike S3: 9.55 us on its prototype).
- Gate: every example in DET-15 and DET-16 passes as a `cargo test`; the 121 cases of Spike S3 pass; a test shows that no two patterns have identical bodies; the year range is 1970 to the current year plus 1 (RTM-D22).
- Gate evidence: `the_table_has_121_cases` and `all_121_cases_pass` pass (0 mismatches of 121; the examples of DET-15 and DET-16 are rows of that table); `there_are_17_built_in_patterns_with_distinct_ids_and_bodies` passes; `no_candidate_starts_or_ends_inside_a_digit_run` checks every candidate of the 121 names (0 boundary violations); `year_range_is_1970_to_current_year_plus_one` passes with 1970 valid, 1969 `OutOfRange`, the current year plus 1 valid, plus 2 `OutOfRange`, year 0000 `InvalidDate`; `year_range_follows_the_context`, `epoch_range_starts_at_one_billion_seconds_and_ends_with_the_newest_year`, `adjacent_tokens_sharing_a_boundary_are_both_found`, `custom_pattern_beats_a_built_in_with_the_same_span` and `custom_pattern_live_test_reports_date_or_reason_per_sample` cover the stepping rule, the epoch range and the custom pattern API. The time module has 15 unit tests (gap and fold on Berlin, New York and Lord Howe, offsets, formats).

## Phase 2: Metadata read and plan

- Scope: `scan` with error collection and the hidden flag, `read` (`nom-exif`, `lofty`, native QuickTime scanner, ExifTool batch fallback for the gaps of READ-1), `plan` with selection rules (SEL-1 to SEL-6) and bogus-date rules; time zone and DST rules (RTM-D21); the shared `pipeline::plan_folder` call; typed placeholders `apply`, `journal` and `verify` that return `NotImplemented`.
- Status: done. 107 tests in the workspace: `retime-core` unit 31, `detect_cases` 13, `scan` 14, `read` 16, `plan` 22, `stubs` 3; `retime-fixtures` 6; `retime-cli` 2. Release-build measurements on generated files: scan of 6 000 files 5.8 ms; `nom-exif` read of 2 000 JPEGs 166 ms; native QuickTime read of 2 000 MP4 files 178 ms; ExifTool batch read of 2 000 GIFs 4.2 s (2.1 ms per file, 200 paths per command); `plan_folder` on those 6 000 files 4.66 s, almost all of it the ExifTool batch. Long paths (over 260 characters), Vietnamese names in NFC and NFD, hidden attribute, dot names and an access-denied folder are covered by tests.
- Gate: plan tests on synthetic fixtures cover missing, bogus, equal and differing metadata dates and hidden rows; scan errors are reported; fold and gap rows carry a warning; the read fallback is tested for each gap of READ-1.
- Gate evidence: `the_chain_plans_missing_bogus_equal_and_differing_dates_and_hidden_rows` runs scan, detect, read and plan on 14 generated files (counts 14 rows, 1 NoMatch, 6 selected); the rule tests `missing_date_is_ready_and_selected`, `bogus_dates_are_selected_like_missing_ones`, `a_copy_stamp_near_the_file_times_is_bogus_only_when_far_from_the_name_date` (120 s and 121 s, 1 day and 1 day plus 1 s), `valid_different_date_is_flagged_and_not_selected`, `equality_has_zero_tolerance_and_fractions_are_truncated_before_the_row`, `hidden_rows_are_never_preselected_but_can_be_selected`, `date_only_keeps_the_metadata_time_on_the_same_day`, `selection_commands_follow_sel_4` and `summary_counts_follow_prv_4` pass; scan errors: `enumeration_errors_are_collected_not_swallowed` and `scan_errors_travel_into_the_plan` (one `AccessDenied` entry for a folder that denies listing); fold and gap: `gap_and_fold_rows_carry_a_warning` (Berlin `2025-03-30 02:30` becomes `03:30`, `2025-10-26 02:30` keeps the earlier +02:00 instant 1761438600). Read fallback per gap of READ-1: version 1 `mvhd` read as 1904 by `nom-exif` and read correctly by the native scanner (`the_native_scanner_corrects_the_version_1_mvhd_gap_of_nom_exif`, `quicktime_files_read_raw_header_seconds_without_exiftool`); JPEG with XMP and no EXIF falls to ExifTool after `nom-exif` fails (`jpeg_with_xmp_and_no_exif_falls_back_to_exiftool`, attempts `[NomExif, ExifTool]`); GIF, BMP, AVI, MKV, WEBM, MPG and AAC go to the ExifTool batch (`formats_with_no_native_reader_go_to_the_exiftool_batch`); MP3, FLAC, OGG, WAV and M4A are read by `lofty` (`audio_files_read_their_tag_date_with_lofty`); a damaged atom tree is refused by the scanner and handed on (`a_damaged_atom_tree_is_not_read_natively_and_goes_to_exiftool`); a batch of 450 files crosses the 200-path chunk size in order (`the_batch_read_handles_more_than_one_chunk_in_order`); Vietnamese NFC and NFD names and a path over 260 characters are read through the ExifTool argument stream (`exiftool_reads_vietnamese_names_in_nfc_and_nfd_and_paths_over_260_characters`). The `nom-exif` failure on an M4V or M4A whose `moov` ExifTool moved in front of `mdat` was not reproduced with a hand-built file; the scanner reads `moov` first and `moov` last (`quicktime_files_read_raw_header_seconds_without_exiftool`).
## Phase 3: Writers, journal and undo

- Scope: `engine::exiftool` with one `-stay_open` session per run, one command per file, `-echo4` end marker and a per-command timeout (images only); `engine::qt` native patch (MP4, MOV, 3GP, M4V, M4A; `Keys:CreationDate` by shape match); `engine::audio` with `lofty` (WAV through the explicit RIFF INFO tag); `filetimes` through an attribute-only handle; `apply` pipeline (temp, verify, replace, `_original` option, file times last); `journal` with recovery and undo; background job with progress and cancel.
- Status: done. Built in `retime-core`: `engine::qt` write side (`plan_patch`, `write_patch`, `revert_patch`, `shape_matched_string`), `engine::exiftool` write helpers (`image_edits`, `write_copy`, `write_copy_retrying`, `read_tags`, `same_date_text`), `engine::audio` (`lofty`, RIFF INFO for WAV, ID3v2.3 kept), `engine::heif` (item payload check), `filetimes`, `apply` (`apply`, `apply_with`, dry run, `_original` option, free-space warnings), `journal` (`Journal`, `read_log`, `list_runs`, `undo_with`, `recover_with`, `remove_stale_temps`), `verify`, `job::ApplyJob` (worker thread, coalesced `poll`, cancel), `report` (`Report`, CSV with BOM); private `fsutil` and `winfs` (`ReplaceFileW`, `GetDiskFreeSpaceExW`, the only `unsafe` code). Decisions RTM-D40 to RTM-D43 record the HEIF retry, the journal format, the ExifTool write rule and the encoder-made fixtures. Not in this phase: the log file of JOB-5 and calling `recover` at start (the binaries, Phase 4 and Phase 5).- Gate: for every row of the capability matrix, write then read back then undo then read back passes on fixtures; the HEIC row passes on a file produced by a real encoder, not only the minimal synthetic container; `webm`, `mpg` and `mpeg` are measured and confirmed as file times only; file times on a FAT32 and an exFAT volume are written and read back, or the limit is documented; file times are set after the last read of the file; an interrupted run is recovered; cancel leaves no half-written file; file times are correct with the option on and unchanged with it off; a failed write leaves the original byte-identical; a damaged atom tree is refused and the file stays byte-identical.
- Gate evidence: `cargo test --workspace` passed 174 tests, 0 failed (`retime-core` unit 46, `apply` 28, `matrix` 27, `detect_cases` 13, `plan` 22, `read` 16, `scan` 14; `retime-fixtures` 6; `retime-cli` 2); `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` clean.
  - Every matrix row, write then read back then undo then read back: `tests/matrix.rs` has one test per extension (26) plus `the_matrix_covers_every_supported_extension`; each writes a file named `IMG_20250105_2207NN.<ext>` in Asia/Bangkok, checks the written tags (6 EXIF tags with `+07:00`; PNG also `PNG:CreationTime`; GIF the two XMP dates with the offset; every `mvhd`, `tkhd`, `mdhd` creation and modification equal to the UTC instant with the file length unchanged; the MOV `Keys` string rewritten as `2025-01-05T22:07:NN+0700` in the shape of `+0900`), reads the date back through the product readers, checks all three file times equal the name instant, undoes the run and checks the date reads as before, the tags equal their old values, QuickTime and file-times-only files are byte-identical and the file times are the ones the run found.
  - HEIC from a real encoder: HEIC and HEIF rows run on `tests/fixtures/real/photo.heic` (Windows HEIF Image Extension 1.2.70.0 through WIC), AVIF on `photo.avif` (libaom through ffmpeg 8.1); `the_encoder_made_heic_is_written_16_times_out_of_16` writes 16 copies and needs 16 successes with the image item bytes unchanged; 3 runs gave 16 of 16 with retry counts `[0,2,0,0,0,0,0,0,2,0,0,1,0,0,0,0]`, `[0,1,0,0,0,0,0,0,0,0,0,0,2,0,2,0]`, `[0,0,1,3,2,0,2,0,0,0,0,2,0,2,0,1]` (RTM-D40). Not verified on a camera file (risk).
  - `webm`, `mpg`, `mpeg`: `webm_mpg_and_mpeg_cannot_be_written_by_exiftool` shows ExifTool 13.68 refuses a date write to each (and to `mkv`, `avi`, `bmp`); they stay file times only and their matrix rows pass.
  - FAT32 and exFAT: not measured. The machine had only NTFS volumes (C:, D:, E:) and no elevation, so no FAT volume or VHD could be created. Apply reads file times back and warns when a volume rounds them. Recorded as an open risk.
  - File times after the last read: in every matrix row the last access time equals the name instant exactly after apply (any later read would move it).
  - Interrupted run recovered: `an_interrupted_run_is_rolled_back_at_the_next_start` drops the end records of a 5-file run (jpg, mp4, mp3, m4a, bmp), plants a temporary file, and `recover_with` restores 5 of 5, lists the 1 temporary file and deletes it only through `remove_stale_temps`, and a second call finds nothing; `a_crash_before_the_first_byte_recovers_as_a_no_op` and the unit test `a_torn_last_line_is_ignored` cover the other crash points.
  - Cancel: `cancel_stops_after_the_file_in_hand_and_leaves_no_half_written_file` cancels after 3 of 10 files: 3 Written, 7 Cancelled, 0 temporary files, every Cancelled file byte-identical, 3 journal entries all `done`; `a_job_cancelled_at_once_writes_nothing` and `the_background_job_reports_coalesced_progress_and_every_file` (6 files, final progress 6 of 6 with bytes) cover `ApplyJob`.
  - File times on and off: on in every matrix row; `file_times_off_leaves_all_three_times_as_they_were` (jpg, mp4, flac, m4a: content changed, all three times identical) and `file_times_off_makes_a_file_times_only_row_unsupported`.
  - Failed write leaves the original byte-identical: `an_exiftool_failure_leaves_the_original_byte_identical_and_counts_as_failed`, `nothing_written_is_a_failure_not_a_success` (`1 image files copied` is a failure), `a_locked_file_fails_with_the_system_reason_and_the_run_goes_on` (os error 32, the other 2 files written), `a_missing_file_fails_and_the_run_goes_on`; read-only files are written, stay read-only and undo (`read_only_files_are_written_and_stay_read_only`).
  - Damaged atom tree refused: `a_damaged_atom_tree_is_refused_and_stays_byte_identical` (a truncated MP4 is Failed with a `damaged` reason, bytes and file times unchanged, no temporary file).
  - Also: dry run gives the same outcomes, engines and fields as the real run and writes nothing, not even a journal; the `_original` copy is off by default and undo restores byte for byte from it; undo refuses a file changed since the run and keeps the foreign edit; a second undo restores 0 and skips 2; Vietnamese NFC and NFD names in a path over 260 characters are written and undone; QuickTime atoms get 15:07:23Z, 03:07:23Z next day and 22:07:23Z for 22:07:23 in Bangkok, New York and UTC; a re-plan after a write shows 12 of 12 rows `Unchanged`; the report counts, the `Updated 2 of 3` line, the parse hint and the CSV (BOM, RPT-2 header, quoted comma, `ScanError` rows) are asserted.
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

Spike reports `docs/spikes/S1-write-engines.md`, `docs/spikes/S2-slint-table.md` and `docs/spikes/S3-patterns-time.md`; raw results under `spikes/*/results/`. Product evidence for Phase 0 to Phase 3 is in the gate evidence lines above; final evidence for the product comes after Phase 6.

## Risks

See the Risks and Spikes sections of `retime.hallucination.md`.

## Next action

Phase 4 and Phase 5 can start: the window and the command line call `pipeline::plan_folder`, `job::ApplyJob` (or `apply::apply_with`), `journal::recover_with` at start, `journal::undo_with` and `report::Report`, and install the `tracing` log file of JOB-5. Before a release, measure file times on a FAT32 and an exFAT volume.
