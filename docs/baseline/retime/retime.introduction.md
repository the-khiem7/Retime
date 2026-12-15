---
baseline_schema: "3.1.0"
pack: "retime"
document: "introduction"
status: "draft"
updated: "2026-12-15"
code_ref: "3ce3df0"
---

# Retime - introduction and requirements

## Current truth

Retime is a product in definition. The repository holds a README, a `.gitignore` and this pack; no Rust code exists yet. Every requirement below is planned, not implemented. Decisions and their reasons live in `retime.hallucination.md`; phases and gates live in `retime.roadmap.md`; module layout lives in `retime.sourcecode.md`.

## Product intent

Retime is a Windows desktop application that reads the capture date written in the name of a photo, video or audio file and writes it into the file's embedded metadata and, optionally, the Windows file times. A cloud photo library (Google Photos, OneDrive, iCloud) sorts media by the embedded date. Files that arrive through messaging apps, screenshots, transfers or exports lose or never had that date, so they land at the upload or copy date. The file name usually still holds the true capture time. Retime turns that name into metadata, in bulk, with a preview, with a way back, and without surprises.

## Personas

- Phone owner: exports or receives clips and photos through chat apps and uploads them to a photo library. Not technical. Needs a window, a folder, a preview and one button.
- Archivist: holds large folders (tens of GB, single videos of 100 MB and more) from several phones, cameras and screenshot tools. Needs a safe batch fix, a report and an undo.
- Power user: wants to run the same engine from a script. Needs a headless command-line tool with the same behavior and exit codes.

## End-to-end workflow

1. Start Retime. It checks that the bundled ExifTool answers `-ver` with 13.68 and shows a clear error if not.
2. Pick a folder with the folder picker or drag and drop. Choose Recurse (default on), the type filter (kind and extension) and the time zone (default: system zone).
3. Retime scans, detects a date in every file name, reads the current metadata date of every file and builds a plan. All rows are shown in a sortable table.
4. Review the table: pattern, name date, current metadata date, delta, status, writer. Use the "mismatched only" filter, open a row's detail to see every candidate pattern, change the selection.
5. Choose options: set file times (default on), write `_original` copy (default off), time zone.
6. Press "Apply N files" (never pre-confirmed). A background job writes, with progress and cancel.
7. Read the result screen: counters, failures with reasons. Export CSV. Undo the run from the journal if needed.
8. The same flow is available headless: `scan`, `plan`, `apply`, `undo`.

## Requirements

All identifiers below are requirement IDs of this product. Each has the form AREA-n.

### Platform, language, scope

- **PLT-1** Retime runs on Windows only (Windows 10 and 11, x86_64). No other platform is built or tested.
- **PLT-2** All user interface text, CLI text, reports and documents are English.
- **PLT-3** Audio files are in scope next to images and videos.
- **PLT-4** Retime never reads or changes anything other than the files the user selected. It makes no network calls.
- **PLT-5** File names and folder names with any Unicode characters (for example Vietnamese) and paths longer than 260 characters work. This is verified with fixtures (see Spike S3).

### Scanning and filters

- **SCN-1** Choose a folder with a picker or drag and drop. A pasted path with surrounding quotes is accepted with the quotes removed. An invalid path shows an inline error.
- **SCN-2** Recurse into sub-folders is a checkbox, default on.
- **SCN-3** Scanning lists files only and compares the extension case-insensitively against the supported extension table (SCN-5).
- **SCN-4** The type filter selects by kind (Image, Video, Audio) and by single extension. Files whose extension is not in the table are not listed.
- **SCN-5** Supported extensions: images `jpg`, `jpeg`, `png`, `heic`, `heif`, `avif`, `gif`, `bmp`, `tiff`, `tif`, `webp`; video `mp4`, `m4v`, `mov`, `avi`, `mkv`, `webm`, `3gp`, `mpg`, `mpeg`; audio `wav`, `mp3`, `aac`, `flac`, `ogg`, `m4a`. Extensions `xmp`, `json`, `txt` and every other extension are skipped on purpose.
- **SCN-6** Errors during enumeration (access denied, path too long, vanished file) are never swallowed. They are counted, shown in the result of the scan and written to the report.
- **SCN-7** Hidden and system files are included and flagged "hidden" in the table (default proposed; see the open question about hidden files).
- **SCN-8** Two files with the same name in different folders are two rows; the full path is the identity of a row.
- **SCN-9** The stem of a file is its name without the last extension only: `a.b.mp4` has the stem `a.b`.

### Detection

All patterns use the Rust `regex` crate with ASCII digits only (`[0-9]`, never `\d`, so non-ASCII digits never match). The pattern text is compared to the stem (SCN-9), case-insensitively for the literal words.

- **DET-1** Every pattern is token-bounded. A pattern body (named `BODY` below) is compiled as `(?:^|[^0-9])(?P<span>BODY)(?:$|[^0-9])`. The body never starts or ends inside a longer run of digits. The named group `span` is the matched text used for specificity.
- **DET-2** Every pattern captures named groups `year`, `mon`, `day`, `hour`, `minute`, `second` (all two digits except `year`, four digits), or a group `epoch` for epoch patterns, or only `year`, `mon`, `day` for date-only patterns. These names are also the contract of custom patterns (DET-9). The short aliases `y`, `M`, `d`, `h`, `m`, `s` are accepted in custom patterns and mapped to the same groups.
- **DET-3** Detection returns every pattern that matches, with its parsed date or its reason for failing. It never stops at the first regex hit.
- **DET-4** Winner rule (specificity): among candidates with a valid date, the winner is the one with the longest `span` text (counted in characters); a pattern with a literal prefix therefore beats a bare numeric pattern on the same name; ties are broken by the order of the pattern table below. All candidates are shown in the row detail view.
- **DET-5** Strict calendar validation: month 1 to 12, day valid for that month and year (Feb 29 only in leap years), hour 0 to 23, minute 0 to 59, second 0 to 59, year 1970 to the current year plus 1 (proposed range; see the open question about year range). A candidate that fails validation is not a winner and detection continues with the next candidate. Impossible dates such as `2025-02-30` and year `0000` are rejected by this explicit check, not by an accidental exception.
- **DET-6** When no candidate is valid, the file's detection result is one of three reasons: `NoPattern` (no regex matched), `InvalidDate` (a regex matched but the calendar or time check failed), `OutOfRange` (the year range or the epoch range failed). The reason is shown in the table and written to the report.
- **DET-7** The parsed value is a naive local wall-clock time (or, for epoch patterns, an instant). Conversion to a time zone happens in one place (TZ-1).
- **DET-8** Detection of a file runs once. The result is carried in the plan and reused by preview, apply and report; it is never recomputed on different code paths.
- **DET-9** Custom pattern: the user enters a regular expression with the named groups of DET-2 and a list of sample names; a live test shows the parsed date or the reason for each sample. A custom pattern is saved in settings and joins the table with a higher tie-break priority than the built-in patterns.
- **DET-10** Only year-month-day order and a 24-hour clock are detected. Names written day-month-year, with two-digit years or with a 12-hour clock are not detected and appear as `NoPattern`; this is documented behavior, not a silent guess.
- **DET-11** Debug trace: a verbose setting logs, per file, each pattern tried, the text matched, the groups and the outcome (see JOB-5 for log location).

#### Built-in pattern table

Order below is the tie-break order. Each line gives the body (the `span` content), an example, and the expected result in a time zone of UTC when a zone matters. Bodies use the abbreviations Y = `(?P<year>[0-9]{4})`, Mo = `(?P<mon>[0-9]{2})`, D = `(?P<day>[0-9]{2})`, H = `(?P<hour>[0-9]{2})`, Mi = `(?P<minute>[0-9]{2})`, S = `(?P<second>[0-9]{2})`; the written regex in code expands them exactly.

1. `prefixed-compact`: `(?i:IMG|VID|PXL)` Y Mo D H Mi S. Example `IMG20250105220012.jpg` gives 2025-01-05 22:00:12. Example `VID20231226211714.mp4` gives 2023-12-26 21:17:14.
2. `prefixed-underscore`: `(?i:IMG|VID|PXL)[_-]` Y Mo D `[_-]` H Mi S `(?:[0-9]{3})?`. Example `VID_20220130_220908.mp4` gives 2022-01-30 22:09:08. Example `PXL_20250105_220723456.mp4` gives 2025-01-05 22:07:23 (the three trailing digits are milliseconds and are dropped).
3. `compact-underscore`: Y Mo D `[_-]` H Mi S. Example `20250105_220723.jpg` gives 2025-01-05 22:07:23. Example `20250105_220723(1).jpg` gives the same.
4. `compact-14`: Y Mo D H Mi S (a bare run of exactly 14 digits). Example `20250105220723.jpg` gives 2025-01-05 22:07:23.
5. `dashed-dot`: Y `[-_]` Mo `[-_]` D `[_ ]` H `\.` Mi `\.` S. Example `2025-01-05_22.07.23.jpg` gives 2025-01-05 22:07:23.
6. `screenshot-space`: `(?i:Screenshot) ` Y `-` Mo `-` D ` ` H Mi S. Example `Screenshot 2025-06-29 020900.png` gives 2025-06-29 02:09:00. Example `Screenshot 2025-06-29 020900 (1).png` gives the same.
7. `screenshot-dashed`: `(?i:Screenshot)[_ ]` Y `-` Mo `-` D `-` H `-` Mi `-` S `(?:-[0-9]{3})?`. Example `Screenshot_2025-06-29-02-09-00-123_com.app.png` gives 2025-06-29 02:09:00.
8. `screenshot-compact`: `(?i:Screenshot)[_ ]` Y Mo D `[-_]` H Mi S. Example `Screenshot_20250629-020900.png` gives 2025-06-29 02:09:00.
9. `whatsapp-image`: `(?i:WhatsApp (?:Image|Video)) ` Y `-` Mo `-` D ` at ` H `\.` Mi `\.` S. Example `WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg` gives 2025-09-08 16:29:32.
10. `retouch`: `(?i:retouch_)` Y Mo D H Mi S `[0-9]{2}`. Example `retouch_2025092312491695.jpg` gives 2025-09-23 12:49:16 (the last two digits are a counter and are dropped).
11. `telegram`: `(?i:photo|video)_` Y `-` Mo `-` D `_` H `-` Mi `-` S. Example `photo_2025-01-05_22-07-23.jpg` gives 2025-01-05 22:07:23.
12. `dji`: `(?i:DJI)_` Y Mo D H Mi S `_[0-9]{4}(?:_[A-Za-z])?`. Example `DJI_20250105220723_0001_D.JPG` gives 2025-01-05 22:07:23.
13. `epoch-ms-prefixed`: `(?i:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{13})`. Example `mmexport1736114843000.jpg` gives the instant 1736114843 s = 2025-01-05 22:07:23 UTC (07:07:23 on 2025-01-06 in UTC+9).
14. `epoch-s-prefixed`: `(?i:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{10})`. Example `Snapchat-1736114843.jpg` gives the same instant as above.
15. `epoch-ms-bare`: `(?P<epoch>[0-9]{13})`. Example `IMG_1736114843000_999.jpg` gives the same instant as above.

Date-only patterns (precision class "date only"; see DET-12):

16. `whatsapp-classic`: `(?i:IMG|VID)-` Y Mo D `-WA[0-9]{4}`. Example `IMG-20250105-WA0001.jpg` gives date 2025-01-05, time unknown.
17. `whatsapp-image-date`: `(?i:WhatsApp (?:Image|Video)) ` Y `-` Mo `-` D. Example `WhatsApp Image 2025-09-08.jpeg` gives date 2025-09-08, time unknown. A name that also has the ` at HH.mm.ss` part is won by `whatsapp-image` because its span is longer.

- **DET-12** Epoch patterns accept 1_000_000_000 s (2001-09-09 01:46:40 UTC) up to the end of the current year plus 1; outside that range the reason is `OutOfRange`. The epoch is an instant; the wall-clock time shown and written depends on the chosen time zone (TZ-1). There is no bare 10-digit pattern, because a bare 10-digit run is too often a phone number or an id.
- **DET-13** Date-only precision rule: when a date-only pattern wins and the file's current metadata date falls on the same calendar day (in the chosen zone), Retime keeps that metadata time of day and treats the file as already matching. Otherwise the time is 12:00:00 local. A date-only row shows the precision label `date only` and follows the same selection rules as every other row (SEL-1 to SEL-3).
- **DET-14** Names with no date in them are not detectable from the name and appear as `NoPattern`: camera counters such as `GOPR0001.JPG` and `GX010001.MP4`, Zalo exports, Messenger `received_<id>` files and similar. The metadata date column still shows their current date.
- **DET-15** Every built-in pattern has a unit test per example above. Further expected results that are also tests:
  - `PXL_20250105_220723.jpg` gives 2025-01-05 22:07:23 through `prefixed-underscore`.
  - `IMG20250923080339.heic` gives 2025-09-23 08:03:39.
  - `VID20250105215316.mp4` gives 2025-01-05 21:53:16; `VID20250922170304.mp4` gives 2025-09-22 17:03:04.
  - `2025-02-30_10.00.00.jpg` is `InvalidDate`.
  - `20251301_000000.jpg` is `InvalidDate` (month 13).
  - `20250229_120000.jpg` is `InvalidDate` (2025 is not a leap year); `20240229_120000.jpg` gives 2024-02-29 12:00:00.
  - `20250105_226000.jpg` is `InvalidDate` (minute 60).
  - `00000105_220723.jpg` is `InvalidDate`.
  - `IMG-20250105-WA0001.jpg` is date-only 2025-01-05.
  - `IMG_1736114843000_999.jpg` gives the epoch instant above.
  - `2025010522.jpg` (10 digits) and `holiday.jpg` are `NoPattern`.
  - A name with a 16-digit counter and no other pattern, such as `12345678901234567.jpg` (17 digits), is `NoPattern` because no body may begin or end inside a longer run of digits.
- **DET-16** Specificity unit tests: `Screenshot_20250629-020900.png` is won by `screenshot-compact` (not `compact-underscore`); `IMG20250105220012.jpg` is won by `prefixed-compact` (not `compact-14`); `WhatsApp Image 2025-09-08 at 16.29.32.jpeg` is won by `whatsapp-image` (not `whatsapp-image-date`).

### Preview table and selection

- **PRV-1** The table shows every file, not a sample. It is virtualized and sortable. Columns: selection checkbox, file name, folder, pattern, name date, current metadata date, delta, precision, status, writer.
- **PRV-2** Status values: `Ready`, `Flagged` (valid metadata date differs from the name date), `Unchanged` (metadata already equals the name date to the second), `NoMatch` with reason (DET-6), `Unsupported`, `FileTimesOnly`, then after apply `Written`, `Skipped`, `Failed`, `Cancelled`.
- **PRV-3** Filters: "mismatched only" (rows whose metadata date differs from the name date, including missing and bogus), type filter, text filter on name or folder.
- **PRV-4** Header counters: TOTAL, OK, NO-MATCH, SKIPPED, UNSUPPORTED, FAILED. TOTAL counts all scanned files; OK counts files with a valid detection; NO-MATCH counts the rest and is split by reason in the tooltip and the report.
- **PRV-5** Row detail lists every candidate pattern with its matched text, parsed date or failure reason, and marks the winner.
- **PRV-6** Plan mode (dry run) is the preview itself: nothing is written until the user presses "Apply N files". The CLI offers `--dry-run`.
- **SEL-1** Selection when the current metadata date is valid and differs from the name date: the row is flagged and not selected.
- **SEL-2** Selection when the current metadata date is missing or bogus: the row is selected. A date is bogus when any of these holds: it is missing; its year is 1971 or earlier; it is exactly 1904-01-01 00:00:00 or exactly 1970-01-01 00:00:00 (epoch zero); or it lies within 120 seconds of the file's system created or modified time while differing from the name date by more than 1 day (a copy or transfer stamp).
- **SEL-3** Rows with `NoMatch` or `Unchanged` are not selectable. `Unsupported` rows cannot be written. `FileTimesOnly` rows are selectable and only the file times are written.
- **SEL-4** The user can select all, select none, invert, select flagged, and toggle single rows. The "Apply N files" button shows the count of selected writable rows and is disabled at zero. No confirmation is assumed: apply never runs on Enter, on startup or without the button.
- **SEL-5** The current metadata date is read before the plan is shown (READ-1). When the format cannot be read, the column shows `unknown` and the row follows the rule for a missing date.
- **READ-1** Read the current metadata date from EXIF `DateTimeOriginal` (then `CreateDate`) for images, from the QuickTime movie header creation time for MP4, MOV, M4V and 3GP, and from the audio tag date for audio, using the `nom-exif` crate and `lofty`; formats those readers do not cover are read in one batch through the bundled ExifTool.

### Time zone and offset

- **TZ-1** The user chooses a time zone, default the system zone. A naive name time is interpreted in that zone.
- **TZ-2** EXIF images: write `DateTimeOriginal`, `CreateDate`, `ModifyDate` as local wall-clock text `yyyy:MM:dd HH:mm:ss` and write `OffsetTime`, `OffsetTimeOriginal`, `OffsetTimeDigitized` as the zone's UTC offset at that instant, for example `+07:00`.
- **TZ-3** QuickTime atoms and file times are stored as UTC instants: the local name time is converted to UTC using the chosen zone before it is written. Whether ExifTool needs the `QuickTimeUTC` API option for the paths where it still writes QuickTime values is settled by Spike S3.
- **TZ-4** Daylight saving: a local time that does not exist (skipped hour) or exists twice (repeated hour) follows a fixed rule (see the open question about ambiguous local times) and the row shows a warning.
- **TZ-5** Epoch patterns carry an instant; the wall-clock time they show and write comes from the chosen zone (DET-12).
- **TZ-6** Display format in the table and CSV is `yyyy-MM-dd HH:mm:ss`; ExifTool text format is `yyyy:MM:dd HH:mm:ss`. Written values have no fractional seconds: sub-second parts are exactly zero for EXIF and file times.

### Writing, per engine

- **WRT-1** Engine assignment is a data table (the capability matrix below). A file is written by exactly one metadata engine, plus file times when selected. No format is attempted that the matrix does not list.
- **WRT-2** ExifTool engine: the bundled `exiftool` (13.68) writes `DateTimeOriginal`, `CreateDate`, `ModifyDate` and the three `OffsetTime*` tags to a temporary copy of the file, with arguments `-charset filename=utf8` and `-m`, read from an argument file (`-@`). It runs with no console window. A long run keeps one ExifTool process alive with `-stay_open True -@ -` and sends commands over stdin.
- **WRT-3** Native QuickTime engine: Retime patches in place, with fixed-width writes, these seconds-since-1904-01-01-00:00:00-UTC fields: `moov/mvhd` creation and modification, every `moov/trak/tkhd` creation and modification, every `moov/trak/mdia/mdhd` creation and modification. Atoms of version 0 hold unsigned 32-bit values and atoms of version 1 hold unsigned 64-bit values. The 64-bit extended atom size (size field equal to 1) is supported. The `moov` atom may be at the start or the end of the file. The file never changes length. The modification times are set equal to the name date (UTC).
- **WRT-4** QuickTime `Keys:CreationDate` (`com.apple.quicktime.creationdate`, a string with an offset) is written for MOV and MP4 only when that key already exists in the file.
- **WRT-5** Audio engine: `lofty` writes ID3v2 `TDRC` for MP3 (plus `TYER`, `TDAT`, `TIME` when the tag is version 2.3), Vorbis comment `DATE` for FLAC and OGG, and the MP4 `(c)day` atom for M4A. `lofty` rewrites the file, so it follows the temp-verify-replace flow of SAF-1. WAV is written through RIFF INFO `ICRD` only if Spike S1 shows it round-trips; otherwise WAV is file times only. AAC (ADTS) has no tag container and is file times only.
- **WRT-6** File times (optional, default on): set creation, last-write and last-access time to the name instant with `std::fs::File::set_times` and the Windows creation-time extension. File times are applied after the metadata write and replacement, because replacing a file resets its creation time.
- **WRT-7** When the file times option is off, Retime restores the file's original creation, last-write and last-access times after a metadata write, so the option really means "leave file times alone".
- **WRT-8** Formats with no metadata writer get file times only (when the option is on) and show `FileTimesOnly`. With the option off they show `Unsupported` and are not selectable.
- **WRT-9** The exact set of fields per file is shown in the row detail before apply and written to the journal after apply.

Capability matrix (O5 and the engine decision; each row is verified by Spike S1):

| Extensions | Engine | Fields written |
|---|---|---|
| jpg, jpeg, tiff, tif | ExifTool | EXIF dates, OffsetTime* |
| png, webp, heic, heif, avif | ExifTool | EXIF dates, OffsetTime* |
| gif | ExifTool | XMP create date (EXIF has no GIF container) |
| mp4, m4v, mov, 3gp | Native QuickTime patch | mvhd, tkhd, mdhd create and modify; Keys date if present |
| mp3 | lofty | TDRC (and TYER, TDAT, TIME for v2.3) |
| flac, ogg | lofty | Vorbis DATE |
| m4a | lofty | MP4 day atom |
| wav | lofty RIFF INFO, else file times only | ICRD (decided by Spike S1) |
| bmp, mkv, webm, mpg, mpeg, avi, aac | File times only | none |

### Safety

- **SAF-1** Temp-verify-replace for the ExifTool and lofty engines: write the new content to a temporary file in the same folder (so the replacement is atomic on the same volume), re-read the temporary file and compare the parsed date with the intended value to within 1 second, then replace the original with `ReplaceFileW` or an equivalent atomic rename. On any failure the original file is left untouched and the temporary file is deleted. Read-only attribute and ACLs of the original are preserved.
- **SAF-2** Native QuickTime patch is in place, so its safety comes from the journal: the original bytes of every field are written to the journal and flushed before the first write; after the patch the fields are read back and compared; on a mismatch the original bytes are restored.
- **SAF-3** Success means all of: process exit code 0 (for ExifTool), no unexpected stderr, and the read-back value matches within 1 second. A file that is not changed by the tool is never counted as updated. Counts in the result come from real per-file outcomes.
- **SAF-4** Undo journal: before each file is touched, one JSON line is appended to `%LOCALAPPDATA%\Retime\journal\<run-id>.jsonl` with path, engine, the old values of every field and of the three file times, the new values, and a status updated to `done` or `failed`. `undo` restores the old values, newest first. A run interrupted by power loss or a crash is recovered at the next start: pending entries are rolled back or reported.
- **SAF-5** `_original` copy is opt-in and off by default. When on, the original file is copied beside it as `<name>_original<ext>` before the write, and the journal records the copy so undo can restore from it.
- **SAF-6** Disk space: before apply, Retime checks the free space on each target volume against the largest selected file written by a rewriting engine and warns before starting. Native QuickTime patches need no extra space, so large videos are not copied.
- **SAF-7** A file that is locked, read-only or missing at write time is reported as `Failed` with the system reason and the run continues with the next file.
- **SAF-8** A name date always wins only where the user has selected the row. A valid metadata date that differs is never replaced by default (SEL-1).
- **SAF-9** Stale temporary files from an interrupted run are listed at the next start and deleted only with the user's confirmation.

### Background job

- **JOB-1** Apply runs on a background worker; the window stays responsive. Progress shows files done, total, current file name, bytes where known, and estimated time left.
- **JOB-2** Cancel stops after the current file, finishes its journal entry, and marks the remaining rows `Cancelled`. Cancel never leaves a half-written file.
- **JOB-3** Scan and metadata read are also background jobs with progress and cancel.
- **JOB-4** Each file yields exactly one outcome value: `Written`, `Skipped`, `Unsupported`, `Failed(reason)`, `Cancelled`.
- **JOB-5** Logging: `tracing` writes to `%LOCALAPPDATA%\Retime\logs\`; the verbose setting turns on the per-pattern trace of DET-11.
- **JOB-6** Settings persist in `%APPDATA%\Retime\settings.json`: last folder, Recurse, time zone, file times option, `_original` option, custom patterns, verbose log.

### Report and CSV

- **RPT-1** After apply, the result screen shows the counters of PRV-4 with the final "Updated X of Y" ratio, a hint when some files did not parse, and a list of failures with reasons.
- **RPT-2** CSV export columns: path, pattern, name date, precision, previous metadata date, new date, engine, status, message. The file is UTF-8 with a byte order mark so a spreadsheet opens it correctly.
- **RPT-3** Scan errors (SCN-6) are part of the report.

### Headless command line

- **CLI-1** `retime-cli` shares the core library with the window. Commands: `scan`, `plan`, `apply`, `undo`. Flags: `--recursive`, `--types`, `--tz`, `--dry-run`, `--yes`, `--csv <path>`, `--file-times`, `--backup`.
- **CLI-2** `apply` without `--yes` asks on the console and defaults to No. With `--dry-run` nothing is written.
- **CLI-3** Exit codes: 0 success, 1 some files failed, 2 invalid arguments or path, 3 ExifTool missing or wrong version, 4 cancelled.
- **CLI-4** Output is plain English, one line per file in verbose mode, a counter summary at the end.

### Packaging and licensing

- **PKG-1** Version 1 ships as a portable zip: `retime.exe`, `retime-cli.exe`, the `exiftool/` folder (the ExifTool Windows executable and its support folder), `LICENSE` and `THIRD_PARTY_NOTICES.md`.
- **PKG-2** ExifTool is found next to the executable, never on `PATH`. A start-up self-check runs `exiftool -ver` and compares the result with 13.68.
- **PKG-3** A fetch script downloads the pinned ExifTool 13.68 Windows archive, verifies its SHA-256 against a value stored in the script, and unpacks it into the git-ignored `vendor/` folder. No third-party binary is committed.
- **PKG-4** An MSI installer is a later phase after the portable zip is stable.
- **PKG-5** Releases use semantic versioning with a changelog.
- **LIC-1** Retime's own code is MIT licensed (`LICENSE`).
- **LIC-2** Slint is used under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0. The About dialog shows the Slint attribution (the `AboutSlint` widget) and the README carries the "Made with Slint" statement.
- **LIC-3** ExifTool is bundled unmodified as a separate executable under the Perl Artistic License or the GPL; `THIRD_PARTY_NOTICES.md` carries the notice.
- **LIC-4** The planned Rust crates and their licenses are listed in `THIRD_PARTY_NOTICES.md` and checked before each release.

### Testing

- **TST-1** Fixtures are synthetic: tiny JPEG, PNG, HEIC, MP4, MOV, MP3 and FLAC files with known metadata, generated at test time or stored under `tests/fixtures/`. No personal media is ever used.
- **TST-2** The pattern table of DET has a `cargo test` case for every example and every rule of DET-15 and DET-16.
- **TST-3** Writers have round-trip tests: write, read back, undo, read back again.
- **TST-4** Tests cover Vietnamese file names and a path longer than 260 characters (PLT-5).

## Constraints

- Windows only; Rust stable, MSVC target; Slint 1.19.x; bundled ExifTool 13.68.
- Crate versions are pinned in `Cargo.toml` after a `cargo search` at the time of Phase 0.
- No telemetry, no network at run time.

## Target

A portable zip that a phone owner can unpack, point at a folder of mismatched files, review a full table and apply, with an undo, and that a script can drive through the same engine.

## Out of scope for version 1

- Renaming files, reading dates from file contents other than metadata, editing GPS or other tags, non-Windows platforms, day-month-year or 12-hour name layouts, an installer (later phase).
