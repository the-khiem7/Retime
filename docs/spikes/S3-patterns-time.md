# Spike S3: pattern set, time zones and file times

Status: done. Prototype: `spikes/s3-patterns-time/`. Raw outputs: `spikes/s3-patterns-time/results/`.

## 1. Questions

- Does the 17-pattern table of DET (token bounds, specificity, strict validation, date-only class) give the expected result on every example of DET-15 and DET-16 and on realistic and hostile names? Which regex fixes are needed?
- RTM-Q1: `jiff` or `chrono` (with `chrono-tz`) for zones, offsets and the Windows system zone.
- RTM-Q2: rule for local times that are skipped or repeated at DST changes.
- RTM-Q3: accepted year range.
- RTM-Q4: hidden and system files.
- RTM-Q8: tolerance for "metadata equals name date".
- TZ-3: how QuickTime dates must be written (the `QuickTimeUTC` question).
- WRT-6, WRT-7, PLT-5: file time behaviour on NTFS (precision, read-only files, long paths, Vietnamese names, order of operations).

## 2. Setup

| Item | Value |
|---|---|
| OS | Windows 11 Pro 23H2, build 10.0.22631 |
| CPU | x86_64, 8 cores / 16 threads |
| RAM | 23.2 GiB |
| Disk | NVMe SSD, volumes C, D, E all NTFS (no FAT32 or exFAT volume available, see section 5.7) |
| System time zone | Windows id `SE Asia Standard Time`, UTC+07:00, no DST |
| Toolchain | rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1, stable MSVC, release profile (opt-level 3, LTO) |
| Crates (pinned with `=`) | `regex` 1.13.2, `jiff` 1.1.1, `chrono` 0.4.46, `chrono-tz` 0.10.4, `iana-time-zone` 0.1.65, `windows-sys` 0.101.0 |
| ExifTool | 13.68 Windows 64-bit zip (SHA-256 of the downloaded archive `5A8826D52ECBF52147AD97326B00B35E00168B83FA068931F11BE3984295B7BF`) |
| Date of the run | 2026-12-15 (the accepted maximum year is therefore 2027) |

The prototype is a standalone cargo project (own `Cargo.toml`, empty `[workspace]`). Binaries: `patterns`, `tz_jiff`, `tz_chrono`, `filetimes`, `mkmp4`. Scripts: `scripts/exiftool-quicktime.ps1`, `scripts/exiftool-paths.ps1`. Fixtures are generated into `fixtures/` (git-ignored): `mkmp4` writes a 337-byte synthetic MP4 or MOV, `filetimes` writes empty or one-byte files. No personal media was used. The ExifTool archive is downloaded by hand into `fixtures/tools/` and is also git-ignored.

## 3. Method

1. `patterns`: the 17 bodies are expanded exactly as DET gives them and compiled as `(?:^|[^0-9])(?P<span>BODY)(?:$|[^0-9])`. Detection collects every match of every pattern (stepping through the stem one character past each match start, because the boundary character is consumed by the regex), parses each with strict validation, then applies DET-4. 121 cases are run: 37 examples taken from the pack (21 table examples, 13 DET-15, 3 DET-16) and 84 extra names (camera and phone vendors, messengers, screenshots, epoch names, extra digits, Vietnamese diacritics, copy suffixes, false-positive traps, formats outside the 17 patterns). Each case has an expected result and an expected winner written before the run. A proposed table (see 4.1) is run on the same cases.
2. `tz_jiff` and `tz_chrono` run the same 17 naive local times (Asia/Ho_Chi_Minh, Asia/Bangkok, Europe/Berlin, America/New_York, Australia/Lord_Howe) and 9 epoch instants through each library, plus a 1,000,000-conversion timing loop. System zone reading is checked with the real Windows zone and, for jiff, with the `TZ` environment variable.
3. `filetimes` creates files under `fixtures/ft` and exercises `File::set_times` with `FileTimesExt::set_created`, reads the times back with `fs::metadata`, and repeats on a read-only file, a 407-character path (plain and `\\?\`), Vietnamese names (NFC and NFD), hidden and system files, and a set of writes that follow the time change.
4. `exiftool-quicktime.ps1` writes `CreateDate`, `ModifyDate`, `TrackCreateDate`, `TrackModifyDate`, `MediaCreateDate`, `MediaModifyDate` with ExifTool 13.68 into a synthetic MP4 and MOV, with and without `-api QuickTimeUTC=1`, with naive, offset and `Z` input values, under the system zone and under `TZ=UTC0`. `mkmp4 read` then reads the raw mvhd, tkhd and mdhd seconds back, so the result does not depend on ExifTool's own reader.

## 4. Results

### 4.1 Pattern table

Summary of the run (`results/patterns.md`):

| Measure | Value |
|---|---|
| Cases | 121 (37 from the pack, 84 extra) |
| Matches expectation, table as written in DET | 120 of 121 |
| Matches expectation, proposed table | 121 of 121 |
| Distinct pattern bodies | 17 of 17 |
| Candidate spans that touch an ASCII digit (boundary violations) | 0 |
| Detection cost (single thread, 242,000 detections of the 121 names) | 9.55 us per name, so 100,000 files take about 1 second |
| Random 14-digit strings accepted as a date, years 1970 to 2027 | 351 of 20,000,000 (0.00176 %) |

Every example of the pattern table, DET-15 and DET-16 gives the expected value and winner, including the three specificity cases.

The one failing case is a Unicode case-folding leak. `(?i:...)` in the `regex` crate folds with Unicode rules, so U+017F (LATIN SMALL LETTER LONG S) satisfies the `s` of `Screenshot`:

```
ſcreenshot 2025-06-29 020900.png  ->  2025-06-29 02:09:00 via screenshot-space   (expected NoPattern)
```

The same leak is possible for U+212A (Kelvin sign) against a `k`; no literal word in the table contains a `k`, but `s` appears in `Screenshot`, `WhatsApp`, `Snapchat`. The impact is tiny, yet DET states ASCII-only matching.

**Proposed fix F1** (all 17 patterns): write every case-insensitive literal group with Unicode folding switched off. Replace each `(?i:` with `(?i-u:`. Example: `(?i-u:Screenshot) ` instead of `(?i:Screenshot) `. The prototype applies this in `table(true)`; it changes the result of the one case above and of no other case.

Other findings that change no regex but should be written into the pack:

- **F2, tie-break by position.** DET-4 breaks ties by table order only. Two matches of the same pattern with equal span length (for example `20250105_220723_to_20250106_080000.jpg`) need a second tie-break: the earlier position in the stem wins. The prototype uses (table order, start offset).
- **F3, failure reason.** DET-6 does not say which reason applies when candidates fail for different reasons. Prototype rule: the reason of the failed candidate with the longest span. Calendar checks run before the range check, so `21000229_120000.jpg` (2100 is not a leap year) is `InvalidDate`, and `99991231235959.jpg` (valid calendar, year out of range) is `OutOfRange`. Year `0000` is `InvalidDate`; year 1969 is `OutOfRange`.
- **F4, 12-hour WhatsApp names.** `WhatsApp Image 2025-09-08 at 4.29.32 PM.jpeg` is not `NoPattern` as DET-10 implies. Pattern 9 needs two-digit hours, so it fails, and `whatsapp-image-date` (pattern 17) matches the date part. The result is `date only 2025-09-08`, which is a safe outcome (noon, or the metadata time when the day matches, DET-13). DET-10 should say so.
- **F5, bare 13-digit false positives.** `1234567890123.jpg` (an EAN-like or order number) is accepted as the instant 2009-02-13 23:31:30 UTC by `epoch-ms-bare`, because it falls inside the accepted epoch range. It cannot be separated from a real millisecond name. The protection is SEL-1 (a valid, different metadata date keeps the row unselected) and the pattern column in the table. No regex change proposed.
- **F6, stepping.** A single `captures_iter` misses a second token that shares its boundary character with the first match. DET-1 should state that detection searches again from one character after the start of each match. Without it the two dates of `20250105_220723_20250106_080000` collapse to one candidate.
- **F7, copy and edit suffixes.** `(1)`, ` (1)`, `-edited`, `~2`, `_HDR`, `.NIGHT` (Pixel), `_Chrome`, and a doubled extension (`.jpg.jpg`) are all absorbed by the token bounds. No change needed.

Formats that no pattern of the 17 detects (`WIN_20250105_22_07_23_Pro.jpg`, macOS `Screenshot 2025-06-29 at 14.30.05.png`, `signal-2025-01-05-22-07-23-123.jpg`, `2025-01-05 22-07-23.mkv`, `05-01-2025_22.07.23.jpg`, and the Vietnamese Windows screenshot name `Ảnh chụp màn hình 2025-06-29 020900.png`) return `NoPattern`, as specified. Optional additions, not built or tested in this spike: a `WIN_` pattern `(?i-u:WIN_)YMo D_H_Mi_S`, a `signal-` pattern, and `Ảnh chụp màn hình ` as a second prefix of pattern 6. Because custom patterns exist (DET-9), these can be left to users.

Full result table. Columns: expected result, got result, winner, all candidates as `pattern:matched text:outcome`, and a match flag. `proposed` lines below the table show the effect of F1.

| # | group | name | expected | got | winner | candidates | ok |
|---|---|---|---|---|---|---|---|
| 1 | table | `IMG20250105220012.jpg` | 2025-01-05 22:00:12 | 2025-01-05 22:00:12 | prefixed-compact | prefixed-compact:`IMG20250105220012`:ok; compact-14:`20250105220012`:ok | yes |
| 2 | table | `VID20231226211714.mp4` | 2023-12-26 21:17:14 | 2023-12-26 21:17:14 | prefixed-compact | prefixed-compact:`VID20231226211714`:ok; compact-14:`20231226211714`:ok | yes |
| 3 | table | `VID_20220130_220908.mp4` | 2022-01-30 22:09:08 | 2022-01-30 22:09:08 | prefixed-underscore | prefixed-underscore:`VID_20220130_220908`:ok; compact-underscore:`20220130_220908`:ok | yes |
| 4 | table | `PXL_20250105_220723456.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723456`:ok | yes |
| 5 | table | `20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 6 | table | `20250105_220723(1).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 7 | table | `20250105220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-14 | compact-14:`20250105220723`:ok | yes |
| 8 | table | `2025-01-05_22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05_22.07.23`:ok | yes |
| 9 | table | `Screenshot 2025-06-29 020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`Screenshot 2025-06-29 020900`:ok | yes |
| 10 | table | `Screenshot 2025-06-29 020900 (1).png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`Screenshot 2025-06-29 020900`:ok | yes |
| 11 | table | `Screenshot_2025-06-29-02-09-00-123_com.app.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-dashed | screenshot-dashed:`Screenshot_2025-06-29-02-09-00-123`:ok | yes |
| 12 | table | `Screenshot_20250629-020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-compact | compact-underscore:`20250629-020900`:ok; screenshot-compact:`Screenshot_20250629-020900`:ok | yes |
| 13 | table | `WhatsApp Image 2025-09-08 at 16.29.32_d68e1dd3.jpeg` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`WhatsApp Image 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 14 | table | `retouch_2025092312491695.jpg` | 2025-09-23 12:49:16 | 2025-09-23 12:49:16 | retouch | retouch:`retouch_2025092312491695`:ok | yes |
| 15 | table | `photo_2025-01-05_22-07-23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | telegram | telegram:`photo_2025-01-05_22-07-23`:ok | yes |
| 16 | table | `DJI_20250105220723_0001_D.JPG` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dji | compact-14:`20250105220723`:ok; dji:`DJI_20250105220723_0001_D`:ok | yes |
| 17 | table | `mmexport1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`mmexport1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 18 | table | `Snapchat-1736114843.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-s-prefixed | epoch-s-prefixed:`Snapchat-1736114843`:ok | yes |
| 19 | table | `IMG_1736114843000_999.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-bare | epoch-ms-bare:`1736114843000`:ok | yes |
| 20 | table | `IMG-20250105-WA0001.jpg` | date-only 2025-01-05 | date-only 2025-01-05 | whatsapp-classic | whatsapp-classic:`IMG-20250105-WA0001`:ok | yes |
| 21 | table | `WhatsApp Image 2025-09-08.jpeg` | date-only 2025-09-08 | date-only 2025-09-08 | whatsapp-image-date | whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 22 | DET-15 | `PXL_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 23 | DET-15 | `IMG20250923080339.heic` | 2025-09-23 08:03:39 | 2025-09-23 08:03:39 | prefixed-compact | prefixed-compact:`IMG20250923080339`:ok; compact-14:`20250923080339`:ok | yes |
| 24 | DET-15 | `VID20250105215316.mp4` | 2025-01-05 21:53:16 | 2025-01-05 21:53:16 | prefixed-compact | prefixed-compact:`VID20250105215316`:ok; compact-14:`20250105215316`:ok | yes |
| 25 | DET-15 | `VID20250922170304.mp4` | 2025-09-22 17:03:04 | 2025-09-22 17:03:04 | prefixed-compact | prefixed-compact:`VID20250922170304`:ok; compact-14:`20250922170304`:ok | yes |
| 26 | DET-15 | `2025-02-30_10.00.00.jpg` | InvalidDate | InvalidDate | - | dashed-dot:`2025-02-30_10.00.00`:InvalidDate | yes |
| 27 | DET-15 | `20251301_000000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20251301_000000`:InvalidDate | yes |
| 28 | DET-15 | `20250229_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250229_120000`:InvalidDate | yes |
| 29 | DET-15 | `20240229_120000.jpg` | 2024-02-29 12:00:00 | 2024-02-29 12:00:00 | compact-underscore | compact-underscore:`20240229_120000`:ok | yes |
| 30 | DET-15 | `20250105_226000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250105_226000`:InvalidDate | yes |
| 31 | DET-15 | `00000105_220723.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`00000105_220723`:InvalidDate | yes |
| 32 | DET-15 | `2025010522.jpg` | NoPattern | NoPattern | - | - | yes |
| 33 | DET-15 | `holiday.jpg` | NoPattern | NoPattern | - | - | yes |
| 34 | DET-15 | `12345678901234567.jpg` | NoPattern | NoPattern | - | - | yes |
| 35 | DET-16 | `Screenshot_20250629-020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-compact | compact-underscore:`20250629-020900`:ok; screenshot-compact:`Screenshot_20250629-020900`:ok | yes |
| 36 | DET-16 | `IMG20250105220012.jpg` | 2025-01-05 22:00:12 | 2025-01-05 22:00:12 | prefixed-compact | prefixed-compact:`IMG20250105220012`:ok; compact-14:`20250105220012`:ok | yes |
| 37 | DET-16 | `WhatsApp Image 2025-09-08 at 16.29.32.jpeg` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`WhatsApp Image 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 38 | camera | `IMG_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 39 | camera | `img_20250105_220723.JPG` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`img_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 40 | camera | `IMG_20250105_220723 (1).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 41 | camera | `IMG_20250105_220723-edited.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 42 | camera | `IMG_20250105_220723~2.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 43 | camera | `IMG_20250105_220723_123.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 44 | camera | `MVIMG_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 45 | camera | `PXL_20250105_220723456.NIGHT.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723456`:ok | yes |
| 46 | camera | `PXL_20250105_220723456~2.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`PXL_20250105_220723456`:ok | yes |
| 47 | camera | `VID_20250105_220723.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`VID_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 48 | camera | `20250105_220723_HDR.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 49 | camera | `20250105_220723-edited.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 50 | camera | `20250105_220723~2.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 51 | camera | `20250105-220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105-220723`:ok | yes |
| 52 | camera | `20250105_220723.jpg.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 53 | camera | `IMG_20250105220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-14 | compact-14:`20250105220723`:ok | yes |
| 54 | camera | `VID-20250105220723.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-14 | compact-14:`20250105220723`:ok | yes |
| 55 | camera | `2025-01-05 22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05 22.07.23`:ok | yes |
| 56 | camera | `2025_01_05_22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025_01_05_22.07.23`:ok | yes |
| 57 | camera | `2025-01-05_22.07.23 (1).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05_22.07.23`:ok | yes |
| 58 | camera | `DJI_20250105220723_0001_D.MP4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dji | compact-14:`20250105220723`:ok; dji:`DJI_20250105220723_0001_D`:ok | yes |
| 59 | camera | `DJI_20250105220723_0001.JPG` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dji | compact-14:`20250105220723`:ok; dji:`DJI_20250105220723_0001`:ok | yes |
| 60 | camera | `Zalo_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 61 | camera | `20250105_220723_to_20250106_080000.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok; compact-underscore:`20250106_080000`:ok | yes |
| 62 | camera | `a.b.20250105_220723.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 63 | camera | `20250105_220723` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 64 | camera | `20000229_120000.jpg` | 2000-02-29 12:00:00 | 2000-02-29 12:00:00 | compact-underscore | compact-underscore:`20000229_120000`:ok | yes |
| 65 | camera | `19700101_000000.jpg` | 1970-01-01 00:00:00 | 1970-01-01 00:00:00 | compact-underscore | compact-underscore:`19700101_000000`:ok | yes |
| 66 | messenger | `WhatsApp Video 2025-09-08 at 16.29.32.mp4` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`WhatsApp Video 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`WhatsApp Video 2025-09-08`:ok | yes |
| 67 | messenger | `whatsapp image 2025-09-08 at 16.29.32 (1).jpeg` | 2025-09-08 16:29:32 | 2025-09-08 16:29:32 | whatsapp-image | whatsapp-image:`whatsapp image 2025-09-08 at 16.29.32`:ok; whatsapp-image-date:`whatsapp image 2025-09-08`:ok | yes |
| 68 | messenger | `WhatsApp Image 2025-09-08 at 4.29.32 PM.jpeg` | date-only 2025-09-08 | date-only 2025-09-08 | whatsapp-image-date | whatsapp-image-date:`WhatsApp Image 2025-09-08`:ok | yes |
| 69 | messenger | `WhatsApp Video 2025-09-08.mp4` | date-only 2025-09-08 | date-only 2025-09-08 | whatsapp-image-date | whatsapp-image-date:`WhatsApp Video 2025-09-08`:ok | yes |
| 70 | messenger | `IMG-20250105-WA0001 (1).jpg` | date-only 2025-01-05 | date-only 2025-01-05 | whatsapp-classic | whatsapp-classic:`IMG-20250105-WA0001`:ok | yes |
| 71 | messenger | `VID-20250105-WA0003.mp4` | date-only 2025-01-05 | date-only 2025-01-05 | whatsapp-classic | whatsapp-classic:`VID-20250105-WA0003`:ok | yes |
| 72 | messenger | `photo_2025-01-05_22-07-23 (2).jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | telegram | telegram:`photo_2025-01-05_22-07-23`:ok | yes |
| 73 | messenger | `video_2025-01-05_22-07-23.mp4` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | telegram | telegram:`video_2025-01-05_22-07-23`:ok | yes |
| 74 | messenger | `mmexport1736114843000.mp4` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`mmexport1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 75 | messenger | `FB_IMG_1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`FB_IMG_1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 76 | messenger | `wx_camera_1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`wx_camera_1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 77 | messenger | `Snapchat-1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-prefixed | epoch-ms-prefixed:`Snapchat-1736114843000`:ok; epoch-ms-bare:`1736114843000`:ok | yes |
| 78 | messenger | `FB_IMG_1736114843.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-s-prefixed | epoch-s-prefixed:`FB_IMG_1736114843`:ok | yes |
| 79 | messenger | `1736114843000.jpg` | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch 1736114843 = 2025-01-05 22:07:23Z | epoch-ms-bare | epoch-ms-bare:`1736114843000`:ok | yes |
| 80 | messenger | `Screenshot_2025-06-29-02-09-00.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-dashed | screenshot-dashed:`Screenshot_2025-06-29-02-09-00`:ok | yes |
| 81 | messenger | `screenshot 2025-06-29 020900.png` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`screenshot 2025-06-29 020900`:ok | yes |
| 82 | messenger | `Screenshot_20250629-020900_Chrome.jpg` | 2025-06-29 02:09:00 | 2025-06-29 02:09:00 | screenshot-compact | compact-underscore:`20250629-020900`:ok; screenshot-compact:`Screenshot_20250629-020900`:ok | yes |
| 83 | unicode | `Ảnh 20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 84 | unicode | `Hà Nội 2025-01-05_22.07.23.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | dashed-dot | dashed-dot:`2025-01-05_22.07.23`:ok | yes |
| 85 | unicode | `Kỷ niệm Đà Lạt IMG_20250105_220723.jpg` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | prefixed-underscore | prefixed-underscore:`IMG_20250105_220723`:ok; compact-underscore:`20250105_220723`:ok | yes |
| 86 | unicode | `Chụp màn hình_20250105_220723.png` | 2025-01-05 22:07:23 | 2025-01-05 22:07:23 | compact-underscore | compact-underscore:`20250105_220723`:ok | yes |
| 87 | unicode | `Ảnh chụp màn hình 2025-06-29 020900.png` | NoPattern | NoPattern | - | - | yes |
| 88 | unicode | `IMG_２０２５０１０５_２２０７２３.jpg` | NoPattern | NoPattern | - | - | yes |
| 89 | unicode | `IMG_٢٠٢٥٠١٠٥_٢٢٠٧٢٣.jpg` | NoPattern | NoPattern | - | - | yes |
| 90 | trap | `IMG_20991231_235959.jpg` | OutOfRange | OutOfRange | - | prefixed-underscore:`IMG_20991231_235959`:OutOfRange; compact-underscore:`20991231_235959`:OutOfRange | yes |
| 91 | trap | `IMG_19691231_235959.jpg` | OutOfRange | OutOfRange | - | prefixed-underscore:`IMG_19691231_235959`:OutOfRange; compact-underscore:`19691231_235959`:OutOfRange | yes |
| 92 | trap | `20250230_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250230_120000`:InvalidDate | yes |
| 93 | trap | `20250431_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250431_120000`:InvalidDate | yes |
| 94 | trap | `20250105_240000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250105_240000`:InvalidDate | yes |
| 95 | trap | `20250105_220760.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`20250105_220760`:InvalidDate | yes |
| 96 | trap | `21000229_120000.jpg` | InvalidDate | InvalidDate | - | compact-underscore:`21000229_120000`:InvalidDate | yes |
| 97 | trap | `mmexport0999999999999.jpg` | OutOfRange | OutOfRange | - | epoch-ms-prefixed:`mmexport0999999999999`:OutOfRange; epoch-ms-bare:`0999999999999`:OutOfRange | yes |
| 98 | trap | `mmexport9999999999999.jpg` | OutOfRange | OutOfRange | - | epoch-ms-prefixed:`mmexport9999999999999`:OutOfRange; epoch-ms-bare:`9999999999999`:OutOfRange | yes |
| 99 | trap | `0912345678.jpg` | NoPattern | NoPattern | - | - | yes |
| 100 | trap | `1736114843.jpg` | NoPattern | NoPattern | - | - | yes |
| 101 | trap | `84912345678901.jpg` | InvalidDate | InvalidDate | - | compact-14:`84912345678901`:InvalidDate | yes |
| 102 | trap | `99991231235959.jpg` | OutOfRange | OutOfRange | - | compact-14:`99991231235959`:OutOfRange | yes |
| 103 | trap | `1234567890123.jpg` | epoch 1234567890 = 2009-02-13 23:31:30Z | epoch 1234567890 = 2009-02-13 23:31:30Z | epoch-ms-bare | epoch-ms-bare:`1234567890123`:ok | yes |
| 104 | trap | `8934567890123.jpg` | OutOfRange | OutOfRange | - | epoch-ms-bare:`8934567890123`:OutOfRange | yes |
| 105 | trap | `ſcreenshot 2025-06-29 020900.png` | NoPattern | 2025-06-29 02:09:00 | screenshot-space | screenshot-space:`ſcreenshot 2025-06-29 020900`:ok | **NO** |
| 106 | trap | `12345678901234.jpg` | InvalidDate | InvalidDate | - | compact-14:`12345678901234`:InvalidDate | yes |
| 107 | trap | `123456789012345.jpg` | NoPattern | NoPattern | - | - | yes |
| 108 | trap | `received_1234567890123456.jpeg` | NoPattern | NoPattern | - | - | yes |
| 109 | trap | `IMG_2025010522072300.jpg` | NoPattern | NoPattern | - | - | yes |
| 110 | trap | `IMG20250105220012123.jpg` | NoPattern | NoPattern | - | - | yes |
| 111 | trap | `IMG_20250105_2207231234.jpg` | NoPattern | NoPattern | - | - | yes |
| 112 | trap | `20250105_220723123.jpg` | NoPattern | NoPattern | - | - | yes |
| 113 | trap | `BURST20250105220723123_COVER.jpg` | NoPattern | NoPattern | - | - | yes |
| 114 | trap | `GOPR0001.JPG` | NoPattern | NoPattern | - | - | yes |
| 115 | trap | `GX010001.MP4` | NoPattern | NoPattern | - | - | yes |
| 116 | trap | `holiday 2025.jpg` | NoPattern | NoPattern | - | - | yes |
| 117 | gap | `WIN_20250105_22_07_23_Pro.jpg` | NoPattern | NoPattern | - | - | yes |
| 118 | gap | `Screenshot 2025-06-29 at 14.30.05.png` | NoPattern | NoPattern | - | - | yes |
| 119 | gap | `signal-2025-01-05-22-07-23-123.jpg` | NoPattern | NoPattern | - | - | yes |
| 120 | gap | `2025-01-05 22-07-23.mkv` | NoPattern | NoPattern | - | - | yes |
| 121 | gap | `05-01-2025_22.07.23.jpg` | NoPattern | NoPattern | - | - | yes |

```
mismatches: 1 of 121
proposed table differs: `ſcreenshot 2025-06-29 020900.png`: 2025-06-29 02:09:00 [screenshot-space] -> NoPattern [-]
proposed table: 1 cases differ from the table as written; 0 mismatches against expectations
boundary violations: 0
throughput: 242000 detections in 2311.2 ms = 9.55 us per name (sink 270000)
distinct bodies: 17 of 17
random 14-digit strings: 20000000 trials; valid calendar and clock (any year 1..9999): 50792 (0.2540%)
random 14-digit strings accepted with year range 1970..=cur+1: 351 (0.00176%)
random 14-digit strings accepted with year range 1990..=cur+1: 224 (0.00112%)
random 14-digit strings accepted with year range 2000..=cur+1: 154 (0.00077%)
```

### 4.2 Time libraries

Reading the Windows system zone:

| Check | jiff 1.1.1 | chrono 0.4.46 + iana-time-zone 0.1.65 |
|---|---|---|
| System zone (Windows id `SE Asia Standard Time`) | `Asia/Bangkok` through `TimeZone::try_system()` (native `GetDynamicTimeZoneInformation` plus the CLDR Windows-to-IANA map) | `Asia/Saigon` through `iana_time_zone::get_timezone()` |
| Offset now | +07:00 | +07:00 (`Local::now()`) |
| `TZ` environment override | honoured: `Europe/Berlin` gives +01:00, `America/New_York` gives -05:00; an invalid value returns an error with a clear message | not tested |
| Extra crates for the whole feature | 5 (14 crates in the tree of the prototype binary) | 21 (30 crates) |
| Release exe size of the time-only binary, tzdb bundled | 840,704 bytes | 1,474,048 bytes |
| Naive local to UTC, 1,000,000 conversions, Europe/Berlin | 42 ns each | 48 ns each (71 ns in the first run) |

Both libraries gave identical UTC instants, offsets and wall times on all 26 rows (17 naive local times, 9 epoch instants). Differences are only in how a gap is reported. jiff output (`results/tz-jiff.md`; `kind` is jiff's own classification):

### system zone
- try_system(): iana_name = Some("Asia/Bangkok")
- offset now = +07:00
- TZ env = None
### naive local name time to UTC and offset
| zone | case | kind | compatible (UTC) | offset | wall after | earlier (UTC) | later (UTC) |
|---|---|---|---|---|---|---|---|
| Asia/Ho_Chi_Minh | hcm winter name 2025 | Unambiguous { offset: 07:00:00 } | 2025-01-05T15:07:23Z | +07:00 | 2025-01-05 22:07:23 | 2025-01-05T15:07:23Z | 2025-01-05T15:07:23Z |
| Asia/Ho_Chi_Minh | hcm summer name 2025 | Unambiguous { offset: 07:00:00 } | 2025-07-01T05:00:00Z | +07:00 | 2025-07-01 12:00:00 | 2025-07-01T05:00:00Z | 2025-07-01T05:00:00Z |
| Asia/Ho_Chi_Minh | hcm historic 1970-06-01 | Unambiguous { offset: 08:00:00 } | 1970-06-01T04:00:00Z | +08:00 | 1970-06-01 12:00:00 | 1970-06-01T04:00:00Z | 1970-06-01T04:00:00Z |
| Asia/Bangkok | bangkok historic 1970-06-01 | Unambiguous { offset: 07:00:00 } | 1970-06-01T05:00:00Z | +07:00 | 1970-06-01 12:00:00 | 1970-06-01T05:00:00Z | 1970-06-01T05:00:00Z |
| Europe/Berlin | ber winter | Unambiguous { offset: 01:00:00 } | 2025-01-05T21:07:23Z | +01:00 | 2025-01-05 22:07:23 | 2025-01-05T21:07:23Z | 2025-01-05T21:07:23Z |
| Europe/Berlin | ber summer | Unambiguous { offset: 02:00:00 } | 2025-07-01T10:00:00Z | +02:00 | 2025-07-01 12:00:00 | 2025-07-01T10:00:00Z | 2025-07-01T10:00:00Z |
| Europe/Berlin | ber gap 02:00 (first skipped second) | Gap { before: 01:00:00, after: 02:00:00 } | 2025-03-30T01:00:00Z | +02:00 | 2025-03-30 03:00:00 | 2025-03-30T00:00:00Z | 2025-03-30T01:00:00Z |
| Europe/Berlin | ber gap 02:30 | Gap { before: 01:00:00, after: 02:00:00 } | 2025-03-30T01:30:00Z | +02:00 | 2025-03-30 03:30:00 | 2025-03-30T00:30:00Z | 2025-03-30T01:30:00Z |
| Europe/Berlin | ber gap end 03:00 (valid) | Unambiguous { offset: 02:00:00 } | 2025-03-30T01:00:00Z | +02:00 | 2025-03-30 03:00:00 | 2025-03-30T01:00:00Z | 2025-03-30T01:00:00Z |
| Europe/Berlin | ber fold 02:00 (first repeated second) | Fold { before: 02:00:00, after: 01:00:00 } | 2025-10-26T00:00:00Z | +02:00 | 2025-10-26 02:00:00 | 2025-10-26T00:00:00Z | 2025-10-26T01:00:00Z |
| Europe/Berlin | ber fold 02:30 | Fold { before: 02:00:00, after: 01:00:00 } | 2025-10-26T00:30:00Z | +02:00 | 2025-10-26 02:30:00 | 2025-10-26T00:30:00Z | 2025-10-26T01:30:00Z |
| Europe/Berlin | ber fold end 03:00 (valid) | Unambiguous { offset: 01:00:00 } | 2025-10-26T02:00:00Z | +01:00 | 2025-10-26 03:00:00 | 2025-10-26T02:00:00Z | 2025-10-26T02:00:00Z |
| America/New_York | ny winter | Unambiguous { offset: -05:00:00 } | 2025-01-06T03:07:23Z | -05:00 | 2025-01-05 22:07:23 | 2025-01-06T03:07:23Z | 2025-01-06T03:07:23Z |
| America/New_York | ny gap 02:30 | Gap { before: -05:00:00, after: -04:00:00 } | 2025-03-09T07:30:00Z | -04:00 | 2025-03-09 03:30:00 | 2025-03-09T06:30:00Z | 2025-03-09T07:30:00Z |
| America/New_York | ny fold 01:30 | Fold { before: -04:00:00, after: -05:00:00 } | 2025-11-02T05:30:00Z | -04:00 | 2025-11-02 01:30:00 | 2025-11-02T05:30:00Z | 2025-11-02T06:30:00Z |
| Australia/Lord_Howe | lord-howe gap 02:15 (30 min gap) | Gap { before: 10:30:00, after: 11:00:00 } | 2025-10-04T15:45:00Z | +11:00 | 2025-10-05 02:45:00 | 2025-10-04T15:15:00Z | 2025-10-04T15:45:00Z |
| Australia/Lord_Howe | lord-howe fold 01:45 (30 min fold) | Fold { before: 11:00:00, after: 10:30:00 } | 2025-04-05T14:45:00Z | +11:00 | 2025-04-06 01:45:00 | 2025-04-05T14:45:00Z | 2025-04-05T15:15:00Z |
### epoch to local
| zone | epoch | local | offset |
|---|---|---|---|
| Asia/Ho_Chi_Minh | 1736114843 | 2025-01-06 05:07:23 | +07:00 |
| Asia/Tokyo | 1736114843 | 2025-01-06 07:07:23 | +09:00 |
| Europe/Berlin | 1736114843 | 2025-01-05 23:07:23 | +01:00 |
| America/New_York | 1736114843 | 2025-01-05 17:07:23 | -05:00 |
| Europe/Berlin | 1761438600 | 2025-10-26 02:30:00 | +02:00 |
| Europe/Berlin | 1761442200 | 2025-10-26 02:30:00 | +01:00 |
| America/New_York | 1762061400 | 2025-11-02 01:30:00 | -04:00 |
| America/New_York | 1762065000 | 2025-11-02 01:30:00 | -05:00 |
| Asia/Ho_Chi_Minh | 1000000000 | 2001-09-09 08:46:40 | +07:00 |
- throughput: 1000000 naive-to-UTC conversions (Europe/Berlin) in 42.1 ms = 42 ns each (acc 1751279093202000)

chrono output is in `results/tz-chrono.md`. For the four gap rows chrono returns `LocalResult::None`, so the prototype adds about 8 lines: probe the offset one day earlier, convert with it, and re-render in the zone. For folds chrono returns `Ambiguous(earlier, later)`, which is equivalent to jiff's `Fold` kind.

Observations:

- jiff's default disambiguation `compatible` gives exactly the RTM-Q2 recommendation: the earlier occurrence for a fold, and the instant computed with the offset in force before the gap for a skipped time, which lands on the wall time shifted forward by the gap length. Berlin `2025-03-30 02:30` becomes `03:30 +02:00` (01:30Z). Lord Howe, whose gap is 30 minutes, `2025-10-05 02:15` becomes `02:45 +11:00`. Berlin `2025-10-26 02:30` becomes 00:30Z, `+02:00`. New York `2025-11-02 01:30` becomes 05:30Z, `-04:00`.
- jiff reports the kind (`Unambiguous`, `Gap { before, after }`, `Fold { before, after }`) in the same call, which is what the row warning needs (TZ-4). With chrono the kind comes from the `LocalResult` variant.
- Epoch to local is exact in both. The two instants of the repeated Berlin hour (1761438600 and 1761442200) show `02:30:00` with offsets `+02:00` and `+01:00`, so the offset must be written (TZ-2) to keep the pair distinguishable.
- Historic offsets are applied. A name dated `1970-06-01 12:00` in `Asia/Ho_Chi_Minh` is `+08:00` (04:00Z), while `Asia/Bangkok` gives `+07:00` (05:00Z). The Windows zone `SE Asia Standard Time` maps to `Asia/Bangkok` in jiff, so system-zone users in Vietnam get the Bangkok rules. For 1975 and later there is no difference. The zone control should show the IANA name that was resolved and let the user pick `Asia/Ho_Chi_Minh` explicitly.

### 4.3 QuickTime dates and ExifTool (TZ-3)

Raw atom values (UTC wall time of the stored seconds) after writing `2025:01:05 22:07:23` in three spellings with ExifTool 13.68. System zone UTC+07:00. MP4 and MOV gave identical results in every row, and so did mvhd, tkhd and mdhd. Under `TZ=UTC0` the naive row with `QuickTimeUTC=1` stores 22:07:23 (the system zone is applied, not the zone of the name):

| Option | Input | Stored (system zone +07:00) | Stored (`TZ=UTC0`) |
|---|---|---|---|
| default | `2025:01:05 22:07:23` | 22:07:23 (verbatim) | 22:07:23 |
| default | `2025:01:05 22:07:23+07:00` | 22:07:23 (offset ignored) | 22:07:23 |
| default | `2025:01:05 22:07:23Z` | 22:07:23 | 22:07:23 |
| `QuickTimeUTC=1` | `2025:01:05 22:07:23` | 15:07:23 (converted from the system zone) | 22:07:23 |
| `QuickTimeUTC=1` | `2025:01:05 22:07:23+07:00` | 15:07:23 (offset honoured) | 15:07:23 |
| `QuickTimeUTC=1` | `2025:01:05 22:07:23Z` | 22:07:23 | 22:07:23 |

The complete 24-row table is `results/exiftool-quicktime.md`. Further facts from the same runs: writing only `CreateDate` leaves the mvhd modification time at 0 (the other five tags must be named, which the native engine of WRT-3 does itself). The package contains `exiftool(-k).exe`, which waits for ENTER when started without arguments (`-- press ENTER --`); it must be renamed to `exiftool.exe`.

ExifTool and paths (`results/exiftool-paths.md`, argument file with `-charset filename=utf8`, the exact WRT-2 form): a Vietnamese file name (`Ảnh kỷ niệm Đà Lạt 20250105.mp4`), a 412-character plain path and a 416-character `\\?\` path were all read and written (`1 image files updated`) and the raw mvhd creation read back as `2025-01-05 15:07:23` (22:07:23 at +07:00 converted with `QuickTimeUTC=1`).

### 4.4 File times on NTFS

Raw output is `results/filetimes.md`.

**Precision.** `File::set_times` with `FileTimesExt::set_created` sets created, modified and accessed together. Inputs with nanoseconds read back at 100 ns resolution (the `SystemTime` of Windows is already 100 ns granular), difference 0 ns. Whole-second inputs read back exactly for all three times, so TZ-6 (no fractional seconds) holds.

**Range.** All of the following were set and read back exactly: 1970-01-01, 1969-12-31 23:59:59, 1904-01-01 00:00:00, 1601-01-01 00:00:01, 2106-02-07 06:28:16, 3000-01-01. Only `1601-01-01 00:00:00` (FILETIME 0) is refused by the standard library with `cannot set file timestamp to 0`.

**Read-only file.**

| Operation | Result |
|---|---|
| Open with write access, then `set_times` | fails, `Access is denied. (os error 5)` |
| Open with access mode `FILE_WRITE_ATTRIBUTES` (0x100) only, then `set_times` | works, read-only attribute stays set |
| Append data to the same file | fails, `Access is denied. (os error 5)` |

So no attribute clearing is needed for file times; open with `OpenOptionsExt::access_mode(0x100)`. This also worked on hidden+read-only files, where a normal write open failed with error 5.

**Vietnamese names.** `Ảnh kỷ niệm Đà Lạt 20250105.jpg` (NFC, 31 UTF-16 units) and a decomposed (NFD, 42 units) name both created, were listed by `read_dir` under the exact name, and took all three times.

**Long paths.** A 407-character path worked through plain `std::fs` calls (the standard library adds the `\\?\` prefix itself for long paths) and through an explicit `\\?\` path, for create, `set_times`, metadata, `read_dir` and `exists`. Third-party code that calls Win32 directly may not do the same; ExifTool did (4.3).

**Order of operations.** Times were first set to created 2025-01-05 22:07:23, modified 22:07:24, accessed 2025-01-06 00:00:00.

| Later operation | Created | Modified | Accessed |
|---|---|---|---|
| (a) append through another handle | kept | reset to now | reset to now |
| (b) write on the same handle after `set_times`, then close | kept | kept | kept |
| (c) write, then `set_times` on the same handle, then close | kept | kept | kept |
| (d) set and clear the read-only attribute | kept | kept | kept |
| (e) read the whole file | kept | kept | **reset to now** |
| (f) `std::fs::rename(temp, original)` over the original | reset to now | reset to now | reset to now |
| (g) `ReplaceFileW(original, temp)` | **kept** (original's) | taken from the temp file (now) | taken from the temp file (now) |
| (g) `set_times` after `ReplaceFileW` | exact | exact | exact |
| (h) record times, append data, set the recorded times again (WRT-7) | restored exactly | restored exactly | restored exactly |

Consequences: the times must be set as the very last step on the final file; any later read, including the read-back verification of SAF-1 and a later scan, moves the access time (last access updates are enabled on this machine: `DisableLastAccess = 2`, system managed); and WRT-6's statement that replacing a file resets the creation time is true for a rename but not for `ReplaceFileW`, which keeps the creation time of the replaced file. Setting all three times after the replacement is correct in both cases.

**Cost.** Open, `set_times`, close: 394 us per file (2,000 files in 787 ms; an earlier run of the same loop took 777 us per file), so 10,000 files take 4 to 8 seconds.

**Hidden and system files** (RTM-Q4):

| File | Attributes | Listed by `read_dir` | `set_times` (write open) |
|---|---|---|---|
| `IMG_20250105_220723.jpg` | ARCHIVE | yes | yes |
| `hidden_IMG_...` | HIDDEN | yes | yes |
| `system_IMG_...` | SYSTEM | yes | yes |
| `hidden_system_IMG_...` | HIDDEN SYSTEM | yes | yes |
| `hidden_readonly_IMG_...` | HIDDEN READONLY | yes | no (5), yes with `FILE_WRITE_ATTRIBUTES` |
| `._IMG_20250105_220723.jpg` (name starts with a dot) | none | yes | yes |
| `.trashed-1736114843-IMG_20250105_220723.jpg` | none | yes | yes |

`std::fs::read_dir` does not skip hidden or system entries. Enumerating `<volume>\System Volume Information` fails with `Access is denied. (os error 5)`, which is the SCN-6 case. Both dot-prefixed names above match patterns (`prefixed-underscore`), although neither carries a hidden attribute.

### 4.5 FAT32 and exFAT

Not measured. This machine has only NTFS volumes, and creating a virtual disk (`diskpart`) needs elevation, which was not available. The behaviour on FAT32 and exFAT is therefore open and moved to a Phase 3 check (section 7). From the file system specifications, not from a run here: FAT stores last-write time with 2-second resolution (exFAT 10 ms), creation time with 10 ms, access time as a date only, and years start at 1980 for FAT32; `set_times` may truncate or fail there, so the write-then-read-back check of SAF-3 must also cover file times.

## 5. Conclusion

- The pattern table as written passes all 37 pack examples and 83 of the 84 extra cases; with fix F1 it passes all 121. Boundaries, specificity and strict validation work as specified.
- `jiff` gives the same answers as `chrono` plus `chrono-tz` on every case, reads the Windows zone itself, reports gap and fold kinds directly, and needs fewer crates.
- ExifTool must not be trusted with time zones for QuickTime dates. Without `QuickTimeUTC` it stores the text verbatim whatever offset is given; with it, a naive value is converted from the system zone, not from the zone the user chose. Retime must convert itself and give ExifTool an unambiguous value.
- NTFS file times are exact to the second, work on read-only files without clearing the attribute, work on long paths and Vietnamese names, and survive everything except a later data write through a new handle, a rename-over, or a read (access time). They must be the last step.

## 6. Answers to the open questions

**RTM-Q1: use `jiff` 1.1.1** (pin it in `Cargo.toml`; its bundled time zone database means no OS zoneinfo is needed on Windows). Reasons, all measured: identical results to `chrono` on all 26 cases; the system zone, the `TZ` override and the Windows-to-IANA mapping come with the crate; gap and fold are reported by the same call that converts; 5 extra crates instead of 21 and a smaller binary; 42 ns against 48 ns per conversion (irrelevant at this scale). `chrono` remains a valid fallback and needs about 8 lines of gap handling. One implementation note: the system zone resolves to `Asia/Bangkok` on a Vietnamese machine, so show the resolved name and offset in the zone control.

**RTM-Q2: confirm the recommended rule.** A repeated local time takes the first (earlier) occurrence. A skipped local time is moved forward by the length of the gap (30 minutes in Lord Howe, 1 hour elsewhere). In jiff this is the `compatible` disambiguation. Both cases mark the row with a warning, derived from the `Fold` or `Gap` kind. The wall time written to EXIF is rendered from the resulting instant in the zone (`03:30:00` with `+02:00`), so text and `OffsetTime*` always agree. Optional later improvement, not needed for version 1: when the file already has a valid metadata instant, pick the fold occurrence that is closer to it.

**RTM-Q3: keep 1970 up to the current year plus 1.** The range is not what protects against false positives: random 14-digit ids pass the strict calendar and clock check in 0.254 % of cases, and the year bracket cuts that to 0.00176 % (1970 to 2027), 0.00112 % (from 1990) or 0.00077 % (from 2000). Narrowing the lower bound to 2000 would reject real scanned archives for a gain of about one false hit in 100,000 ids. 1970 matches the epoch patterns, the bogus-date rule (SEL-2) and the Unix epoch. The upper bound comes from the system clock, so a machine with a wrong clock changes the bound; that is acceptable and should be mentioned in the help text. The range is checked after the calendar (F3).

**RTM-Q4: include hidden and system files, flag them, and do not preselect them.** `read_dir` lists them and `set_times` works on them (also with the read-only attribute through `FILE_WRITE_ATTRIBUTES`), so nothing prevents handling them. Flag a row `hidden` when the HIDDEN or SYSTEM attribute is set or the name starts with a dot (AppleDouble `._IMG_...` companions and Android `.trashed-...` files match patterns without having the attribute). Because the user does not see these files in Explorer, they should not be written by the preselection rules of SEL-2; the user selects them explicitly (select all, select flagged). A setting "include hidden and system files" stays on by default so nothing is skipped silently (SCN-7). Protected folders such as `System Volume Information` raise error 5 and are counted as scan errors (SCN-6).

**RTM-Q8: compare as whole seconds after zone conversion, with no tolerance.** Reasons: every writer produces whole seconds (TZ-6; NTFS read-back is exact for whole-second inputs, EXIF text has 1-second resolution, QuickTime atoms and ID3 `TDRC` are whole seconds); a tolerance of 1 second or more would hide real differences between consecutive burst files (`...220723` and `...220724`). Fractional seconds in existing metadata (EXIF `SubSecTimeOriginal`) are ignored by truncating to the second, not rounding. The 1-second tolerance of SAF-1 stays as is; it compares a read-back value with the value just written, which is a different question.

**TZ-3 (fixed).** Proposed text: "QuickTime atoms and file times are UTC instants. Retime converts the local name time to a UTC instant with the chosen zone before any write (jiff, one place: DET-7). The native engine writes those seconds. Whenever ExifTool writes a QuickTime date, Retime passes `-api QuickTimeUTC=1` and a value with an explicit offset (`yyyy:MM:dd HH:mm:ss+HH:MM`), never a naive value. Measured on ExifTool 13.68: without the option the text is stored verbatim (an offset is ignored), and with it a naive value is converted from the system zone, not from the chosen zone." This closes the open point of TZ-3.

## 7. Proposed changes to requirements, roadmap and capability matrix

Requirements (`retime.introduction.md`):

- DET-1: add "Detection searches again from one character after the start of each match, so adjacent tokens that share a boundary character are all found" (F6). Add "case-insensitive literal groups are written `(?i-u:...)`" (F1).
- DET-4: add the second tie-break "earlier position in the stem" (F2).
- DET-5 and DET-6: add the order "calendar and clock first, then year range" and the rule "year 0000 is `InvalidDate`" and "the failure reason of a name with several failed candidates is the reason of the longest failed span" (F3). Replace "proposed range" by the confirmed range (RTM-Q3).
- DET-10: add that a 12-hour WhatsApp name with a date is detected as `date only` through pattern 17 (F4).
- DET-12: note that a bare 13-digit number inside the epoch range is accepted (F5) and that SEL-1 is the guard.
- TZ-3: replace by the text in section 6. TZ-4: replace "fixed rule (see the open question)" by the rule of RTM-Q2.
- SCN-7: add the hidden flag definition and the "not preselected" rule of RTM-Q4; SEL-2: add the exception for hidden rows.
- WRT-6: replace the reason by "any later write replaces the times; a rename resets all three, `ReplaceFileW` keeps only the creation time; a read moves the access time. Set the times as the last operation on the final file", and add "open with access mode `FILE_WRITE_ATTRIBUTES` so read-only files need no attribute change".
- PRV-2 or RPT: the row warning for fold and gap (TZ-4) needs a value in the report.
- PKG-1 and PKG-3: the ExifTool archive contains `exiftool(-k).exe`; the package must contain it renamed to `exiftool.exe`. The `exiftool.org` direct link for 13.68 returned 404 in this run; the working download is the SourceForge link `.../exiftool-13.68_64.zip/download` fetched with a download-tool user agent (a request with the default `Invoke-WebRequest` agent returned an HTML page; `curl -L -A Wget/1.21` returned the zip). The archive SHA-256 is in section 2.
- PLT-5: verified on NTFS for std file calls and for ExifTool with an argument file; FAT32 and exFAT not yet.

Hallucination document: close RTM-Q1, RTM-Q2, RTM-Q3, RTM-Q4 and RTM-Q8 with the answers above; add a decision entry for the QuickTime conversion rule (TZ-3). Add to Risks: "File times on FAT32 and exFAT are unverified" and "last access time is changed by any read".

Roadmap: Phase 1 gate: the year range question is closed; add the proposed-table test run (121 cases, `spikes/s3-patterns-time/src/bin/patterns.rs` is the source for the unit tests). Phase 2 gate: the time library and ambiguous-time questions are closed. Phase 3 gate: add "file times on a FAT32 or exFAT volume are written and read back, or the limit is documented", and "times are set after the last read of the file".

Capability matrix: no change. Source code layout (`retime.sourcecode.md`): the `time` module should wrap `jiff` only.

Reproduce: from `spikes/s3-patterns-time`, `cargo build --release`, run `target/release/patterns.exe`, `tz_jiff.exe`, `tz_chrono.exe`, `filetimes.exe`; for the ExifTool parts unpack the archive into `fixtures/tools/exiftool`, copy `exiftool(-k).exe` to `exiftool.exe` and run `pwsh -File scripts/exiftool-quicktime.ps1` and `scripts/exiftool-paths.ps1`.

