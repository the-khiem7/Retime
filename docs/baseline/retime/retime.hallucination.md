---
baseline_schema: "3.1.0"
pack: "retime"
document: "hallucination"
status: "draft"
updated: "2026-12-16"
code_ref: "611a603"
---

# Retime - decisions, open questions and risks

## Entry index

| ID | About | Status | Related |
|---|---|---|---|
| RTM-D1 | Product name | closed | - |
| RTM-D2 | Windows only | closed | RTM-D4 |
| RTM-D3 | English UI and docs | closed | - |
| RTM-D4 | Hybrid write engine | closed, amended by RTM-D29 | RTM-D5, RTM-D13, RTM-D25, RTM-D29 |
| RTM-D5 | ExifTool bundled, fetched by script | closed | RTM-D4, RTM-D7, RTM-D33 |
| RTM-D6 | Portable zip first, MSI later | closed | RTM-D5 |
| RTM-D7 | Licensing | closed | RTM-D5 |
| RTM-D8 | Audio in scope | closed | RTM-D4 |
| RTM-D9 | Synthetic fixtures only | closed | - |
| RTM-D10 | Backup default: journal only | closed | RTM-D4 |
| RTM-D11 | Selection rule for differing dates | closed | RTM-D12 |
| RTM-D12 | Definition of a bogus date | closed | RTM-D11 |
| RTM-D13 | QuickTime modification time equals name date | closed | RTM-D4, RTM-D29 |
| RTM-D14 | Keys creation date only when present | closed | RTM-D13, RTM-D24 |
| RTM-D15 | Pattern winner by specificity | closed | RTM-D18 |
| RTM-D16 | Widened extension list | closed | RTM-D4 |
| RTM-D17 | Version 1 feature scope | closed | - |
| RTM-D18 | Vendor patterns and epoch patterns | closed | RTM-D15 |
| RTM-D19 | Date-only precision class | closed | RTM-D11, RTM-D18 |
| RTM-D20 | Time library is jiff 1.1.1 | closed | RTM-D21, RTM-Q1 |
| RTM-D21 | Ambiguous local times at DST changes | closed | RTM-D20, RTM-Q2 |
| RTM-D22 | Accepted year range | closed | RTM-D12, RTM-Q3 |
| RTM-D23 | Hidden and system files | closed | RTM-D11, RTM-Q4 |
| RTM-D24 | Keys date string in the shape of the existing one | closed | RTM-D14, RTM-Q5 |
| RTM-D25 | ExifTool stays the image writer | closed | RTM-D4, RTM-Q6 |
| RTM-D26 | EXIF dates for images, PNG creation time chunk, no XMP | closed | RTM-D25, RTM-Q7 |
| RTM-D27 | Equality of metadata and name date | closed | RTM-D11, RTM-Q8 |
| RTM-D28 | Slint GUI stack and table scale | closed | RTM-D17, RTM-Q9 |
| RTM-D29 | QuickTime dates only by the native patch, UTC from the chosen zone | closed | RTM-D4, RTM-D13, RTM-D14 |
| RTM-D30 | Detection regex fixes and tie-break rules | closed | RTM-D15 |
| RTM-D31 | File times set last, by attribute-only handle | closed | RTM-D4 |
| RTM-D32 | Extra vendor patterns after version 1 | closed | RTM-D18 |
| RTM-D33 | ExifTool package: renamed executable, mirror fallback, pinned hash | closed | RTM-D5 |
| RTM-D34 | Read chain per format, movies read by the native scanner first | closed | RTM-D29, RTM-D24 |
| RTM-D35 | Stored metadata values, comparison and bogus checks | closed | RTM-D12, RTM-D19, RTM-D27 |
| RTM-D36 | Custom pattern contract | closed | RTM-D15, RTM-D30 |
| RTM-D37 | Scan filter, hidden and error semantics | closed | RTM-D23 |
| RTM-D38 | ExifTool session protocol and read tags | closed | RTM-D5, RTM-D33 |
| RTM-D39 | Fixtures built in pure Rust | closed, amended by RTM-D43 | RTM-D9, RTM-D43 |
| RTM-D40 | Retry of the ExifTool HEIF iloc error | closed | RTM-D25, RTM-D42 |
| RTM-D41 | Journal format, undo by values, recovery | closed | RTM-D10, RTM-D31 |
| RTM-D42 | ExifTool write command and success rule | closed | RTM-D25, RTM-D26, RTM-D38 |
| RTM-D43 | Encoder-made HEIC and AVIF fixtures | closed | RTM-D39 |
| RTM-D44 | Command line choices: names, defaults, prompt and exit codes | closed | RTM-D41, RTM-D10 |
| RTM-D45 | Retry of a file step held by another program | closed | RTM-D40, RTM-D41 |
| RTM-D46 | Window layout, data folder and test hook | closed | RTM-D28, RTM-D44 |
| RTM-D47 | Packaging: resource crate, license review rule, zip contents and verification | closed | RTM-D5, RTM-D6, RTM-D7, RTM-D33 |
| RTM-D48 | Writer chosen from the file content, not the extension | closed | RTM-D4, RTM-D25, RTM-D41 |
| RTM-D49 | First window fitted to the screen; Delta column 96 px with day-only text from 100 days | closed | RTM-D28, RTM-D46 |
## Closed decisions

Decisions RTM-D1 to RTM-D19 were taken by the project owner (tag `[user]`), in 2026-12. Decisions RTM-D20 to RTM-D33 were closed on 2026-12-15 from the spike reports and each cites its report.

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
- Related: RTM-D25 (ExifTool stays the image writer); RTM-D29 moves every QuickTime date write to the native patch and adds M4V and M4A to it.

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

### RTM-D20: Time library is jiff 1.1.1

- Decision: `jiff` 1.1.1 holds dates, zones and offsets, pinned exactly in `Cargo.toml`; the `time` module wraps `jiff` only. Closes RTM-Q1. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 6).
- Why: identical instants, offsets and wall times to `chrono` 0.4.46 with `chrono-tz` on all 26 cases; reads the Windows zone itself and honours `TZ`; reports gap and fold kinds in the same call; 5 extra crates against 21; 840,704 against 1,474,048 bytes for a time-only binary. [agent]
- Rejected: `chrono` with `chrono-tz` and `iana-time-zone` - valid but needs about 8 lines of gap handling and 16 more crates.
- Note: a Vietnamese machine resolves to `Asia/Bangkok` (Windows id `SE Asia Standard Time`); the zone control shows the resolved IANA name and offset and lets the user pick `Asia/Ho_Chi_Minh`. The two differ before 1975.

### RTM-D21: Ambiguous local times at DST changes

- Decision: a repeated local time takes the earlier occurrence; a skipped local time moves forward by the length of the gap (30 minutes at Lord Howe, 1 hour elsewhere); both mark the row with a warning derived from the `Fold` or `Gap` kind. This is the `jiff` `compatible` disambiguation. The EXIF wall text is rendered from the resulting instant in the zone, so text and `OffsetTime*` agree. Closes RTM-Q2. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 6).
- Why: confirmed on Berlin, New York and Lord Howe (`2025-03-30 02:30` becomes `03:30 +02:00`; `2025-10-26 02:30` becomes 00:30Z at `+02:00`). [agent]
- Later, not version 1: pick the fold occurrence closest to an existing valid metadata instant.

### RTM-D22: Accepted year range

- Decision: a name year is accepted from 1970 up to the current year plus 1, checked after the calendar. Closes RTM-Q3. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 6).
- Why: random 14-digit ids pass the calendar and clock in 0.254 % of cases; the range cuts that to 0.00176 %; a lower bound of 2000 gains one false hit in 100,000 ids and rejects real scanned archives; 1970 matches the epoch patterns and SEL-2. A machine with a wrong clock moves the upper bound; the help text says so. [agent]

### RTM-D23: Hidden and system files

- Decision: hidden and system files are scanned and flagged `hidden` (HIDDEN or SYSTEM attribute, or a name starting with a dot); hidden rows are not preselected by SEL-2 and are selected only by the user (select all, select flagged); a setting "include hidden and system files" is on by default. Closes RTM-Q4. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 6).
- Why: `read_dir` lists them and `set_times` works on them; dot-prefixed companions (`._IMG_...`, `.trashed-...`) match patterns without the attribute; files the user cannot see in Explorer must not be written by default. A protected folder such as `System Volume Information` fails with error 5 and is a scan error (SCN-6). [agent]

### RTM-D24: Keys date string in the shape of the existing one

- Decision: the native patch builds the new `Keys:CreationDate` string in the shape of the string already in the file (same fraction digits, same zone style `Z`, `+HHMM`, `+HH:MM`, `+HH` or none) and patches it in place; when the existing string has no recognised shape, that one string stays, the six atom fields are written and the row gets a warning. ExifTool is never used for this key. Closes RTM-Q5. Decided 2026-12-15, spike S1 (`docs/spikes/S1-write-engines.md`, Answers).
- Why: all 12 cases (24, 28 and 20 byte forms on 4 files) were patched in place with the size unchanged and identical payload; a longer string is refused with `LengthMismatch`; ExifTool adds the key to files that lack it (+144 bytes), which RTM-D14 forbids. [agent]

### RTM-D25: ExifTool stays the image writer

- Decision: ExifTool 13.68 stays the image writer in version 1 and later; no pure-Rust image writer replaces it. Closes RTM-Q6. Decided 2026-12-15, spike S1 (`docs/spikes/S1-write-engines.md`, Answers).
- Why: `little_exif` 0.6.23 (0.3 to 0.8 ms per file against 5 to 16 ms warm ExifTool) has no GIF or BMP writer; writes PNG EXIF as a non-standard `zTXt` "Raw profile" chunk that `nom-exif` and the Windows shell do not read; its TIFF output is rejected by `nom-exif` and its JPEG and TIFF output lacks required ExifIFD tags (6 and 3 validator warnings against 2); it cannot write XMP or `PNG:CreationTime`; HEIC was verified on a minimal container only; warm ExifTool handles 10 000 files in about 1 to 3 minutes. [agent]
- Revisit only if ExifTool must be dropped for a reason other than speed.

### RTM-D26: EXIF dates for images, PNG creation time chunk, no XMP

- Decision: images get EXIF dates and `OffsetTime*`; PNG also gets `PNG:CreationTime`; GIF gets XMP because it has no EXIF; no other image gets XMP. Closes RTM-Q7. Decided 2026-12-15, spike S1 (`docs/spikes/S1-write-engines.md`, Answers).
- Why: EXIF alone makes the Windows shell show "Date taken" for JPEG, TIFF, WebP, HEIC and AVIF; XMP alone shows it only for JPEG and TIFF; XMP adds about 3.3 KB per file; PNG shows a date only with the `PNG:CreationTime` chunk. [agent]
- Not measured: Google Photos, OneDrive and iCloud; revisit when one is shown to prefer XMP.

### RTM-D27: Equality of metadata and name date

- Decision: metadata equals the name date when both are the same whole second after zone conversion, with no tolerance; fractional seconds in existing metadata (`SubSecTimeOriginal`) are truncated, not rounded. The 1-second tolerance of SAF-1 stays; it compares a read-back with the value just written. Closes RTM-Q8. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 6).
- Why: every writer produces whole seconds; a tolerance of 1 second or more hides real differences between consecutive burst files (`...220723` and `...220724`). [agent]

### RTM-D28: Slint GUI stack and table scale

- Decision: Slint 1.19.1 with the `renderer-femtovg` and `renderer-software` features (winit picks; software is the fallback; no Skia); a custom `ListView` row component with a header row, not `StandardTableView`; a custom `slint::Model` over a Rust-owned `Vec<RowData>` with a `Vec<u32>` view and an inverse position map; progress coalesced to at most one `slint::invoke_from_event_loop` call every 50 ms; cancel by `AtomicBool` checked per file; folder drop through `unstable-winit-030` and `WindowEvent::DroppedFile`, with the folder picker (`rfd`) and the pasted path as the stable path; no paging. Closes RTM-Q9. Decided 2026-12-15, spike S2 (`docs/spikes/S2-slint-table.md`, Answers).
- Why: at 50 000 rows femtovg renders a scrolling frame in 1.3 to 1.8 ms of CPU on average (max 5.2 ms) at 57 to 60 fps; filters apply in about 11 ms end to end and sorts in 20 to 70 ms; 22 to 25 MB for 50 000 rows (about 450 B per row); a 50 ms feed costs under 1 ms per handler call and cancel finished within 7 ms. Skia costs +8 MB exe and +85 MB idle memory with slow first frames. The custom row holds what `StandardListViewItem` (text only) cannot: a real check box per row (SEL-4), status styling, a row detail action, a folder column. The custom model filters in 2 to 4 ms against 9 to 17 ms for the built-in `FilterModel` and needs no second copy of the rows. [agent]
- What breaks if ignored: Slint's `DropArea` receives no OS file drags, so a drop target built on it never fires; per-row posting costs one wake-up per row; the winit hook is tied to winit 0.30 and breaks on a Slint upgrade, so `slint` is pinned exactly (`=1.19.1`) and the drop check runs on each upgrade.

### RTM-D29: QuickTime dates only by the native patch, UTC from the chosen zone

- Decision: QuickTime dates (`mvhd`, `tkhd`, `mdhd` and `Keys:CreationDate`) of MP4, MOV, 3GP, M4V and M4A are written only by the native in-place patch, with the UTC instant computed by Retime from the chosen zone. ExifTool never writes QuickTime dates and is never called with `-api QuickTimeUTC`. ExifTool writes images and serves as the batch read fallback; `lofty` writes audio; file times are set last. Amends RTM-D4 (M4V and M4A join the native patch; ExifTool no longer writes video dates) and fixes the TZ-3 rule. Decided 2026-12-15, spikes S1 (`docs/spikes/S1-write-engines.md`) and S3 (`docs/spikes/S3-patterns-time.md`, section 6).
- Why: S1 measured that `QuickTimeUTC=1` converts with the zone of the ExifTool process (22:07:23 written as 15:07:23, 22:07:23 or 03:07:23 UTC under three process zones), and S3 measured that without the option the text is stored verbatim and an offset is ignored; so neither path honours the zone the user chose. The native patch takes about 1 ms per file and writes 40 bytes on a 61.5 MB video where ExifTool copies the whole file (82 to 95 ms warm), and it keeps the layout (ExifTool moved `moov` and broke `nom-exif` reads of two files). [agent]
- Rejected: S3's proposal to call ExifTool with `-api QuickTimeUTC=1` and an explicit offset - S1's measurement shows the option still uses the process zone for naive values and rewrites whole files; S1's variant of UTC text with no option - correct atoms but a full rewrite and layout changes.
- What breaks if ignored: video dates stored in the zone of the machine running ExifTool, not the chosen one.

### RTM-D30: Detection regex fixes and tie-break rules

- Decision: case-insensitive literal groups are written `(?i-u:...)` so Unicode folding never matches (U+017F against `s`); detection searches again from one character after the start of each match so adjacent tokens sharing a boundary character are all found; ties of equal span length are broken by table order, then by the earlier position in the stem; calendar and clock are checked before the year range; year `0000` is `InvalidDate` and year 1969 is `OutOfRange`; when candidates fail for different reasons the reason of the failed candidate with the longest span is reported; a 12-hour WhatsApp name with a date is `date only` through pattern 17; a bare 13-digit number inside the epoch range is accepted and SEL-1 is its guard. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 4.1, findings F1 to F6).
- Why: 121 cases, 120 pass with the table as written and 121 with the fix; the one failure was `ſcreenshot 2025-06-29 020900.png` matching `screenshot-space`; without the stepping rule the two dates of `20250105_220723_20250106_080000` collapse to one candidate; `1234567890123.jpg` cannot be told from a real millisecond epoch name. [agent]
- What breaks if ignored: non-ASCII letters match literal words; second tokens in a name are lost.

### RTM-D31: File times set last, by an attribute-only handle

- Decision: file times (creation, last write, last access) are set as the very last operation on the final file, after the read-back verification, through a handle opened with access mode `FILE_WRITE_ATTRIBUTES` (0x100) so a read-only file needs no attribute change. Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 4.4).
- Why: a rename over the original resets all three times; `ReplaceFileW` keeps the creation time but takes the other two from the temp file; any read moves the access time; a data append through another handle resets write and access time; a normal write open fails on a read-only file with error 5. Open, `set_times` and close cost 394 us per file (10 000 files in 4 to 8 seconds); whole-second inputs read back exactly; 1601-01-01 00:00:00 is refused by the standard library. [agent]
- Not verified: FAT32 and exFAT (no such volume was available); a Phase 3 gate covers them.

### RTM-D32: Extra vendor patterns after version 1

- Decision: patterns for `WIN_20250105_22_07_23_Pro.jpg` (`(?i-u:WIN_)` Y Mo D `_` H `_` Mi `_` S), `signal-2025-01-05-22-07-23-123.jpg`, and the Vietnamese Windows screenshot prefix `Ảnh chụp màn hình ` as a second prefix of pattern 6 are a later-phase item, not version 1; these names stay `NoPattern` in version 1 and users add them as custom patterns (DET-9). Decided 2026-12-15, spike S3 (`docs/spikes/S3-patterns-time.md`, section 4.1).
- Why: suggested by S3 but neither built nor tested there; version 1 keeps the 17 tested patterns of RTM-D18. [agent]

### RTM-D33: ExifTool package, renamed executable, mirror fallback, pinned hash

- Decision: the fetch script takes `https://exiftool.org/exiftool-13.68_64.zip` first and falls back to `https://downloads.sourceforge.net/project/exiftool/exiftool-13.68_64.zip` with a download-tool user agent; verifies SHA-256 `5A8826D52ECBF52147AD97326B00B35E00168B83FA068931F11BE3984295B7BF` (11 282 226 bytes); copies `exiftool(-k).exe` to `exiftool.exe` next to `exiftool_files/` under `vendor/exiftool/`; runs `-ver` and fails unless it prints `13.68`. Decided 2026-12-15, spikes S1 (`docs/spikes/S1-write-engines.md`, Setup) and S3 (`docs/spikes/S3-patterns-time.md`, sections 2 and 4.3).
- Why: the main-site link answered 404 at the time of the spikes; the hash comes from the checksum list published at exiftool.org and matched a SourceForge download; the `-k` executable waits for a key press when started without arguments; a request with the default `Invoke-WebRequest` agent returns an HTML page. [agent]
### RTM-D34: Read chain per format, movies read by the native scanner first

- Decision: a file is read by the chain of its extension. EXIF images (jpg, jpeg, png, tiff, tif, webp, heic, heif, avif): `nom-exif`, then ExifTool. MP4, M4V, MOV, 3GP: the native atom scanner, then `nom-exif`, then ExifTool. MP3, FLAC, OGG, WAV: `lofty`, then ExifTool. M4A: `lofty`, then the native scanner, then ExifTool. GIF, BMP, AVI, MKV, WEBM, MPG, MPEG, AAC: ExifTool only. A reader that opens the file and finds no date ends the chain (the row shows a missing date); a reader that cannot open it hands the file on; a file no reader opens is `unknown` (SEL-5). Decided 2026-12-15, Phase 2 build.
- Why: `nom-exif` 3.8.0 answers 1904 for a version 1 `mvhd` with no error, so a fallback would never run; the scanner returns the raw seconds exactly and reads 2 000 MP4 files in 178 ms with no process, against 166 ms for 2 000 JPEGs through `nom-exif` and 4.2 s for 2 000 GIFs through ExifTool (2.1 ms per file); a JPEG with XMP and no EXIF is an error in `nom-exif`, so it reaches ExifTool. [agent]
- Rejected: `nom-exif` first for movies - it returns a wrong date for version 1 atoms with no error to trigger the fallback. [agent]
- Note: READ-1 already says the scanner reads the raw atom seconds; this entry fixes the order for the movie family only.

### RTM-D35: Stored metadata values, comparison and bogus checks

- Decision: a metadata date is kept as the file stores it: an instant (QuickTime atoms, texts with `Z` or an offset, EXIF text with `OffsetTimeOriginal` or `OffsetTime`), a wall clock (EXIF text with no offset, read in the chosen zone), a day (`yyyy-MM-dd`) or a year; texts are cut to whole seconds; the ExifTool text `0000:00:00 00:00:00` of a QuickTime group is the 1904 zero; a name date with a time never equals a day or year value (the row is flagged); a date-only name equals a day value on the same calendar day. The bogus checks read the stored wall clock (the UTC wall clock for an instant): year 1971 or earlier, exactly 1904-01-01 00:00:00, exactly 1970-01-01 00:00:00, or within 120 seconds (inclusive) of the file's created or modified time and more than 86 400 seconds (exclusive) from the name date. Decided 2026-12-15, Phase 2 build.
- Why: audio tags often hold a day or a year, and reading them as midnight would flag or overwrite wrongly; EXIF wall times carry no zone and RTM-D27 compares whole seconds after zone conversion; the edges are tested at 120 and 121 seconds and at 86 400 and 86 401 seconds. [agent]

### RTM-D36: Custom pattern contract

- Decision: a custom body is wrapped like a built-in one (token-bounded, `span` group); the group aliases `y M d h m s` are accepted in `(?P<n>` and `(?<n>` form; the body needs year, mon and day plus either all of hour, minute and second (date and time) or none (date only), or `epoch` alone (13 digits are milliseconds, 10 digits are seconds, other lengths are `OutOfRange`, the range of DET-12); a body that mixes epoch and date groups, misses a group or reuses the id of another pattern is an `InvalidPattern` error; custom patterns sort before the built-ins, so they win ties of equal span (DET-9); the live test runs the pattern alone on each sample name. Decided 2026-12-15, Phase 1 build.
- Why: DET-1 needs bounded patterns everywhere; a missing group would panic or guess a value; custom-first gives the higher tie-break priority of DET-9 without a priority number. [agent]

### RTM-D37: Scan filter, hidden and error semantics

- Decision: the kind filter and the extension filter combine as a union, and two empty filters list every supported file; a file is hidden when it or any folder between the root and it has the HIDDEN or SYSTEM attribute, or its own name starts with a dot; links are not followed; the root must be a folder (`NotAFolder`); an entry that cannot be listed or stat'ed becomes a `ScanError` with a kind (AccessDenied, PathTooLong, NotFound, Other) and the scan goes on; progress is reported every 256 files and the cancel flag is checked per entry (a cancelled scan returns the files found so far with `cancelled` set). Decided 2026-12-15, Phase 2 build.
- Why: SCN-4 selects by kind and by single extension, and a union lets "Image plus wav" work; a file in a hidden folder is not visible in Explorer, the reason of RTM-D23; following links could leave the chosen folder (PLT-4). [agent]

### RTM-D38: ExifTool session protocol and read tags

- Decision: ExifTool is found at `exiftool/exiftool.exe` next to the executable, else at `vendor/exiftool/exiftool.exe` in a parent folder of the executable or of the working directory, never on `PATH`. Each command sends `-charset filename=utf8`, its arguments one per line, `-echo4 RETIME_END:${status}` and `-execute`; stdout ends at `{ready}`, stderr at the marker, and the number after the marker is the command's exit status; a timeout kills the process and the session is not reused. The read command is `-j -G1 -m -DateTimeOriginal -CreateDate -OffsetTimeOriginal -OffsetTime -Error` for up to 200 paths; the date is `DateTimeOriginal`, then `CreateDate`, taken from the best group (EXIF groups, other groups, XMP, QuickTime, Composite); a GIF date comes from `XMP-xmp:CreateDate` because that is where the GIF writer stores it. Decided 2026-12-15, Phase 2 build.
- Why: 2 000 GIFs read in 4.2 s through 10 commands; Vietnamese names in NFC and NFD and a path over 260 characters were read through the argument stream; without `-Error` ExifTool prints only the requested tags, so a file it cannot parse looks like a file with no date. [agent]

### RTM-D39: Fixtures built in pure Rust

- Decision: synthetic test media are built byte by byte by the `retime-fixtures` crate (JPEG with EXIF and XMP, PNG with `eXIf` and `tEXt`, TIFF, WebP with an `EXIF` chunk, GIF with an XMP extension, BMP, MP4 family atom trees in versions 0 and 1 with `moov` first or last and an optional `Keys` item or `(c)day` item, MP3 with ID3v2.3 and v2.4, FLAC, OGG, WAV, AAC, AVI, MKV, MPEG); every file stays under 50 KB; each test works in its own `tests/fixtures/generated/scratch/<name>/` folder. Decided 2026-12-15, Phase 0 build.
- Why: tests then need only the toolchain and the fetched ExifTool, where the Spike S1 generator needed ffmpeg and x265; the output is deterministic (tested) and holds exactly the dates a test asserts. [agent]
- Limits: HEIC is not generated (the Phase 3 gate needs a file from a real encoder); the TIFF and WebP fixtures hold no image data, and `nom-exif` rejects the TIFF, so the chain reads it through ExifTool. RTM-D43 adds two committed encoder-made files for HEIC, HEIF and AVIF.

### RTM-D40: Retry of the ExifTool HEIF iloc error

- Decision: when ExifTool answers exactly `Chunk offset in iloc atom is outside media data` to a write, the same command is sent again in the same `-stay_open` session, up to 8 attempts, each on a fresh temporary file. A retried success must pass the normal read-back and verification and, for HEIC, HEIF and AVIF, every item of the original must have the same payload bytes in the written copy (the item data `iloc` points at; the EXIF item may change). The number of retries is stored in the journal end record (`retries`), in `FileOutcome::retries`, in the report row and as a row warning. Every other ExifTool error fails at once. Decided 2026-12-15, Phase 3 build.
- Why: a 64x48 HEIC made by the Windows HEIF Image Extension 1.2.70.0 through WIC (3 286 bytes; boxes `ftyp`, `meta`, `free`, `mdat`; `iinf` before `iloc`) was written by ExifTool 13.68 in 7 of 16 runs; the outcome follows Perl hash order: `PERL_HASH_SEED` 0, 1, 2 and 3 with `PERL_PERTURB_KEYS=0` gave 8 of 8 successes, seed 42 gave 8 of 8 failures, and inside one session the outcome varies per command. With the retry, 3 runs of 16 files each wrote 16 of 16 with 0 to 3 retries per file. A failed write still leaves the original byte-identical. [agent]
- Rejected: a fixed hash seed for the ExifTool process - deterministic, but another layout may fail every time under that seed; no workaround - the HEIC row would fail on files of this encoder about half the time.
- Revisit: re-test on each ExifTool upgrade (the fixture `tests/fixtures/real/photo.heic` and the test `the_encoder_made_heic_is_written_16_times_out_of_16`).

### RTM-D41: Journal format, undo by values, recovery

- Decision: a run is one file `<run-id>.jsonl` in `%LOCALAPPDATA%\Retime\journal` (the folder is an option for tests). Lines: a `run` header (format version 1, run id, start, zone, options); a `begin` line per file with the path, the engine, the operations with old and new values (ExifTool tags, the QuickTime patch with every original field value and the old `Keys` string, the audio tag type, old date, old year and whether the tag existed), the temporary and `_original` paths and the three old file times as Windows ticks, appended and flushed with `sync_data` before the file is touched; an `end` line (`done`, `failed`, `rolled_back`, with the retry count) that is not synced; an `undo` line per restored file. Undo walks a run newest first, restores the old values (images through a temporary copy with ExifTool, then verify and replace; movies in place; audio through a temporary copy with `lofty`), or copies back the `_original` file when the run made one, and sets the old file times last. A value that is neither the old nor the new one means the file changed since the run: the file is refused (`Changed`) and left as it is. `recover` rolls back every `begin` with no `end`, writes a `rolled_back` end for it and lists temporary files left behind; those are deleted only by `remove_stale_temps` after the user confirms (SAF-9). A torn last line is ignored. Decided 2026-12-15, Phase 3 build.
- Why: restoring values keeps undo cheap for large videos (no copy) and idempotent (a second undo or a recovery of an untouched file is a no-op); a lost `end` record makes the next start roll a finished file back, which is the safe direction, so only the `begin` costs a flush. [agent]
- Note: the window and the command line call `journal::recover` at start (Phase 4 and Phase 5).

### RTM-D42: ExifTool write command and success rule

- Decision: an image write is one command `-m -o <temp> -TAG=VALUE ... <original>` in the run's session, so ExifTool creates a new file and never opens the original for writing; tags are `EXIF:DateTimeOriginal`, `EXIF:CreateDate`, `EXIF:ModifyDate` and the three `EXIF:OffsetTime*` (PNG also `PNG:CreationTime`; GIF only `XMP-xmp:CreateDate` and `XMP-xmp:ModifyDate` with the offset in the value). Success needs exit status 0, the line `1 image files created`, and no stderr line starting with `Error`; a command that only copies the file is a failure. The old and the written tag values are read with `-j -G0 -a -m`, the written ones are compared with the intended text ignoring separators, and the copy is then read back by the product reader chain and compared with the name instant within 1 second before `ReplaceFileW` swaps it in. Decided 2026-12-15, Phase 3 build.
- Why: `-o` keeps the original untouched on every failure path; ExifTool answers exit status 0 with `1 image files copied` when nothing changed, so the status alone would count a no-op as written (SAF-3). [agent]

### RTM-D43: Encoder-made HEIC and AVIF fixtures

- Decision: `tests/fixtures/real/photo.heic` (3 286 bytes, Windows HEIF Image Extension through WIC) and `tests/fixtures/real/photo.avif` (650 bytes, libaom through ffmpeg 8.1) are committed and serve the HEIC, HEIF and AVIF rows of the round-trip tests; `scripts/make-real-fixtures.ps1` regenerates them. Amends RTM-D39 for these two files only. Decided 2026-12-15, Phase 3 build.
- Why: TST-5 needs a file from a real encoder; ffmpeg 8.1 has `libx265` but no HEIF muxer, and the WIC HEIF encoder produced a complete HEIF container; the files are synthetic gradients and test patterns, under the 50 KB limit. [agent]

### RTM-D44: Command line choices

- Decision: (1) the executable is `retime-cli.exe`; `retime.exe` is the window (PKG-1). (2) `--recursive` is off by default (the window has it on); `--backup` is an alias of `--keep-original`. (3) `--select default` keeps the plan's SEL preselection, `all-detected` selects every selectable row, `mismatched` selects every selectable row whose metadata date differs from the name date (flagged rows included, matching rows excluded). (4) `apply` asks `Write N files? [y/N]` only on a terminal; only `y` or `yes` writes; No ends with exit code 4 and the text `Cancelled, nothing written.`; no terminal and no `--yes` or `--dry-run` is exit code 2 with a message naming both flags; `--dry-run` asks nothing. (5) Recovery of an interrupted run at the start of a real `apply`: `--recover` rolls back without asking, `--no-recover` skips, otherwise a terminal is asked (default No) and a non-terminal gets a note on stderr and no roll back; stale temporary files are deleted only after a Yes or `--yes`. (6) Exit code 1 is only for failed files (apply, undo) and run-time failures; scan errors are listed and give 0; a failure that ends a command before it starts is classified by error (usage 2, ExifTool 3, cancelled 4). (7) `--json` prints one document per command with a `schema` number (documented in `retime.useguide.md`); `run_id` is null for a dry run. (8) Ctrl+C and Ctrl+Break set the cancel flag through `SetConsoleCtrlHandler` in one `unsafe` module; the run ends after the file in hand. (9) The environment variable `RETIME_ASSUME_INTERACTIVE` makes a piped stdin count as a terminal, so tests can drive the prompt. Decided 2026-12-15, Phase 5 build.
- Why: a headless tool that writes should reach no further than asked (non-recursive) and never write on a default of Yes; exit code 4 for No lets a script that pipes an answer tell that nothing was written (CLI-3); the roll back of a recovery changes files, so it needs consent like an apply does (SAF-4, SAF-9); `windows-sys` is already a dependency, so Ctrl+C needs no extra crate; a test cannot allocate a console input, so the prompt needs one switch to run end to end. [agent]
- Rejected: a `ctrl-c` crate (a new dependency for one handler); exit code 0 for No (a script cannot tell a skipped write from a done one); an automatic roll back at start (writes without asking).
- Note: `plan` and `apply` check ExifTool before any work (PKG-2) and exit with 3; `scan`, `patterns`, `test-name` and `undo --list` need none.

### RTM-D45: Retry of a file step held by another program

- Decision: `ReplaceFileW` and the deletion of temporary files are retried on os errors 32 (sharing violation), 33 (lock violation) and 1175 (unable to remove the file to be replaced) only, up to 10 tries with waits of 25, 50, 100, 200 ms and then 300 ms (1 875 ms in all, under a cap of about 3 s). A file still held after the last try is `Failed` with the system text and the original stays byte-identical, as before. The extra tries are kept in `FileOutcome::replace_retries`, in the journal end record (`replace_retries`) and as a row warning. Decided 2026-12-15, Phase 4 review.
- Why: indexers, sync clients and virus scanners open a new or changed file for a moment without delete sharing; on the build machine with Windows Search and OneDrive running, 2 to 6 of 29 apply tests failed per run with os error 1175, also on the unchanged Phase 3 code. After the retry 3 runs in a row passed 239 of 239 tests. [user]
- Rejected: committing with the failure recorded only as a risk (a real user's indexer meets the same error); waiting until the indexer is quiet (not reproducible on a user's machine). [user]
- Note: a handle held longer than the 1.9 s still fails the file; that stays a risk.

### RTM-D46: Window layout, data folder and test hook

- Decision: (1) The table shows check box, file name, pattern, name date, metadata date, delta, precision and status; folder and writer of PRV-1 are shown in the detail panel of the selected row, and the text filter matches the folder. (2) Logs and the journal sit in `%LOCALAPPDATA%\Retime\`, settings in `%APPDATA%\Retime\settings.json` (JOB-6); `RETIME_DATA_DIR` moves all of them into one folder for scripts and tests. (3) `retime.exe <folder>` scans that folder at start. (4) `RETIME_AUTOTEST` drives fixed flows through the same code paths as the buttons without the confirmation dialogs; while it is set the window opens off-screen and not activated, and `RETIME_SCREENSHOT` saves the window's own `take_snapshot` picture (software renderer) as PNG through the `png` crate already in the tree. (5) Start-up recovery asks first (default Later) and stale temporary files are deleted only after a second Yes (SAF-4, SAF-9). Decided 2026-12-15, Phase 4 build.
- Why: eight text columns plus the detail panel fit 1300 logical pixels without eliding the dates; scripts must not touch a real profile; a test run must not take the screen, the keyboard or the focus of the person using the machine, so no screen capture and no injected input are used. [agent]
- Rejected: screen capture with a topmost window (it took the foreground on the owner's screen); injected mouse input for the drop check (same reason). [user]
### RTM-D47: Packaging, resource crate, license review rule, zip contents and verification

- Decision: (1) The icon and version information of `retime.exe` are embedded by `winresource` 0.1.34 (build dependency of `retime-app`, `=` pinned) from `assets/retime.ico` (PNG frames of 16, 24, 32, 48, 64, 128 and 256 px made from `assets/icon.png`); the version comes from the workspace `Cargo.toml`. (2) `scripts/licenses.ps1` takes the shipped set as the normal-dependency closure of `retime-app` and `retime-cli` for `x86_64-pc-windows-msvc`, evaluates each SPDX expression (OR lower than AND) and accepts a crate when one alternative uses only permissive licenses or `LicenseRef-Slint-Royalty-free-2.0`; a crate with no such alternative is flagged `copyleft` or `unknown` and fails the check; a crate with no SPDX field and a license file holding the MIT text counts as MIT. (3) The table of `THIRD_PARTY_NOTICES.md` is generated and checked against the tree; the zip adds `THIRD_PARTY_LICENSES.txt`, the de-duplicated license files of the shipped crates. (4) The zip holds `retime.exe`, `retime-cli.exe`, `exiftool/`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, `THIRD_PARTY_LICENSES.txt` and `README.txt`, with a `.sha256` file next to it; `package.ps1` builds it and `verify-package.ps1` unpacks it into a fresh `%TEMP%` folder with no ExifTool on PATH. (5) The absence of a console window is checked by the PE subsystem value of `retime.exe` (2) and by sampling the visible console windows of the desktop during the GUI runs. Decided 2026-12-16, Phase 6 build.
- Why: `winresource` drives the Windows SDK `rc.exe` that a Rust MSVC build already needs, with one call for icon and strings; `embed-resource` would need a hand-written `.rc` file for the same result. Normal dependencies are what is linked into the two executables; build-only crates are not distributed. Slint is offered as `GPL-3.0-only OR` royalty-free `OR` commercial, so a plain "any GPL means copyleft" rule would flag 12 crates that are used under the royalty-free option (RTM-D7). Generating the table removes the drift of the hand-written list of the first notices file. A console process started from a window-subsystem program would flash a console unless it is started hidden, which is why the run samples console windows and not only the header flag. [agent]
- Rejected: `embed-resource` - needs a separate `.rc` file for the same output. [agent]
- Not covered: the verification runs on the build machine; a second clean machine is item 3 of the release checklist in the roadmap.
### RTM-D48: Writer chosen from the file content, not the extension

- Decision: the scan reads the first 64 bytes of every supported file and recognises JPEG, PNG, GIF, TIFF, BMP, WebP, WAV, AVI, FLAC, Ogg, Matroska and the ISO-BMFF brands (HEIC, AVIF, MP4, MOV, M4A). When the content belongs to another format family than the extension (`jpg`/`jpeg`, `tif`/`tiff`, `heic`/`heif`, `mp4`/`m4v`/`mov`/`3gp`, `mkv`/`webm` and `mpg`/`mpeg` count as one family), the row takes the capability of the content and keeps the name's extension as `named_ext`, and the row shows the warning "the file is a JPG named .heic; it is written as a JPG". MP3, AAC and MPEG are not guessed from their frame headers, so such files keep the extension's writer. ExifTool takes the type from the extension, so a mismatched file is written and undone through a copy that carries the content's extension; the result replaces the original, which keeps its name. Decided 2026-12-18, 0.1.3.
- Why: a phone export can keep the `.HEIC` name on a JPEG. Routed by the extension, ExifTool refused it ("Not a valid HEIC (looks more like a JPEG)") and the row failed, safely but without a date. Renaming the file would change what the user sees, so only the helper copy gets the content's extension. Frame-header guesses for MP3 and AAC are short enough to misread other data, and a wrong guess would pick a writer that damages the file. [agent]
- Rejected: renaming the file to its true extension - changes the name the user chose; refusing the file with a clearer message - leaves the date unfixed. [agent]

### RTM-D49: First window fitted to the screen; Delta column 96 px with day-only text from 100 days

- Decision: (1) After the window appears, `retime-app` reads the size of its monitor in the window's own scale factor (which follows `SLINT_SCALE_FACTOR`) and, when the preferred 1380x720 logical pixels do not fit with 24 px left and right and 80 px for the taskbar and frame, shrinks the window and its minimum size to fit (never below 320x240) and centres it; the window is centred on every start. The fit is retried every 50 ms for up to 2 s because the native window appears a moment after the event loop starts. Measured on 1920x1080: at 1.75 the window is 1896x986 pixels (fitted to 1073x537 logical), at 1.5 1902x1004 (1256x640), at 1.25 and 1.0 the preferred size. (2) The Delta column is 96 px wide and a gap of 100 days or more shows days only (`+1798d`); shorter gaps keep two units (`+99d 23h`, `-2m 05s`). Decided 2026-12-18, 0.1.3.
- Why: at 175 percent on a 1920x1080 screen the first window was 2433x1304 pixels, larger than the screen, and the Delta column cut `+1798d 10h` to `+1798d 1...`. Hours add nothing to a gap of months. The monitor's own factor differs from the drawing factor when `SLINT_SCALE_FACTOR` is set, which first made the fit a no-op. [agent]
- Rejected: a fixed smaller minimum size for every screen - narrows the table on screens that have room; a monitor work-area query through Win32 - the fixed margins give the same result without one more dependency. [agent]

## Open questions

None. RTM-Q1 to RTM-Q9 are closed by RTM-D20 to RTM-D28.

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
  - Format coverage assumed: the capability matrix, measured by Spike S1.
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
  - File times on FAT32 and exFAT are unverified: Spike S3 had only NTFS volumes, and at the Phase 3 build the machine had only NTFS volumes and no elevation, so no FAT32 or exFAT volume or VHD could be created. FAT stores last write with 2-second resolution and years from 1980, so `set_times` may round or fail; apply reads the three times back after setting them and adds the row warning `the volume stored the ... time inexactly` or `file times not set: ...`, so a rounding is reported, not hidden. Open: measure on a real FAT32 and exFAT volume.
  - The last access time moves on any read of the file, including verification and later scans; file times are set after the last read (RTM-D31).
  - HEIC is verified on a real-encoder file (WIC HEIF encoder) but not on a camera file; ExifTool 13.68 writes that file only after retries (RTM-D40: 7 of 16 single tries succeed, Perl hash order). A future ExifTool or another encoder layout may fail more often; re-test on each upgrade.
  - `nom-exif` 3.8.0 misreads version 1 `mvhd` as 1904, fails on a JPEG with XMP and no EXIF, answers `unsupported media format` for an M4V or M4A whose `moov` ExifTool moved, and has no reader for GIF, BMP, MP3, FLAC, OGG, WAV, AAC or AVI; those reads go to the ExifTool batch (READ-1).
  - The folder drop hook `unstable-winit-030` is tied to winit 0.30 and can break on a Slint upgrade; `slint` is pinned exactly and the drop check reruns on each upgrade (RTM-D28).
  - Whether Slint falls back from femtovg to the software renderer when OpenGL is missing is untested on a machine without GPU drivers; the forced software renderer (`SLINT_BACKEND=winit-software`) runs the 300-file smoke test and renders every screenshot (Phase 4 gate, manual item).
  - A folder dropped from Explorer is not checked by a person at the Phase 4 build: the drop hook is the one Spike S2 measured, and its check (`droptest.ps1`) injects mouse input, which test runs no longer do (RTM-D46). The folder picker is likewise not opened by a person.
  - A third-party handle held longer than the 1.9 s retry window still fails the file (RTM-D45); the original stays intact and the run goes on.
  - A system-zone machine in Vietnam resolves to `Asia/Bangkok`; dates before 1975 differ from `Asia/Ho_Chi_Minh` (RTM-D20).
  - `lofty` rewrites files and adds an ID3v2 chunk to WAV by default; the explicit RIFF INFO tag adds 6 bytes (WRT-5).
  - A QuickTime file with a damaged atom tree must be refused, not patched.
  - A name date that is wrong while the metadata date is right is handled only by the selection rule, not by detection.
  - Metadata read in one zone and name time in another can make many rows look "mismatched"; the zone column and tooltip must make the zone visible.
  - ExifTool is Perl-based and slow to start; `-stay_open` batches calls (WRT-2).
  - `nom-exif` 3.8.0 brings `chrono` into the dependency tree; Retime code uses `jiff` only (RTM-D20), and the licenses of both appear in `THIRD_PARTY_NOTICES.md` at Phase 6.
  - The ExifTool read costs 2.1 ms per file (2 000 GIFs in 4.2 s), so a folder of 10 000 files in GIF, BMP, AVI, MKV or other fallback formats spends about 21 s reading; the window needs the read progress and cancel (JOB-3).
  - The `nom-exif` failure on an M4V or M4A whose `moov` ExifTool moved in front of `mdat` (READ-1) was not reproduced with a hand-built file; the native scanner reads either layout. Retime never lets ExifTool write a movie (RTM-D29), so such a file comes only from other tools; the round-trip tests patch `moov`-first and `moov`-last files natively (`m4v` version 1 with `moov` last).
  - The year bound reads the system clock in UTC; a machine with a wrong clock moves it (RTM-D22).
  - Undo restores values, not copies (RTM-D41): an image or audio file whose tags another tool changed after the run is refused with `Changed` and left as it is; only the `_original` option (off by default) restores a file byte for byte.
  - Logging to `%LOCALAPPDATA%\Retime\logs\` (JOB-5) is built in the window (`retime-YYYYMMDD.log`, the DET-11 trace behind the verbose setting); the command line does not write that file yet.
  - The command line has no log file yet (JOB-5): it prints notes and failures on stderr, and the core `tracing` events (DET-11) are not collected by the binary. The progress line, the colour and the Ctrl+C handler are tested as text, flag and signal behaviour, not on an interactive console window.
  - `scripts/check.ps1` needs `-ExecutionPolicy Bypass` where the machine policy blocks scripts, and the ExifTool tests need `vendor/exiftool/exiftool.exe`, which the script fetches.

- A file whose extension does not match its content (a JPEG named `.HEIC`) was routed by the extension and failed. Resolved in 0.1.3 by RTM-D48.

- At a large display scale the window opened larger than the screen and the Delta column cut long values. Resolved in 0.1.3 by RTM-D49.

## Spikes

All three spikes are finished; their reports are the evidence for RTM-D20 to RTM-D33. The prototypes under `spikes/` stay as reference and are not workspace members.

- Spike S1, engine comparison: `docs/spikes/S1-write-engines.md`. Filled the capability matrix; answered RTM-Q5, RTM-Q6, RTM-Q7 (RTM-D24 to RTM-D26); measured the QuickTime date behavior behind RTM-D29. Its open items closed in the Phase 3 build: HEIC from a real encoder (RTM-D43) and `webm`, `mpg`, `mpeg` (ExifTool refuses to write them; file times only).
- Spike S2, Slint 1.19 table: `docs/spikes/S2-slint-table.md`. Answered RTM-Q9 (RTM-D28). Open: the folder picker was not opened interactively; software-renderer fallback without OpenGL untested. The About dialog of the product was inspected in `docs/screenshots/05-about.png` (Phase 4).
- Spike S3, pattern set, time zone and file times: `docs/spikes/S3-patterns-time.md`. Answered RTM-Q1 to RTM-Q4 and RTM-Q8 (RTM-D20 to RTM-D23, RTM-D27); produced RTM-D30 to RTM-D32. Open: FAT32 and exFAT file times.
