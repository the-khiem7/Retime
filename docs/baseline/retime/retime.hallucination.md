---
baseline_schema: "3.1.0"
pack: "retime"
document: "hallucination"
status: "draft"
updated: "2026-12-15"
code_ref: "3ce3df0"
---

# Retime - decisions, open questions and risks

## Entry index

| ID | About | Status | Related |
|---|---|---|---|
| RTM-D1 | Product name | closed | - |
| RTM-D2 | Windows only | closed | RTM-D4 |
| RTM-D3 | English UI and docs | closed | - |
| RTM-D4 | Hybrid write engine | closed | RTM-D5, RTM-D13, RTM-Q6 |
| RTM-D5 | ExifTool bundled, fetched by script | closed | RTM-D4, RTM-D7 |
| RTM-D6 | Portable zip first, MSI later | closed | RTM-D5 |
| RTM-D7 | Licensing | closed | RTM-D5 |
| RTM-D8 | Audio in scope | closed | RTM-D4 |
| RTM-D9 | Synthetic fixtures only | closed | - |
| RTM-D10 | Backup default: journal only | closed | RTM-D4 |
| RTM-D11 | Selection rule for differing dates | closed | RTM-D12 |
| RTM-D12 | Definition of a bogus date | closed | RTM-D11 |
| RTM-D13 | QuickTime modification time equals name date | closed | RTM-D4 |
| RTM-D14 | Keys creation date only when present | closed | RTM-D13, RTM-Q5 |
| RTM-D15 | Pattern winner by specificity | closed | RTM-D18 |
| RTM-D16 | Widened extension list | closed | RTM-D4 |
| RTM-D17 | Version 1 feature scope | closed | - |
| RTM-D18 | Vendor patterns and epoch patterns | closed | RTM-D15 |
| RTM-D19 | Date-only precision class | closed | RTM-D11, RTM-D18 |
| RTM-Q1 | Time library: chrono or jiff | open | RTM-Q2 |
| RTM-Q2 | Ambiguous local times at DST changes | open | RTM-Q1 |
| RTM-Q3 | Accepted year range | open | - |
| RTM-Q4 | Hidden files in scans | open | - |
| RTM-Q5 | Keys date string of different length | open | RTM-D14 |
| RTM-Q6 | Replace ExifTool by a Rust image writer | open | RTM-D4 |
| RTM-Q7 | XMP dates for images | open | RTM-Q6 |
| RTM-Q8 | Tolerance for "metadata equals name date" | open | RTM-D11 |
| RTM-Q9 | Slint table scale | open | - |

## Closed decisions

All decisions were taken by the project owner (tag `[user]`), in 2026-12.

### RTM-D1: Product name

- Decision: the product is named Retime. Decided 2026-12 [user].
- Why: short, describes the action on time metadata [user].

### RTM-D2: Windows only

- Decision: Windows is the only supported platform. Decided 2026-12 [user].
- Why: the target users and the file-time features are Windows-specific [user].
- What breaks if ignored: a cross-platform abstraction would be built and tested for no user.

### RTM-D3: English UI and docs

- Decision: UI text, CLI text and docs are English. Decided 2026-12 [user].
- Why: one language, public repository [user].

### RTM-D4: Hybrid write engine

- Decision: bundled ExifTool 13.68 writes HEIC and image formats (JPEG, PNG, TIFF, WebP, GIF); native Rust patches QuickTime dates in place (`mvhd`, `tkhd`, `mdhd`, fixed width, UTC epoch 1904) for MP4, MOV and 3GP; `lofty` writes audio date tags; file times use `std::fs::FileTimes`; ExifTool and `lofty` writes go to a temp file, are re-read and verified, then replace the original; every write is journaled for undo. Decided 2026-12 [user].
- Why: no single Rust crate covers HEIC and every image format at ExifTool's level, while rewriting a 111 MiB video to change six fixed-width fields is wasteful and risky [user].
- What breaks if ignored: whole-file rewrites of large videos, formats silently not written, no way back.
- Related: spike S1 compares a pure-Rust image writer (`little_exif`) with ExifTool to decide whether ExifTool can later be dropped (RTM-Q6).

### RTM-D5: ExifTool bundled and fetched by script

- Decision: ExifTool 13.68 is bundled next to the executable and never taken from `PATH`. A script downloads the pinned version, verifies its SHA-256 and stores it in the git-ignored `vendor/` folder. No binary is committed. Decided 2026-12 [user].
- Why: users have no ExifTool installed; a pinned, verified version makes results reproducible [user].
- What breaks if ignored: runs depend on whatever version is installed; a committed binary bloats history and hides provenance.

### RTM-D6: Portable zip first, MSI later

- Decision: version 1 is a portable zip (executables plus the `exiftool/` folder); an MSI installer is a later phase. Decided 2026-12 [user].
- Why: the zip needs no installer work and fits the bundled-tool layout [user].

### RTM-D7: Licensing

- Decision: Retime code is MIT. Slint is used under its Royalty-free Desktop, Mobile, and Web Applications License 2.0 with attribution (About dialog and README). The ExifTool Artistic License / GPL notice goes in `THIRD_PARTY_NOTICES.md`. Decided 2026-12 [user].
- Why: permissive own license; the Slint royalty-free terms need the attribution; ExifTool is bundled as a separate unmodified executable [user].
- What breaks if ignored: a distribution that misses the Slint attribution or the ExifTool notice breaks the third-party license terms.

### RTM-D8: Audio in scope

- Decision: audio extensions stay in scope next to images and videos. Decided 2026-12 [user].
- Why: chat apps and voice recorders produce dated audio names too [user].
- What breaks if ignored: audio rows would be silently listed with no writer; the capability matrix makes unsupported audio explicit (AAC is file times only).

### RTM-D9: Synthetic fixtures only

- Decision: tests use generated synthetic media; no personal file is copied into the repository. Decided 2026-12 [user].
- Why: privacy and a small repository [user].

### RTM-D10: Backup default is the journal only

- Decision: the undo journal is the only default safety net; the `_original` copy is opt-in and off. Decided 2026-12 [user].
- Why: doubling disk use for every batch is unwelcome by default; the journal plus temp-verify-replace already makes a run reversible [user].

### RTM-D11: Selection rule for differing dates

- Decision: a file whose valid metadata date differs from the name date is flagged and unselected; a file whose metadata date is missing or bogus is preselected. Decided 2026-12 [user].
- Why: a true capture date in metadata is better information than a name date and must not be overwritten by default [user].
- What breaks if ignored: good metadata dates get replaced silently when a name carries a wrong date.

### RTM-D12: Definition of a bogus date

- Decision: a metadata date is bogus when it is missing; its year is 1971 or earlier; it equals exactly 1904-01-01 or 1970-01-01 (epoch zero); or it lies within 120 seconds of the file's system created or modified time while differing from the name date by more than 1 day. Decided 2026-12 [user].
- Why: these are the stamps that copy tools, QuickTime zero and Unix zero leave behind [user].

### RTM-D13: QuickTime modification time equals the name date

- Decision: the `mvhd`, `tkhd` and `mdhd` modification times are set to the name date (UTC), together with the creation times. Decided 2026-12 [user].
- Why: leaving `mdhd` modification untouched leaves some libraries showing the old date [user].

### RTM-D14: Keys creation date only when present

- Decision: the QuickTime `Keys:CreationDate` string is written for MOV and MP4 only when the key already exists. Decided 2026-12 [user].
- Why: iPhone files read this key first; adding a key to files that never had one changes their structure [user].

### RTM-D15: Pattern winner by specificity

- Decision: patterns are token-bounded; the winner is the candidate with the longest matched text (a prefix-bound pattern beats a bare numeric one); ties go to table order; every candidate is shown in a detail view. Decided 2026-12 [user].
- Why: unbounded patterns match digits inside any longer run and cannot be told apart from prefixed ones; first-hit-wins hides better matches [user].
- What breaks if ignored: wrong pattern labels in the report, accidental matches inside ids and counters, and a failed validation on the first hit that blocks a later valid pattern.

### RTM-D16: Widened extension list

- Decision: the extension list is `jpg jpeg png heic gif bmp tiff` plus `webp tif heif avif` for images, `mp4 mov avi mkv webm 3gp mpg mpeg` plus `m4v` for video, `wav mp3 aac flac ogg` plus `m4a` for audio. Formats with no writer get file times only and show `FileTimesOnly`. Decided 2026-12 [user].
- Why: these are common phone and camera outputs; honest status beats silent no-ops [user].

### RTM-D17: Version 1 feature scope

- Decision: version 1 has a folder picker with drag and drop, recursion, type filter, a preview table with per-row selection and a "mismatched only" filter, built-in patterns (RTM-D18) plus custom patterns with live test, time zone choice (default system) with `OffsetTime` tags, dry run and undo journal, a background write with progress and cancel, a report with CSV export, and a headless CLI that shares the core. Decided 2026-12 [user].
- Why: a safe bulk tool needs preview, undo and a script path [user].

### RTM-D18: Vendor patterns and epoch patterns

- Decision: the built-in set is the 17 patterns of the introduction: prefixed and compact camera names, Screenshot forms, WhatsApp Image, retouch, Telegram, DJI, three epoch patterns (13-digit milliseconds with a known prefix, 10-digit seconds with a known prefix, bare 13-digit milliseconds) and two date-only WhatsApp forms. Camera counters (GoPro), Zalo exports and Messenger `received_<id>` files have no date in the name and are documented as not detectable. Decided 2026-12-15 [user].
- Why: these are the naming schemes with a real date in them; a pattern for a name with no date would invent data [user].
- What breaks if ignored: gaps such as a bare 14-digit name or an epoch export name stay unmatched.

### RTM-D19: Date-only precision class

- Decision: names carrying only a date are matched and labeled `date only`. If the current metadata date is on the same calendar day, its time of day is kept and the file counts as matching; otherwise the time is 12:00:00 local. Selection follows RTM-D11 and RTM-D12. Decided 2026-12-15 [user].
- Why: WhatsApp classic names are common and carry the right day; noon limits the damage of a time-zone shift to the same day [user].

## Open questions

### RTM-Q1: Time library, chrono or jiff

- Question: which crate holds dates, zones and offsets.
- Recommendation: `jiff`, because it models zones and ambiguous times directly and reads the system zone; confirm in Spike S3 and pin after `cargo search`. Fallback is `chrono` with a zone source.

### RTM-Q2: Ambiguous local times at DST changes

- Question: how to map a local time that is skipped or repeated.
- Recommendation: a repeated hour takes the first (earlier) occurrence; a skipped time moves forward by the gap; both show a warning on the row.

### RTM-Q3: Accepted year range

- Question: which years a name may carry.
- Recommendation: 1970 up to the current year plus 1 (the introduction uses this as the proposed range). QuickTime fields start at 1904 but 1970 is the practical lower bound.

### RTM-Q4: Hidden files in scans

- Question: include hidden and system files.
- Recommendation: include and flag them as hidden, so nothing is silently skipped.

### RTM-Q5: Keys date string of different length

- Question: what to do when the new `Keys:CreationDate` text is not the same length as the existing string, so an in-place patch is impossible.
- Recommendation: leave that one string unchanged, write the six atom fields, and mark the row with a warning; do not rewrite the file for it.

### RTM-Q6: Replace ExifTool by a Rust image writer

- Question: whether a pure-Rust writer such as `little_exif` can replace ExifTool for images.
- Recommendation: keep ExifTool for version 1; decide from Spike S1 results on JPEG, PNG, TIFF, WebP, GIF and HEIC fixtures (correctness, round trip, speed).

### RTM-Q7: XMP dates for images

- Question: whether images also get XMP `CreateDate` next to EXIF.
- Recommendation: EXIF only in version 1 (GIF uses XMP because it has no EXIF); revisit when a target library is shown to prefer XMP.

### RTM-Q8: Tolerance for "metadata equals name date"

- Question: how many seconds of difference still count as equal.
- Recommendation: equal to the second after zone conversion; any difference of 1 second or more is "differs".

### RTM-Q9: Slint table scale

- Question: whether Slint 1.19 handles a table of tens of thousands of rows with a background progress feed.
- Recommendation: answer by Spike S2 before building the GUI; fall back to paging if frame time exceeds 16 ms at 50 000 rows.

## Risks

- Defect classes Retime guards against, each with the requirement that handles it:
  - Unanchored patterns matching digits inside longer runs: DET-1, DET-4.
  - First regex hit blocking a later valid pattern: DET-3, DET-5.
  - Several patterns identical or shadowed, so labels lie: the 17 distinct bodies and DET-16.
  - Impossible calendar dates accepted by luck of an exception: DET-5, DET-6.
  - No match for a bare 14-digit name, date-only names, epoch names: patterns 4, 13 to 17.
  - Naive local time written into UTC atoms, no offset tags: TZ-1 to TZ-5.
  - File-times option half ignored: WRT-6, WRT-7.
  - `mdhd` modification and `Keys` date left out: WRT-3, WRT-4.
  - Whole-file rewrite, no progress, no cancel, leftover temp files: WRT-3, SAF-6, SAF-9, JOB-1, JOB-2.
  - No backup, no undo, no dry run: SAF-4, SAF-5, PRV-6.
  - Success counted without checking the tool result: SAF-3, JOB-4.
  - Format coverage assumed: the capability matrix and Spike S1.
  - The same file detected and parsed several times: DET-8.
  - Sub-second noise in times: TZ-6.
  - Silent enumeration errors and skipped hidden files: SCN-6, SCN-7.
  - Non-ASCII digits, encoding and long paths: DET (ASCII digits), PLT-5, WRT-2.
  - Overwriting a true metadata date: SEL-1, SAF-8.
  - Other date orders (day-month-year, two-digit years, 12-hour clocks): not detected by design (DET-10).
  - Destructive step accepted by default: SEL-4, CLI-2.
  - Missing license file, tests and versioning: LIC-1, TST-1 to TST-4, PKG-5.
- Technical risks:
  - ExifTool Windows package layout and console windows: run it with no console window and test the layout in the zip (PKG-2).
  - `FileTimesExt` creation-time setting must be verified on the installed toolchain (Spike S3).
  - ExifTool QuickTime date handling may need `QuickTimeUTC`; verify on fixtures (Spike S3).
  - Slint table scale and progress feed (Spike S2).
  - `lofty` rewrites files; verify tag round trips per format (Spike S1).
  - A QuickTime file with a damaged atom tree must be refused, not patched.
  - A name date that is wrong while the metadata date is right is handled only by the selection rule, not by detection.
  - Metadata read in one zone and name time in another can make many rows look "mismatched"; the zone column and tooltip must make the zone visible.
  - ExifTool is Perl-based and slow to start; `-stay_open` batches calls (WRT-2).

## Spikes

- Spike S1, engine comparison: on synthetic JPEG, PNG, TIFF, WebP, GIF, HEIC, HEIF, AVIF, MP3, FLAC, OGG, M4A, WAV fixtures compare ExifTool and `little_exif` (images) and `lofty` (audio) for write correctness, round trip, speed and file size change. Output: the filled capability matrix and the answer to RTM-Q6.
- Spike S2, Slint 1.19 table: a throw-away window with 50 000 rows, sorting, filtering, and a background worker pushing progress through `slint::invoke_from_event_loop`. Output: frame time and memory figures and the answer to RTM-Q9.
- Spike S3, pattern set, time zone and file times: run every example of DET-15 and DET-16 against the pattern table; check ExifTool QuickTime date behavior with and without `QuickTimeUTC`; set creation, write and access times with `FileTimesExt` on NTFS; test Vietnamese names and a path longer than 260 characters. Output: the fixed pattern table, TZ-3 and the answers to RTM-Q1 and RTM-Q2.
