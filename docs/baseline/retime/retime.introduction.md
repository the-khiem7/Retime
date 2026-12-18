---
baseline_schema: "3.1.0"
pack: "retime"
document: "introduction"
status: "draft"
updated: "2026-12-15"
code_ref: "611a603"
---

# Retime - introduction and requirements

## Current truth

Retime is a product in development. The repository holds a Cargo workspace (`crates/retime-core`, `retime-app`, `retime-cli`, `retime-fixtures`), the ExifTool fetch script, the check script, this pack, the spike reports under `docs/spikes/` and the spike prototypes under `spikes/` (reference only, not workspace members). The three spikes (write engines, Slint table, patterns and time) are finished and their results are folded into the requirements below. Implemented and tested: platform and scan rules (PLT-5 for scan and read, SCN-1 to SCN-9), detection (DET-1 to DET-9, DET-12 to DET-16; DET-11 as trace events), the selection and status rules of the plan (SEL-1 to SEL-6, PRV-2, PRV-4 and PRV-5 as core data, DET-13), reading (READ-1, SEL-5), the time zone rules (TZ-1, TZ-4 to TZ-6 in `time`) the test rules TST-1, TST-2 and TST-4 for read and scan, and, in the core library, writing and safety (WRT-1 to WRT-9, TZ-2, TZ-3, SAF-1 to SAF-9), the background apply job (JOB-1, JOB-2, JOB-4), the dry run (PRV-6) and the report model with CSV export (RPT-1 to RPT-3), with the round-trip tests of TST-3 and TST-5. The portable zip, the README, the changelog and the license review of Phase 6 are done (RTM-D47). The window `retime.exe` is implemented and verified automatically (Phase 4: the PRV table, the SEL-4 commands, JOB-1 to JOB-6 with the log file and settings, the result screen, RPT-1 to RPT-3, the About dialog with the Slint attribution); what needs a person is the release checklist in `retime.roadmap.md`. Planned, not implemented: the MSI installer (Phase 7) and the log file of JOB-5 for the command line. The headless command line (CLI-1 to CLI-4) is implemented as `retime-cli.exe` with the commands `scan`, `plan`, `apply`, `undo`, `patterns` and `test-name`; its usage and JSON schema are in `retime.useguide.md` and its choices are RTM-D44. Two limits are recorded as risks: file times on FAT32 and exFAT are not measured (no such volume could be made without elevation), and ExifTool 13.68 writes some HEIF layouts only after a retry (RTM-D40). Decisions and their reasons live in `retime.hallucination.md`; phases and gates live in `retime.roadmap.md`; module layout lives in `retime.sourcecode.md`.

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
- **PLT-5** File names and folder names with any Unicode characters (for example Vietnamese) and paths longer than 260 characters work. This is verified on NTFS with fixtures for standard file calls and for ExifTool with an argument file; FAT32 and exFAT are a Phase 3 check (RTM-D31).

### Scanning and filters

- **SCN-1** Choose a folder with a picker or drag and drop. A pasted path with surrounding quotes is accepted with the quotes removed. An invalid path shows an inline error.
- **SCN-2** Recurse into sub-folders is a checkbox, default on.
- **SCN-3** Scanning lists files only and compares the extension case-insensitively against the supported extension table (SCN-5). The first bytes of each listed file then decide its format: when they name another format than the extension (a JPEG named `.HEIC`), the file is treated and written as the format of its content, keeps its name, and its row carries a warning (RTM-D48).
- **SCN-4** The type filter selects by kind (Image, Video, Audio) and by single extension. Files whose extension is not in the table are not listed.
- **SCN-5** Supported extensions: images `jpg`, `jpeg`, `png`, `heic`, `heif`, `avif`, `gif`, `bmp`, `tiff`, `tif`, `webp`; video `mp4`, `m4v`, `mov`, `avi`, `mkv`, `webm`, `3gp`, `mpg`, `mpeg`; audio `wav`, `mp3`, `aac`, `flac`, `ogg`, `m4a`. Extensions `xmp`, `json`, `txt` and every other extension are skipped on purpose.
- **SCN-6** Errors during enumeration (access denied, path too long, vanished file) are never swallowed. They are counted, shown in the result of the scan and written to the report.
- **SCN-7** Hidden and system files are included and flagged `hidden` in the table (RTM-D23). A row is hidden when the HIDDEN or SYSTEM attribute is set or the name starts with a dot (AppleDouble `._IMG_...` and Android `.trashed-...` files match patterns without the attribute). A setting "include hidden and system files" is on by default. Hidden rows are not preselected (SEL-2). A protected folder such as `System Volume Information` fails with access denied and is a scan error (SCN-6).
- **SCN-8** Two files with the same name in different folders are two rows; the full path is the identity of a row.
- **SCN-9** The stem of a file is its name without the last extension only: `a.b.mp4` has the stem `a.b`.

### Detection

All patterns use the Rust `regex` crate with ASCII digits only (`[0-9]`, never `\d`, so non-ASCII digits never match). The pattern text is compared to the stem (SCN-9), case-insensitively for the literal words. Case-insensitive literal groups are written `(?i-u:...)` so Unicode case folding never matches (for example U+017F against `s`).

- **DET-1** Every pattern is token-bounded. A pattern body (named `BODY` below) is compiled as `(?:^|[^0-9])(?P<span>BODY)(?:$|[^0-9])`. The body never starts or ends inside a longer run of digits. The named group `span` is the matched text used for specificity. Detection searches again from one character after the start of each match, so adjacent tokens that share a boundary character are all found (`20250105_220723_20250106_080000` has two candidates).
- **DET-2** Every pattern captures named groups `year`, `mon`, `day`, `hour`, `minute`, `second` (all two digits except `year`, four digits), or a group `epoch` for epoch patterns, or only `year`, `mon`, `day` for date-only patterns. These names are also the contract of custom patterns (DET-9). The short aliases `y`, `M`, `d`, `h`, `m`, `s` are accepted in custom patterns and mapped to the same groups.
- **DET-3** Detection returns every pattern that matches, with its parsed date or its reason for failing. It never stops at the first regex hit.
- **DET-4** Winner rule (specificity): among candidates with a valid date, the winner is the one with the longest `span` text (counted in characters); a pattern with a literal prefix therefore beats a bare numeric pattern on the same name; ties are broken first by the order of the pattern table below, then by the earlier position in the stem. All candidates are shown in the row detail view.
- **DET-5** Strict calendar validation: month 1 to 12, day valid for that month and year (Feb 29 only in leap years), hour 0 to 23, minute 0 to 59, second 0 to 59, year 1970 to the current year plus 1 (RTM-D22), checked after the calendar and the clock. Year `0000` is `InvalidDate`; year 1969 is `OutOfRange`. A candidate that fails validation is not a winner and detection continues with the next candidate. Impossible dates such as `2025-02-30` and year `0000` are rejected by this explicit check, not by an accidental exception.
- **DET-6** When no candidate is valid, the file's detection result is one of three reasons: `NoPattern` (no regex matched), `InvalidDate` (a regex matched but the calendar or time check failed), `OutOfRange` (the year range or the epoch range failed). When several candidates fail, the reason is that of the failed candidate with the longest span (`21000229_120000.jpg` is `InvalidDate`; `99991231235959.jpg` is `OutOfRange`). The reason is shown in the table and written to the report.
- **DET-7** The parsed value is a naive local wall-clock time (or, for epoch patterns, an instant). Conversion to a time zone happens in one place (TZ-1).
- **DET-8** Detection of a file runs once. The result is carried in the plan and reused by preview, apply and report; it is never recomputed on different code paths.
- **DET-9** Custom pattern: the user enters a regular expression with the named groups of DET-2 and a list of sample names; a live test shows the parsed date or the reason for each sample. A custom pattern is saved in settings and joins the table with a higher tie-break priority than the built-in patterns.
- **DET-10** Only year-month-day order and a 24-hour clock are detected. Names written day-month-year, with two-digit years or with a 12-hour clock are not detected and appear as `NoPattern`; this is documented behavior, not a silent guess. One exception: a 12-hour WhatsApp name such as `WhatsApp Image 2025-09-08 at 4.29.32 PM.jpeg` is detected as `date only` 2025-09-08 through pattern 17 (pattern 9 needs a two-digit hour), which is a safe result (DET-13). Names such as `WIN_20250105_22_07_23_Pro.jpg`, `signal-2025-01-05-22-07-23-123.jpg`, the macOS `Screenshot 2025-06-29 at 14.30.05.png` and the Vietnamese Windows screenshot name `Ảnh chụp màn hình 2025-06-29 020900.png` stay `NoPattern` in version 1. Patterns for `WIN_`, `signal-` and the Vietnamese screenshot prefix are a later-phase item (RTM-D32); users can add them as custom patterns (DET-9).
- **DET-11** Debug trace: a verbose setting logs, per file, each pattern tried, the text matched, the groups and the outcome (see JOB-5 for log location).

#### Built-in pattern table

Order below is the first tie-break order. Each line gives the body (the `span` content), an example, and the expected result in a time zone of UTC when a zone matters. Bodies use the abbreviations Y = `(?P<year>[0-9]{4})`, Mo = `(?P<mon>[0-9]{2})`, D = `(?P<day>[0-9]{2})`, H = `(?P<hour>[0-9]{2})`, Mi = `(?P<minute>[0-9]{2})`, S = `(?P<second>[0-9]{2})`; the written regex in code expands them exactly.

1. `prefixed-compact`: `(?i-u:IMG|VID|PXL)` Y Mo D H Mi S. Example `IMG20250105220012.jpg` gives 2025-01-05 22:00:12. Example `VID20231226211714.mp4` gives 2023-12-26 21:17:14.
2. `prefixed-underscore`: `(?i-u:IMG|VID|PXL)[_-]` Y Mo D `[_-]` H Mi S `(?:[0-9]{3})?`. Example `VID_20220130_220908.mp4` gives 2022-01-30 22:09:08. Example `PXL_20250105_220723456.mp4` gives 2025-01-05 22:07:23 (the three trailing digits are milliseconds and are dropped).
3. `compact-underscore`: Y Mo D `[_-]` H Mi S. Example `20250105_220723.jpg` gives 2025-01-05 22:07:23. Example `20250105_220723(1).jpg` gives the same.
4. `compact-14`: Y Mo D H Mi S (a bare run of exactly 14 digits). Example `20250105220723.jpg` gives 2025-01-05 22:07:23.
5. `dashed-dot`: Y `[-_]` Mo `[-_]` D `[_ ]` H `\.` Mi `\.` S. Example `2025-01-05_22.07.23.jpg` gives 2025-01-05 22:07:23.
6. `screenshot-space`: `(?i-u:Screenshot) ` Y `-` Mo `-` D ` ` H Mi S. Example `Screenshot 2025-06-29 020900.png` gives 2025-06-29 02:09:00. Example `Screenshot 2025-06-29 020900 (1).png` gives the same.
7. `screenshot-dashed`: `(?i-u:Screenshot)[_ ]` Y `-` Mo `-` D `-` H `-` Mi `-` S `(?:-[0-9]{3})?`. Example `Screenshot_2025-06-29-02-09-00-123_com.app.png` gives 2025-06-29 02:09:00.
8. `screenshot-compact`: `(?i-u:Screenshot)[_ ]` Y Mo D `[-_]` H Mi S. Example `Screenshot_20250629-020900.png` gives 2025-06-29 02:09:00.
9. `whatsapp-image`: `(?i-u:WhatsApp (?:Image|Video)) ` Y `-` Mo `-` D ` at ` H `\.` Mi `\.` S. Example `WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg` gives 2025-09-08 16:29:32.
10. `retouch`: `(?i-u:retouch_)` Y Mo D H Mi S `[0-9]{2}`. Example `retouch_2025092312491695.jpg` gives 2025-09-23 12:49:16 (the last two digits are a counter and are dropped).
11. `telegram`: `(?i-u:photo|video)_` Y `-` Mo `-` D `_` H `-` Mi `-` S. Example `photo_2025-01-05_22-07-23.jpg` gives 2025-01-05 22:07:23.
12. `dji`: `(?i-u:DJI)_` Y Mo D H Mi S `_[0-9]{4}(?:_[A-Za-z])?`. Example `DJI_20250105220723_0001_D.JPG` gives 2025-01-05 22:07:23.
13. `epoch-ms-prefixed`: `(?i-u:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{13})`. Example `mmexport1736114843000.jpg` gives the instant 1736114843 s = 2025-01-05 22:07:23 UTC (07:07:23 on 2025-01-06 in UTC+9).
14. `epoch-s-prefixed`: `(?i-u:mmexport|FB_IMG_|wx_camera_|Snapchat-)(?P<epoch>[0-9]{10})`. Example `Snapchat-1736114843.jpg` gives the same instant as above.
15. `epoch-ms-bare`: `(?P<epoch>[0-9]{13})`. Example `IMG_1736114843000_999.jpg` gives the same instant as above.

Date-only patterns (precision class "date only"; see DET-12):

16. `whatsapp-classic`: `(?i-u:IMG|VID)-` Y Mo D `-WA[0-9]{4}`. Example `IMG-20250105-WA0001.jpg` gives date 2025-01-05, time unknown.
17. `whatsapp-image-date`: `(?i-u:WhatsApp (?:Image|Video)) ` Y `-` Mo `-` D. Example `WhatsApp Image 2025-09-08.jpeg` gives date 2025-09-08, time unknown. A name that also has the ` at HH.mm.ss` part is won by `whatsapp-image` because its span is longer.

- **DET-12** Epoch patterns accept 1_000_000_000 s (2001-09-09 01:46:40 UTC) up to the end of the current year plus 1; outside that range the reason is `OutOfRange`. The epoch is an instant; the wall-clock time shown and written depends on the chosen time zone (TZ-1). There is no bare 10-digit pattern, because a bare 10-digit run is too often a phone number or an id. A bare 13-digit number inside the epoch range is accepted (`1234567890123.jpg` gives 2009-02-13 23:31:30 UTC); it cannot be told from a real millisecond name, so SEL-1 (a valid, different metadata date keeps the row unselected) and the pattern column are the guard.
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
  - `ſcreenshot 2025-06-29 020900.png` (long s, U+017F) is `NoPattern` because literal words fold ASCII only (DET-1).
  - `20250105_220723_to_20250106_080000.jpg` has two candidates of the same pattern and span length; the earlier position wins and gives 2025-01-05 22:07:23 (DET-4).
  - `21000229_120000.jpg` is `InvalidDate` and `99991231235959.jpg` is `OutOfRange` (DET-5, DET-6).
  - A name with a 16-digit counter and no other pattern, such as `12345678901234567.jpg` (17 digits), is `NoPattern` because no body may begin or end inside a longer run of digits.
- **DET-16** Specificity unit tests: `Screenshot_20250629-020900.png` is won by `screenshot-compact` (not `compact-underscore`); `IMG20250105220012.jpg` is won by `prefixed-compact` (not `compact-14`); `WhatsApp Image 2025-09-08 at 16.29.32.jpeg` is won by `whatsapp-image` (not `whatsapp-image-date`).

### Preview table and selection

- **PRV-1** The table shows every file, not a sample. It is virtualized and sortable. Columns: selection checkbox, file name, folder, pattern, name date, current metadata date, delta, precision, status, writer.
- **PRV-2** A row may carry a warning (a time that falls in a DST gap or fold, TZ-4; a `Keys` date string of unknown shape, WRT-4) shown in the row and in the report. Status values: `Ready`, `Flagged` (valid metadata date differs from the name date), `Unchanged` (metadata already equals the name date to the second), `NoMatch` with reason (DET-6), `Unsupported`, `FileTimesOnly`, then after apply `Written`, `Skipped`, `Failed`, `Cancelled`.
- **PRV-3** Filters: "mismatched only" (rows whose metadata date differs from the name date, including missing and bogus), type filter, text filter on name or folder.
- **PRV-4** Header counters: TOTAL, OK, NO-MATCH, SKIPPED, UNSUPPORTED, FAILED. TOTAL counts all scanned files; OK counts files with a valid detection; NO-MATCH counts the rest and is split by reason in the tooltip and the report.
- **PRV-5** Row detail lists every candidate pattern with its matched text, parsed date or failure reason, and marks the winner.
- **PRV-6** Plan mode (dry run) is the preview itself: nothing is written until the user presses "Apply N files". The CLI offers `--dry-run`.
- **SEL-1** Selection when the current metadata date is valid and differs from the name date: the row is flagged and not selected.
- **SEL-2** Selection when the current metadata date is missing or bogus: the row is selected. A date is bogus when any of these holds: it is missing; its year is 1971 or earlier; it is exactly 1904-01-01 00:00:00 or exactly 1970-01-01 00:00:00 (epoch zero); or it lies within 120 seconds of the file's system created or modified time while differing from the name date by more than 1 day (a copy or transfer stamp). A hidden row (SCN-7) is never preselected, whatever its date; the user selects it explicitly (select all, select flagged).
- **SEL-3** Rows with `NoMatch` or `Unchanged` are not selectable. `Unsupported` rows cannot be written. `FileTimesOnly` rows are selectable and only the file times are written.
- **SEL-4** The user can select all, select none, invert, select flagged, and toggle single rows. The "Apply N files" button shows the count of selected writable rows and is disabled at zero. No confirmation is assumed: apply never runs on Enter, on startup or without the button.
- **SEL-5** The current metadata date is read before the plan is shown (READ-1). When the format cannot be read, the column shows `unknown` and the row follows the rule for a missing date.
- **SEL-6** A metadata date equals the name date when both are the same whole second after zone conversion, with no tolerance; fractional seconds of existing metadata are truncated (RTM-D27).
- **READ-1** Read the current metadata date from EXIF `DateTimeOriginal` (then `CreateDate`) for images, from the QuickTime movie header creation time for MP4, MOV, M4V and 3GP, and from the audio tag date for audio, using the `nom-exif` crate and `lofty`; formats those readers do not cover are read in one batch through the bundled ExifTool. `nom-exif` 3.8.0 gaps measured in Spike S1: it reads a version 1 `mvhd` atom as 1904-01-01; it answers `unsupported media format` for an M4V or M4A whose `moov` ExifTool moved in front of `mdat`; it fails on a JPEG that holds XMP and no EXIF; it has no reader for GIF, BMP, MP3, FLAC, OGG, WAV, AAC or AVI. Those cases go to the ExifTool batch read (one `-j` command reads 200 files in about 0.6 to 2 seconds). The native QuickTime scanner of WRT-3 also reads the raw `mvhd`, `tkhd` and `mdhd` seconds, so version 1 atoms are read correctly without ExifTool.

### Time zone and offset

- **TZ-1** The user chooses a time zone, default the system zone. A naive name time is interpreted in that zone. The zone control shows the resolved IANA name and its offset; a Vietnamese machine resolves to `Asia/Bangkok`, and the user can pick `Asia/Ho_Chi_Minh` (the two differ before 1975, RTM-D20).
- **TZ-2** EXIF images: write `DateTimeOriginal`, `CreateDate`, `ModifyDate` as local wall-clock text `yyyy:MM:dd HH:mm:ss` and write `OffsetTime`, `OffsetTimeOriginal`, `OffsetTimeDigitized` as the zone's UTC offset at that instant, for example `+07:00`.
- **TZ-3** QuickTime atoms and file times are stored as UTC instants. Retime converts the local name time to a UTC instant with the chosen zone in one place (`time` module, `jiff`, DET-7) before any write. QuickTime dates (`mvhd`, `tkhd`, `mdhd`, `Keys:CreationDate`) of MP4, MOV, 3GP, M4V and M4A are written only by the native patch (WRT-3, WRT-4) with that instant. ExifTool never writes QuickTime dates and is never called with `-api QuickTimeUTC`: measured on ExifTool 13.68, the option converts with the zone of the ExifTool process, not the chosen zone, and without it the text is stored verbatim and an offset is ignored (RTM-D29).
- **TZ-4** Daylight saving: a repeated local time takes the earlier occurrence; a skipped local time moves forward by the length of the gap (30 minutes at Lord Howe, 1 hour elsewhere); this is the `jiff` `compatible` disambiguation. The row shows a warning derived from the `Fold` or `Gap` kind. The EXIF wall text is rendered from the resulting instant in the zone, so the text and `OffsetTime*` always agree (RTM-D21).
- **TZ-5** Epoch patterns carry an instant; the wall-clock time they show and write comes from the chosen zone (DET-12).
- **TZ-6** Display format in the table and CSV is `yyyy-MM-dd HH:mm:ss`; ExifTool text format is `yyyy:MM:dd HH:mm:ss`. Written values have no fractional seconds: sub-second parts are exactly zero for EXIF and file times.

### Writing, per engine

- **WRT-1** Engine assignment is a data table (the capability matrix below). A file is written by exactly one metadata engine, plus file times when selected. No format is attempted that the matrix does not list.
- **WRT-2** ExifTool engine, images only: the bundled `exiftool` (13.68) writes `DateTimeOriginal`, `CreateDate`, `ModifyDate` and the three `OffsetTime*` tags (PNG also `PNG:CreationTime`; GIF the XMP `CreateDate` and `ModifyDate`, because EXIF is not writable there) to a temporary copy of the file, with arguments `-charset filename=utf8` and `-m`, read from an argument file (`-@`). It runs with no console window. ExifTool never writes QuickTime dates (TZ-3). A run keeps one ExifTool process alive with `-stay_open True -@ -`: one command per file, `-echo4` with an end marker so the reader knows stderr is complete, and a per-command timeout. A warm session writes a small file in 5 to 16 ms (58 to 150 files per second over 1 000 files); a process per file takes about 450 to 560 ms.
- **WRT-3** Native QuickTime engine: Retime patches in place, with fixed-width writes, these seconds-since-1904-01-01-00:00:00-UTC fields: `moov/mvhd` creation and modification, every `moov/trak/tkhd` creation and modification, every `moov/trak/mdia/mdhd` creation and modification, for MP4, MOV, 3GP, M4V and M4A. Atoms of version 0 hold unsigned 32-bit values and atoms of version 1 hold unsigned 64-bit values. The 64-bit extended atom size (size field equal to 1) is supported. The `moov` atom may be at the start or the end of the file. The file never changes length. The modification times are set equal to the name date (UTC). The walker refuses a damaged atom tree (a child leaving its parent, a truncated file, a non-ISO file) and leaves the file byte-identical. M4A also gets the `lofty` `(c)day` write (WRT-5); that write leaves `mvhd`, `tkhd` and `mdhd` untouched, so the native patch covers them.
- **WRT-4** QuickTime `Keys:CreationDate` (`com.apple.quicktime.creationdate`, a string with an offset) is written for MOV and MP4 only when that key already exists in the file, by the native patch. The new string takes the shape of the existing one (same fraction digits, same zone style `Z`, `+HHMM`, `+HH:MM`, `+HH` or none, so the same length) and is patched in place. When the existing string has no recognised shape, that string stays, the six atom fields are written and the row gets a warning (RTM-D24). ExifTool is not used for this key.
- **WRT-5** Audio engine: `lofty` writes ID3v2 `TDRC` for MP3 (an ID3v2.3 file keeps `TYER`, `TDAT`, `TIME` only when written with `use_id3v23(true)`; the default upgrades the tag to v2.4; `TIME` holds `HHMM`, so seconds are lost in v2.3), Vorbis comment `DATE` for FLAC and OGG, the MP4 `(c)day` atom for M4A, and RIFF INFO `ICRD` for WAV through an explicit RIFF INFO tag (+6 bytes; the default tag of a WAV is ID3v2, which adds a 1 072 byte chunk and must not be used). `lofty` rewrites the file, so it follows the temp-verify-replace flow of SAF-1. AAC (ADTS) has no tag container and is file times only (`lofty` can prepend an ID3v2 tag, +1 064 bytes, not used). Measured: payload identical in every row; a 20-minute MP3 takes 5 to 9 ms.
- **WRT-6** File times (optional, default on): set creation, last-write and last-access time to the name instant with `std::fs::File::set_times` and the Windows creation-time extension (`FileTimesExt::set_created`), on a handle opened with access mode `FILE_WRITE_ATTRIBUTES` (0x100), so a read-only file needs no attribute change. File times are the last operation on the final file, after the metadata write, the replacement and the read-back verification: a rename over the original resets all three times, `ReplaceFileW` keeps the creation time but takes the other two from the temp file, a data write through another handle resets write and access time, and any read moves the access time (RTM-D31). Whole-second inputs read back exactly on NTFS; `1601-01-01 00:00:00` is refused by the standard library. Cost: about 0.4 ms per file.
- **WRT-7** When the file times option is off, Retime restores the file's original creation, last-write and last-access times after a metadata write, so the option really means "leave file times alone". The restore is also the last operation, after the last read of the file.
- **WRT-8** Formats with no metadata writer get file times only (when the option is on) and show `FileTimesOnly`. With the option off they show `Unsupported` and are not selectable.
- **WRT-9** The exact set of fields per file is shown in the row detail before apply and written to the journal after apply.

Capability matrix (final; each row was measured by Spike S1, see `docs/spikes/S1-write-engines.md`):

| Extensions | Engine | Fields written |
|---|---|---|
| jpg, jpeg, tiff, tif | ExifTool | EXIF dates, OffsetTime* |
| png | ExifTool | EXIF dates (`eXIf` chunk), OffsetTime*, `PNG:CreationTime` (the Windows shell shows a date only with this chunk) |
| webp, heic, heif, avif | ExifTool | EXIF dates, OffsetTime* |
| gif | ExifTool | XMP `CreateDate` and `ModifyDate` (EXIF has no GIF container) |
| mp4, m4v, mov, 3gp | Native QuickTime patch | mvhd, tkhd, mdhd create and modify; Keys date if present, in the shape of the existing string |
| m4a | `lofty` plus native QuickTime patch | `(c)day` atom by `lofty`; mvhd, tkhd, mdhd create and modify by the native patch |
| mp3 | `lofty` | TDRC (TYER, TDAT, TIME with `use_id3v23(true)` on a v2.3 tag) |
| flac, ogg | `lofty` | Vorbis DATE |
| wav | `lofty`, explicit RIFF INFO tag | ICRD |
| bmp, mkv, avi, aac | File times only | none (no writer: ExifTool cannot write BMP, MKV, AVI; AAC has no tag container) |
| webm, mpg, mpeg | File times only | none (measured: ExifTool refuses to write these files, like mkv and avi) |

Reading uses `nom-exif` and `lofty` first and the ExifTool batch read as the fallback (READ-1).

### Safety

- **SAF-1** Temp-verify-replace for the ExifTool and lofty engines: write the new content to a temporary file in the same folder (so the replacement is atomic on the same volume), re-read the temporary file and compare the parsed date with the intended value to within 1 second, then replace the original with `ReplaceFileW` or an equivalent atomic rename. On any failure the original file is left untouched and the temporary file is deleted. Read-only attribute and ACLs of the original are preserved. The verification read moves the access time, so file times (WRT-6, WRT-7) are set after it.
- **SAF-2** Native QuickTime patch is in place, so its safety comes from the journal: the original bytes of every field are written to the journal and flushed before the first write; after the patch the fields are re-scanned and compared; on a mismatch the original bytes are restored. The patch itself is not flushed to disk: on a 61.5 MB file `sync_data` raised the cost from 0.3 to 0.4 ms to 35 to 73 ms.
- **SAF-3** Success means all of: process exit code 0 (for ExifTool), no unexpected stderr, and the read-back value matches within 1 second. A file that is not changed by the tool is never counted as updated. Counts in the result come from real per-file outcomes.
- **SAF-4** Undo journal: before each file is touched, one JSON line is appended to `%LOCALAPPDATA%\Retime\journal\<run-id>.jsonl` with path, engine, the old values of every field and of the three file times, the new values, and a status updated to `done` or `failed`. `undo` restores the old values, newest first. A run interrupted by power loss or a crash is recovered at the next start: pending entries are rolled back or reported.
- **SAF-5** `_original` copy is opt-in and off by default. When on, the original file is copied beside it as `<name>_original<ext>` before the write, and the journal records the copy so undo can restore from it.
- **SAF-6** Disk space: before apply, Retime checks the free space on each target volume against the largest selected file written by a rewriting engine (ExifTool for images, `lofty` for audio) and warns before starting. Native QuickTime patches need no extra space, so large videos are never copied; ExifTool never writes video dates.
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
- **RPT-2** CSV export columns: path, pattern, name date, precision, previous metadata date, new date, engine, status, warning, message. The file is UTF-8 with a byte order mark so a spreadsheet opens it correctly.
- **RPT-3** Scan errors (SCN-6) are part of the report.

### Headless command line

- **CLI-1** `retime-cli` shares the core library with the window. Commands: `scan`, `plan`, `apply`, `undo`. Flags: `--recursive`, `--types`, `--tz`, `--dry-run`, `--yes`, `--csv <path>`, `--file-times`, `--backup`.
- **CLI-2** `apply` without `--yes` asks on the console and defaults to No. With `--dry-run` nothing is written.
- **CLI-3** Exit codes: 0 success, 1 some files failed, 2 invalid arguments or path, 3 ExifTool missing or wrong version, 4 cancelled.
- **CLI-4** Output is plain English, one line per file in verbose mode, a counter summary at the end. `--json` prints one machine-readable document per command instead (schema in `retime.useguide.md`).

### Packaging and licensing

- **PKG-1** Version 1 ships as a portable zip: `retime.exe`, `retime-cli.exe`, the `exiftool/` folder (`exiftool.exe` and its `exiftool_files/` support folder; the executable is the package file `exiftool(-k).exe` renamed to `exiftool.exe`, because the `-k` variant waits for a key press when started without arguments), `LICENSE` and `THIRD_PARTY_NOTICES.md`.
- **PKG-2** ExifTool is found next to the executable, never on `PATH`. A start-up self-check runs `exiftool -ver` and compares the result with 13.68.
- **PKG-3** A fetch script (`scripts/fetch-exiftool.ps1`) downloads the pinned ExifTool 13.68 Windows archive `exiftool-13.68_64.zip` (11 282 226 bytes) from `https://exiftool.org/`, and falls back to the SourceForge mirror `https://downloads.sourceforge.net/project/exiftool/exiftool-13.68_64.zip` with a download-tool user agent (the default web-request agent receives an HTML page). It verifies the SHA-256 `5A8826D52ECBF52147AD97326B00B35E00168B83FA068931F11BE3984295B7BF` stored in the script (from the checksum list published at exiftool.org; a SourceForge download gave the same hash), copies `exiftool(-k).exe` to `exiftool.exe` beside `exiftool_files/` in the git-ignored `vendor/exiftool/` folder, runs `-ver` and fails unless it prints `13.68`. A second run changes nothing. No third-party binary is committed (RTM-D33).
- **PKG-4** An MSI installer is a later phase after the portable zip is stable.
- **PKG-5** Releases use semantic versioning with a changelog.
- **LIC-1** Retime's own code is MIT licensed (`LICENSE`).
- **LIC-2** Slint is used under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0 (section 2). The `AboutSlint` widget is shown in an About dialog reachable from the top-level menu, and the "Made with Slint" badge image is shown on a public web page, preferably where the binaries are downloaded: the README and the release page carry the badge image (text alone does not meet it).
- **LIC-3** ExifTool is bundled unmodified as a separate executable under the Perl Artistic License or the GPL; `THIRD_PARTY_NOTICES.md` carries the notice.
- **LIC-4** The Rust crates of the pinned list in `retime.sourcecode.md` and their licenses are listed in `THIRD_PARTY_NOTICES.md` and checked before each release.

### Testing

- **TST-1** Fixtures are synthetic: tiny JPEG, PNG, HEIC, MP4, MOV, MP3 and FLAC files with known metadata, generated at test time or stored under `tests/fixtures/`. No personal media is ever used.
- **TST-2** The pattern table of DET has a `cargo test` case for every example and every rule of DET-15 and DET-16. The 121 cases of Spike S3 (`spikes/s3-patterns-time/src/bin/patterns.rs` holds them) are the source for the unit tests; all 121 pass with the `(?i-u:` table and live in `crates/retime-core/tests/detect_cases.rs`.
- **TST-3** Writers have round-trip tests: write, read back, undo, read back again.
- **TST-4** Tests cover Vietnamese file names (NFC and NFD) and a path longer than 260 characters (PLT-5), for standard file calls and for ExifTool with an argument file.
- **TST-5** The HEIC row of the capability matrix is also checked on a file produced by a real encoder, because the spike fixture is a minimal container.

## Constraints

- Windows only; Rust stable, MSVC target; Slint 1.19.1 (pinned exactly); bundled ExifTool 13.68.
- Crate versions are pinned in `Cargo.toml`; the list is in `retime.sourcecode.md`.
- No telemetry, no network at run time.

## Target

A portable zip that a phone owner can unpack, point at a folder of mismatched files, review a full table and apply, with an undo, and that a script can drive through the same engine.

## Out of scope for version 1

- Renaming files, reading dates from file contents other than metadata, editing GPS or other tags, non-Windows platforms, day-month-year or 12-hour name layouts, an installer (later phase).
