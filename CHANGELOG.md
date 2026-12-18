# Changelog

All notable changes are listed here. The format follows Keep a Changelog; versions follow Semantic Versioning.

## [0.1.3] - 2026-12-18

### Fixed

- A file whose content is another format than its extension says, such as a JPEG named `.HEIC` from a phone export, is now written as the format of its content instead of failing. The file keeps its name and its row shows a warning.
- At a large display scale the first window no longer opens larger than the screen: it is shrunk to fit and centred.
- The Delta column is wider and shows long gaps as days only (`+1798d`), so the value is no longer cut.

## [0.1.2] - 2026-12-17

### Fixed

- Release binaries no longer contain local build paths: `scripts/package.ps1` remaps the repository, Cargo and Rustup folders to neutral prefixes and records only the PDB file name, so panic locations and debug data name no build-machine folder or user.

### Added

- `scripts/verify-package.ps1` scans every packaged file, as ASCII and UTF-16, for the build user name, its short form, the host name and local paths, and fails when one is found.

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
