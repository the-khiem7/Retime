# Changelog

All notable changes are listed here. The format follows Keep a Changelog; versions follow Semantic Versioning.

## [0.1.1] - 2026-12-16

### Fixed

- Window: clicking Rescan with a folder open no longer closes the window (a `RefCell` borrow held across the rescan match).

## [0.1.0] - 2026-12-16

First release: a portable zip for Windows 10 and 11 (x86_64).

### Added

- Window (`retime.exe`, Slint): folder picker, drag and drop, recursion, type filter, time zone, preview table with sorting, filters, row detail and selection commands, confirmation, progress with cancel, result screen, CSV export, undo, settings, custom patterns with live test, About dialog with the Slint attribution.
- Command line (`retime-cli.exe`): `scan`, `plan`, `apply`, `undo`, `patterns`, `test-name`; `--json`, `--csv`, `--dry-run`, exit codes 0 to 4.
- 17 built-in name patterns, strict calendar validation, specificity rule, date-only class.
- Writers: ExifTool 13.68 for images, native in-place QuickTime patch for MP4, M4V, MOV, 3GP and M4A, `lofty` for audio tags, file times written last.
- Safety: temporary copy and verification, undo journal, recovery of an interrupted run, optional `_original` copies, dry run.
- Packaging: `scripts/package.ps1` (release build, executable checks, zip, SHA-256), `scripts/verify-package.ps1`, `scripts/licenses.ps1` (license review of every shipped crate).

### Known limits

- File times on FAT32 and exFAT volumes are not measured.
- ExifTool 13.68 writes some HEIF layouts only after a retry (up to 3 attempts).
- WEBM, MPG, MPEG, MKV, AVI, BMP and AAC get file times only.
- Dropping a folder from Explorer, the start without GPU drivers and a HEIC from a camera are not yet checked by a person (see the release checklist in the roadmap).
