# Spike S1: write engines

Status: finished. Prototype: `spikes/s1-engine/`. Raw results: `spikes/s1-engine/results/matrix.json` and `spikes/s1-engine/results/experiments.json`.

## Question

1. Can every format of the capability matrix be written by the engine the matrix names, with the date read back correctly and the coded data (pixels, audio and video packets) untouched? (fills the matrix)
2. RTM-Q5: what happens to `Keys:CreationDate` when the new string has a different length from the one in the file?
3. RTM-Q6: can a pure-Rust image writer (`little_exif`) replace ExifTool for images?
4. RTM-Q7: should images also get XMP dates next to EXIF?
5. How fast is ExifTool in a `-stay_open True -@ -` session, and what does the native QuickTime patch save over it?

## Setup

| Item | Value |
|---|---|
| OS | Windows 11 Pro, 10.0.22631, NTFS volumes, system zone UTC+07:00 |
| CPU, RAM | x86_64, 8 cores / 16 threads, 23.2 GiB |
| Load | Other build jobs ran on the same machine during the runs, so single timings jump by a factor of 2 or more between runs. Ranges over several runs are given where it matters. |
| Rust | 1.100.1 stable, MSVC, release build |
| Crates (pinned in `spikes/s1-engine/Cargo.toml`) | `little_exif` 0.6.23, `nom-exif` 3.8.0, `lofty` 0.26.0, `image` 0.25.10 (fixtures), `serde` 1.0.230, `serde_json` 1.0.157, `sha2` 0.10.9, `anyhow` 1.0.105 |
| ExifTool | 13.68, Windows 64-bit package, fetched by `scripts/fetch-exiftool.ps1` into `vendor/exiftool/` |
| ffmpeg | 8.1 full build (libx264, libx265, libaom, libvorbis, libmp3lame, libwebp). Used for fixture encoding and for payload hashes only. |

Source of the pinned ExifTool hash: the checksum list that exiftool.org publishes (`https://exiftool.org/checksums.txt`, line `SHA2-256(exiftool-13.68_64.zip)`), `5A8826D52ECBF52147AD97326B00B35E00168B83FA068931F11BE3984295B7BF`. A download from the SourceForge mirror gave the same hash (11 282 226 bytes). At the time of the spike `https://exiftool.org/exiftool-13.68_64.zip` answered 404 while the page links the SourceForge file, so the script tries the main site first and falls back to `https://downloads.sourceforge.net/project/exiftool/exiftool-13.68_64.zip`. The archive holds `exiftool(-k).exe` and `exiftool_files/`; the script copies the executable to `vendor/exiftool/exiftool.exe` (the `-k` variant waits for a key press when started without arguments), runs `-ver` and exits 1 unless it prints `13.68`. A second run changes nothing.

## Method

Fixtures (`s1-engine fixtures`, generated into the git-ignored `spikes/s1-engine/fixtures/`, 64x48 pixels or 1 second long, no personal media):

| Fixture | Made by |
|---|---|
| jpg, png, tiff, webp (lossless), gif, bmp | `image` crate encoders |
| lossy webp | ffmpeg libwebp |
| heic, heif | x265 still from ffmpeg, wrapped by a hand-written minimal HEIF container (`src/heif.rs`: ftyp, meta with hdlr, pitm, iloc, iinf, iprp(ispe, hvcC), mdat). It has no Exif item, no `iref`, one image item. The heif fixture is the same bytes under another extension. |
| avif | ffmpeg libaom still, `-f avif` |
| mp4, mov, m4v, 3gp, mkv, avi, mp4 with `+faststart` | ffmpeg (H.264 + AAC; avi: MPEG-4 + MP3), creation time 2001-02-03 04:05:06 UTC |
| `v1.mp4` | hand-built (`src/qt.rs`): `mvhd`, `tkhd`, `mdhd` of version 1 (64-bit times), 64-bit extended atom size on `moov` and `mdat`, `moov` last |
| `keys.mov`, `keys.mp4`, `keys-faststart.mp4` | the clips above plus `Keys:CreationDate` = `2001-02-03T04:05:06+0700`, added by ExifTool (ffmpeg does not write that key) |
| mp3 (ID3v2.4), mp3 (ID3v2.3), flac, ogg (Vorbis), m4a, wav, aac (ADTS) | ffmpeg, with `date=2001-02-03` where the format holds one |
| `large.mp4` (61 518 752 bytes), `long.mp3` (19 201 110 bytes, 20 minutes) | ffmpeg, for the cost of big files |

Target value in every test: wall clock `2025-01-05 22:07:23` at `+07:00`, which is `2025-01-05 15:07:23` UTC.

Writers:

- ExifTool: one `-stay_open True -@ -` process, one argument per stdin line, `-execute` per command. Stdout ends with `{ready}`; `-echo4 RETIME_ERR_DONE` is added to every command so the reader also knows stderr is complete. Arguments: `-charset filename=utf8 -m -overwrite_original` plus the tags. EXIF set: `DateTimeOriginal`, `CreateDate`, `ModifyDate`, `OffsetTime`, `OffsetTimeOriginal`, `OffsetTimeDigitized`. QuickTime set: `CreateDate`, `ModifyDate`, `TrackCreateDate`, `TrackModifyDate`, `MediaCreateDate`, `MediaModifyDate`. Success needs `1 image files updated` and no `Error` on stderr.
- `little_exif`: `Metadata::new_from_path` (falling back to `Metadata::new()` when the file has no EXIF, because the call returns `No EXIF data found!` / `No metadata found!` / `No EXIF item found!` on such files), six `set_tag` calls, `write_to_file`.
- Native QuickTime patch (`src/qt.rs`): walks the atom tree (32-bit sizes, size 1 = 64-bit size, size 0 = to end), refuses any atom that leaves its parent, finds `moov/mvhd`, every `moov/trak/tkhd` and every `moov/trak/mdia/mdhd`, records the original bytes, writes creation and modification as seconds since 1904 UTC at fixed width (u32 for version 0, u64 for version 1), then re-scans and restores the original bytes on a mismatch. Optional `sync_data`.
- `lofty`: `read_from_path`, set `ItemKey::RecordingDate` to `2025-01-05T22:07:23` on the primary tag (or on an explicit RIFF INFO tag), `save_to_path`.

Measured per row: write success; read-back with `nom-exif` and with ExifTool (`-j -G1 -a -s`, `QuickTimeUTC=0`) and, for QuickTime, the raw seconds read by the native scanner; file size change; payload identity; time; failure text. Payload identity is the MD5 that ffmpeg prints over the decoded frames (images) or over the copied packets of every stream (audio, video), before and after; for HEIC and AVIF it is a hash of the bytes of the image items addressed by `iloc`. ffmpeg stderr after the write is kept as decoder errors (none occurred in any success row). Timing per row: median of 5 single-file writes on fresh copies, and the mean per file of 200 writes (median of 3 rounds of 200 fresh copies). Copies are flushed to disk before timing.

Reproduce: `pwsh scripts/fetch-exiftool.ps1`, then in `spikes/s1-engine`: `cargo run --release -- fixtures` and `cargo run --release -- run`; `pwsh scripts/shell-datetaken.ps1` reads the Windows shell's "Date taken" for the files of the XMP test.

## Results

### Capability matrix (measured)

"Verified" means: write reported success, ExifTool reads back all fields with the expected values, and the payload is identical. The extra column says which other reader agreed.

| Extension | Writer | Fields written | Verified | Notes |
|---|---|---|---|---|
| jpg, jpeg | ExifTool | 3 EXIF dates + 3 OffsetTime | yes | `nom-exif` agrees. |
| tiff, tif | ExifTool | same | yes | `nom-exif` agrees. |
| png | ExifTool | same, stored in an `eXIf` chunk | yes | `nom-exif` agrees. The Windows shell shows no "Date taken" for this chunk; it shows one when `PNG:CreationTime` is written too (see RTM-Q7). |
| webp (lossless and lossy) | ExifTool | same | yes | `nom-exif` agrees. |
| heic, heif | ExifTool | same | yes (synthetic container only) | `nom-exif` agrees. No camera-made HEIC was available; see Limits. |
| avif | ExifTool | same | yes | libaom file, `nom-exif` agrees. |
| gif | ExifTool | XMP `CreateDate`, `ModifyDate`, exif `DateTimeOriginal`, photoshop `DateCreated` (EXIF is not writable) | yes | +3 502 bytes. `nom-exif` cannot read GIF; the Windows shell shows no date. |
| bmp | none | none | no writer | ExifTool: `Error: Writing of BMP files is not yet supported`; `little_exif`: `Unsupported file type: bmp`. File times only. |
| mp4, m4v, mov, 3gp | native QuickTime patch | `mvhd`, `tkhd`, `mdhd` creation and modification | yes | In place, size unchanged, 40 changed bytes in the test clips. Works with `moov` first or last, with version 0 and version 1 atoms, with 64-bit atom sizes. `Keys:CreationDate` only when present (RTM-Q5). |
| m4a | `lofty` for the `(c)day` atom, plus native patch of the 3 atoms | `ContentCreateDate`, `mvhd`, `tkhd`, `mdhd` | yes | `lofty` alone leaves the movie header dates as they were (1904 zero in the fixture). |
| mp3 | `lofty` | ID3v2.4 `TDRC`; with `use_id3v23(true)`: `TYER`, `TDAT`, `TIME` | yes | `TIME` holds `HHMM`, so seconds are lost in v2.3. |
| flac, ogg | `lofty` | Vorbis `DATE` | yes | |
| wav | `lofty`, explicit RIFF INFO tag | `ICRD` | yes | The default primary tag of a WAV is ID3v2, which adds an `id3 ` chunk (+1 072 bytes). Asking for the RIFF INFO tag adds 6 bytes. |
| aac (ADTS) | none | none | file times only | `lofty` can prepend an ID3v2 tag to ADTS (+1 064 bytes, ExifTool reads it), but the format has no tag container; not recommended. |
| mkv, avi | none | none | no writer | ExifTool: `Error: Writing of MKV files is not yet supported`, `Error: Can't currently write RIFF AVI files`. File times only. |
| webm, mpg, mpeg | none | none | not measured | Expected in the same class as mkv; no fixture was built. |

### Images: ExifTool and `little_exif`

Both writers, EXIF set (GIF: XMP set for ExifTool). Time is the median of 5 single-file writes in a warm session (ExifTool) or in process (`little_exif`), and the mean per file of 200 writes.

| Fixture | ExifTool ok / verified | size change | ms, 1 file | ms/file, 200 | `little_exif` ok / verified | size change | ms, 1 file | ms/file, 200 |
|---|---|---|---|---|---|---|---|---|
| jpg | yes / yes | +298 | 9.6 | 9.4 | yes / yes | +202 | 0.4 | 0.3 |
| png | yes / yes | +248 | 7.3 | 7.1 | yes / yes (zTXt, see below) | +172 | 0.6 | 0.8 |
| tiff | yes / yes | +210 | 7.2 | 9.9 | yes / yes | +182 | 0.5 | 0.4 |
| webp lossless | yes / yes | +270 | 7.1 | 7.1 | yes / yes | +218 | 0.8 | 0.6 |
| webp lossy | yes / yes | +270 | 6.7 | 8.2 | yes / yes | +218 | 0.6 | 0.8 |
| heic | yes / yes | +307 | 7.1 | 10.1 | yes / yes | +267 | 0.7 | 0.4 |
| heif | yes / yes | +307 | 9.4 | 12.8 | yes / yes | +267 | 0.5 | 0.3 |
| avif | yes / yes | +307 | 10.4 | 15.2 | yes / yes | +267 | 0.3 | 0.4 |
| gif | yes (XMP) / yes | +3 502 | 5.2 | 5.4 | no: `Unsupported file type: gif` | 0 | - | - |
| bmp | no: `Writing of BMP files is not yet supported` | 0 | - | - | no: `Unsupported file type: bmp` | 0 | - | - |

Payload was identical after every successful image write by either writer. Differences found in what `little_exif` writes (`exiftool -validate`, `nom-exif`):

| Format | ExifTool output | `little_exif` output |
|---|---|---|
| png | `eXIf` chunk (`IHDR,eXIf,IDAT,IEND`), validate OK, `nom-exif` reads it | `zTXt` "Raw profile type exif" chunk (`IHDR,zTXt,IDAT,IEND`), validate: `[minor] Non-standard EXIF in PNG Raw profile type exif chunk`, `nom-exif`: `no exif data found in this file`. Calling `write_to_vec` with `FileExtension::PNG { as_zTXt_chunk: false }` produced the same `zTXt` chunk. |
| tiff | `nom-exif` reads it, validate: 2 minor warnings | `nom-exif`: `malformed ifd entry ... Incomplete(Size(1120))`, validate: 3 warnings (missing ExifVersion, FlashpixVersion, ColorSpace) |
| jpg | validate: 2 warnings (ExifImageWidth, ExifImageHeight missing) | validate: 6 warnings (ExifVersion, ComponentsConfiguration, ColorSpace, width, height, ...) |
| webp, heic, avif | validate OK | validate OK |

`little_exif` also errored on JPEG, PNG, HEIC and AVIF files that hold no EXIF yet (`No EXIF data found!`, `No metadata found!`, `No EXIF item found!`) until the call was replaced by `Metadata::new()`; and `new_from_path` fails on both WebP fixtures (`Expected first chunk of WebP file to be of type 'VP8X' but instead got VP8L!`, and `... got VP8 !` for the lossy one) while writing through `Metadata::new()` succeeds and ExifTool reads the result.

### QuickTime: native patch and ExifTool

| Fixture | Writer / variant | ok / verified | size change | bytes that differ from the fixture | ms, 1 file | ms/file, 200 |
|---|---|---|---|---|---|---|
| mp4, moov last | native | yes / yes | 0 | 40 | 1.1 | 1.1 |
| mp4, moov first | native | yes / yes | 0 | 40 | 0.8 | 0.9 |
| mov | native | yes / yes | 0 | 40 | 0.9 | 0.9 |
| m4v | native | yes / yes | 0 | 40 | 0.9 | 0.8 |
| 3gp | native | yes / yes | 0 | 40 | 1.1 | 0.9 |
| m4a | native | yes / yes | 0 | 24 | 0.7 | 0.8 |
| v1.mp4 (64-bit) | native | yes / yes | 0 | 24 | 0.8 | 1.1 |
| mp4, moov last | ExifTool A (UTC text, no option) | yes / yes | 0 | 16 791 | 11.3 | 11.5 |
| mp4, moov first | ExifTool A | yes / yes | 0 | 40 | 16.1 | 15.5 |
| mov | ExifTool A | yes / yes | -8 | not equal length | 11.0 | 22.0 |
| m4v | ExifTool A | yes / yes | 0 | 16 803 | 15.3 | 23.7 |
| 3gp | ExifTool A | yes / yes | 0 | 16 684 | 9.2 | 10.8 |
| m4a | ExifTool A | yes / yes | 0 | 9 931 | 8.9 | 8.7 |
| v1.mp4 | ExifTool A | yes / yes | -8 | not equal length | 10.0 | 9.5 |

All native rows are verified by ExifTool, by `nom-exif` (except v1) and by the native re-scan, with `mvhd`, `tkhd` and `mdhd` of every track equal to 2025-01-05 15:07:23 UTC. ExifTool rewrote the files whose `moov` was last: about 16 000 of 17 000 bytes differ, and in the m4v file the layout became `ftyp, free, moov, mdat`; the packets stayed identical. On the file with `moov` first only 40 bytes changed. The mov file and `v1.mp4` shrank by 8 bytes under ExifTool (layout change, not investigated further).

Reader limits seen on the same files:

- `nom-exif` reads a version 1 `mvhd` as `1904-01-01 00:00:00` both before and after the patch (the file is correct: ExifTool and the native scanner read 2025-01-05 15:07:23 UTC).
- `nom-exif` answers `unsupported media format` for the m4v and m4a files after ExifTool moved `moov` in front of `mdat`; it reads the same files after the native patch.
- `nom-exif` has no reader for GIF, BMP, MP3, FLAC, OGG, WAV, AAC, AVI. It also failed on a JPEG that holds XMP and no EXIF (`malformed jpeg segment: Tag`).

QuickTime date semantics in ExifTool (same value `2025:01:05 22:07:23` given for all six tags, process time zone changed with the `TZ` variable, cold process):

| Variant | Process zone | Stored UTC value in `mvhd` creation |
|---|---|---|
| `-api QuickTimeUTC=1` | system (UTC+07:00) | 2025-01-05 15:07:23 |
| `-api QuickTimeUTC=1` | `UTC0` | 2025-01-05 22:07:23 |
| `-api QuickTimeUTC=1` | `EST5EDT` | 2025-01-06 03:07:23 |
| no option | any of the three | 2025-01-05 22:07:23 (the text is stored unchanged) |

With the option the conversion uses the zone of the ExifTool process, not the zone the user chose in Retime. Writing the UTC wall-clock text (`2025:01:05 15:07:23`) with no option gives the right atoms (variant A in the table above, 5 of 5 atoms). Writing the local text with no option stores the wrong instant in all tested files (0 of 5 atoms correct).

Cost on a 61 518 752-byte mp4 (moov last), 5 runs each:

| Writer | ms (min / median) | Disk written |
|---|---|---|
| native patch, no flush | 0.31 / 0.37 | 40 bytes |
| native patch with `sync_data` | 34.8 / 40.0 | 40 bytes (+ forced flush of dirty pages) |
| ExifTool, warm session | 82.3 / 95.0 | a full 61.5 MB temporary copy, then replace |
| ExifTool, one process per call (3 runs) | 557.3 / 563.8 | same |

Damaged trees (`bad-trak.mp4`: a `trak` size larger than `moov`; `truncated.mp4`: file cut inside `moov`; `not-iso.mp4`: text file named mp4): the native patch refused all three with `damaged atom '...' at <offset>: size N exceeds parent end M`, and the files were byte-identical afterwards.

### Keys:CreationDate (RTM-Q5)

The string in an Apple-style file is `2001-02-03T04:05:06+0700` (24 bytes, offset without colon). Tests on `keys.mov`, `keys.mp4`, `keys-faststart.mp4` (moov first) and `clip.mov` (no key):

| Action | Result |
|---|---|
| native, new string of the same length (`2025-01-05T22:07:23+0700`) | patched in place, 9 bytes changed, ExifTool reads `2025:01:05 22:07:23+07:00`, payload identical |
| native, new string `2025-01-05T22:07:23+07:00` (25 bytes) | refused with `LengthMismatch { old: 24, new: 25 }`, file unchanged |
| ExifTool `-Keys:CreationDate=2025:01:05 22:07:23+07:00` | stores `2025-01-05T22:07:23+0700` (24 bytes), size unchanged, payload identical |
| ExifTool `...22:07:23.123+07:00` | stores `2025-01-05T22:07:23.123+0700` (28 bytes), file +4 bytes, payload identical, also on the moov-first file (offsets fixed, no decoder errors) |
| ExifTool `2025:01:05 15:07:23Z` | stores `2025-01-05T15:07:23Z` (20 bytes), file -4 bytes, payload identical |
| ExifTool on `clip.mov` that has no key | adds the key, file +144 bytes (new `meta`, `keys`, `ilst`) |
| native with a string of the same shape as the existing one (`shape_matched_string`: same fraction digits, same zone style `Z`, `+HHMM`, `+HH:MM`, `+HH`, or none) on files holding the 24, 28 and 20 byte forms | patched in place in all 12 cases (3 forms on 4 files), size unchanged, ExifTool reads the new value (`2025:01:05 22:07:23.000+07:00` for the fraction form, which keeps the field width by writing `.000`), payload identical |

### Audio: lofty

| Fixture | Variant | ok / verified | size change | ms, 1 file | ms/file, 200 | Read back |
|---|---|---|---|---|---|---|
| mp3 (v2.4 tag) | default | yes / yes | +1 021 | 0.3 | 0.2 | `Id3v2=2025-01-05T22:07:23`, ExifTool `ID3v2_4:RecordingTime=2025:01:05 22:07:23` |
| mp3 (v2.4 tag) | `use_id3v23` | yes / yes | +1 069 | 0.3 | 0.2 | ExifTool `ID3v2_3:Year=2025`, `Date=0501`, `Time=2207` |
| mp3 (v2.3 tag) | default | yes / yes | +1 011 | 0.3 | 0.2 | tag is upgraded to ID3v2.4 (`ID3v2_4:RecordingTime`) |
| mp3 (v2.3 tag) | `use_id3v23` | yes / yes | +1 059 | 0.3 | 0.2 | stays v2.3: `TYER`, `TDAT`, `TIME` |
| flac | default | yes / yes | +9 | 1.7 | 1.7 | `Vorbis:Date=2025-01-05T22:07:23` |
| ogg | default | yes / yes | +8 163 (once) | 0.4 | 0.4 | `Vorbis:Date=2025-01-05T22:07:23` |
| m4a | default | yes / yes | +9 | 0.3 | 0.3 | `ItemList:ContentCreateDate=2025:01:05 22:07:23`; movie header dates unchanged |
| wav | default (ID3v2 chunk) | yes / yes | +1 072 | 0.4 | 0.4 | `ID3v2_4:RecordingTime` |
| wav | RIFF INFO tag | yes / yes | +6 | 0.4 | 0.3 | `ICRD`, ExifTool sees 2025 |
| aac | default (ID3v2 prefix) | yes / yes | +1 064 | 1.8 | 2.1 | ExifTool sees the ID3v2 date |

Payload identical and no decoder errors in every row. Repeating the write three times does not grow files further (mp3 8 608 to 9 629 then stable; ogg 5 256 to 13 419 then stable, pages 3 to 5). On the 20-minute mp3 (19 201 110 bytes) a write takes 5.3 to 9.2 ms and adds 1 021 bytes. ExifTool's composite date for a v2.3 tag shows `2025:05:01 22:07` for `TDAT=0501` (it reads the field as month-day, while the ID3v2.3 definition is day-month), so v2.3 dates are shown differently by different readers.

### ExifTool `-stay_open` throughput

JPEG fixture, EXIF set, `-overwrite_original`, same machine. Figures are from the run stored in `spikes/s1-engine/results/experiments.json`; a range means the spread over 6 runs of the same experiment:

| Mode | Result |
|---|---|
| process per file, 50 files | 557.4 ms per file (27.9 s total). Cold `-ver` alone: 200 to 1 313 ms over the runs. Single-write medians of 5: jpg 520.6 ms, heic 468.9 ms, mp4 453.9 ms. |
| `-stay_open`, one command per file, 200 files | 1 632 ms total, 8.2 ms per file, 123 files/s. Range over 6 runs: 8.2 to 23.9 ms per file. |
| `-stay_open`, one command with 200 file arguments | 1 460 ms, 7.3 ms per file. Range over 6 runs: 5.4 to 21.7 ms per file. |
| `-stay_open`, one command per file, 1 000 files | 11 166 ms, 90 files/s. Range over 6 runs: 58 to 150 files/s. |
| `-stay_open`, read 200 files in one `-j` command | 816 ms (4.1 ms per file); range 580 to 2 033 ms. |
| single write in a warm session (median of 5) | jpg 8.7 ms, heic 7.4 ms, mp4 12.2 ms |

A warm session is 50 to 80 times faster than a process per file here. The slow cold start comes from the Windows executable, which unpacks its Perl runtime on every start.

### XMP next to EXIF (RTM-Q7)

ExifTool, sizes in bytes, "Date taken" as shown by the Windows shell property system (`scripts/shell-datetaken.ps1`; the installed codecs decode jpg, tiff, webp, heic and avif):

| Format | EXIF only | XMP only | EXIF + XMP | Extra size of XMP | Shell shows date: EXIF only / XMP only / both |
|---|---|---|---|---|---|
| jpg | +298 | +3 263 | +3 561 | about +3.3 KB | yes / yes / yes |
| tiff | +210 | +3 242 | +3 452 | about +3.2 KB | yes / yes / yes |
| webp | +270 | +3 256 | +3 508 | about +3.2 KB | yes / no / yes |
| heic | +307 | +3 311 | +3 606 | about +3.3 KB | yes / no / yes |
| avif | +307 | +3 311 | +3 606 | about +3.3 KB | yes / no / yes |
| png | +248 | +840 | +1 088 | about +0.8 KB | no / no / no |
| gif | not writable | +3 502 | +3 502 | - | no / no / no |

For PNG the shell shows the date only when the `PNG:CreationTime` text chunk is written (`-PNG:CreationTime=2025:01:05 22:07:23`), alone or next to EXIF. JPEG, TIFF, WebP, HEIC, AVIF and GIF files grew by 3.2 to 3.5 KB with the XMP set, PNG by 0.8 KB; the reason for the difference was not investigated.

## Conclusion

- Every row of the capability matrix works with the named engine, with the exceptions listed in the matrix: GIF (XMP only), BMP, MKV and AVI (no writer), AAC (no tag container), and PNG, where an extra `PNG:CreationTime` chunk is needed for the Windows shell to show a date.
- The native QuickTime patch is correct on moov-first and moov-last files, version 0 and 1 atoms, 64-bit atom sizes, and refuses damaged trees without touching the file. It costs about 1 ms per file (with a flush of the patched bytes; 0.3 to 0.4 ms without) against 5 to 24 ms for ExifTool in a warm session, and on a 61.5 MB video it writes 40 bytes instead of copying the whole file.
- `QuickTimeUTC` ties ExifTool's result to the ExifTool process zone. Retime must convert to UTC itself and, if ExifTool ever writes a QuickTime date, pass UTC text with no option.
- `lofty` writes all audio rows and keeps the audio data identical.
- ExifTool in a warm session writes a small file in 5 to 16 ms (58 to 150 files/s over a long batch, depending on machine load).

## Answers to the open questions

### RTM-Q5: Keys date string of different length

Do not leave the string unchanged and do not rewrite the file. Build the new string in the same shape as the string already in the file (same number of fraction digits, same zone style: `Z`, `+HHMM`, `+HH:MM`, `+HH` or none) and patch it in place. All three shapes found in the tests (24, 28 and 20 bytes) were patched in place with the size unchanged. Only when the existing string has no recognised shape, leave that one string as it is, patch the six atom fields and warn on the row, as RTM-Q5 already recommends. ExifTool is not needed for this key; it would add the key to files that lack it (+144 bytes in the test), which RTM-D14 forbids.

### RTM-Q6: replace ExifTool by a Rust image writer

No, not in version 1 and not planned for a later version. `little_exif` 0.6.23 is fast (0.3 to 0.8 ms per file against 5 to 16 ms warm and about 450 to 550 ms cold for ExifTool) and wrote JPEG, TIFF, WebP, HEIC and AVIF files whose payload stayed identical. It still cannot take over because:

1. it has no GIF or BMP writer, so ExifTool stays bundled anyway for GIF XMP, for the read fallback and for formats it covers;
2. it writes PNG EXIF as a non-standard `zTXt` "Raw profile" chunk that `nom-exif` and the Windows shell do not read, while ExifTool writes the standard `eXIf` chunk;
3. its TIFF output is rejected by `nom-exif` and its JPEG and TIFF output lacks the required ExifIFD tags (6 and 3 validator warnings against 2);
4. it cannot write XMP or `PNG:CreationTime`;
5. HEIC was verified only on a minimal container, with no camera-made file;
6. warm ExifTool already handles 10 000 files in about 1 to 3 minutes, so the speed gain does not change the product.

Revisit only if ExifTool must be dropped for a reason other than speed.

### RTM-Q7: XMP dates for images

EXIF only, as recommended, plus `PNG:CreationTime` for PNG. Measured on this Windows installation, EXIF alone makes the shell show the date for JPEG, TIFF, WebP, HEIC and AVIF; XMP alone shows it only for JPEG and TIFF; XMP adds about 3.3 KB per file and leaves PNG and GIF without a visible date. GIF keeps XMP because nothing else can hold a date there. Not measured: Google Photos, OneDrive and iCloud, which cannot be tested offline; revisit when one of them is shown to prefer XMP.

## Limits of this spike

- The HEIC fixture is a minimal container made for the test (one hvc1 item, no `iref`, no grid). Camera HEIC files carry more items. The Phase 3 gate should run the HEIC row on a file produced by a real encoder tool.
- Timings were taken on a machine that was also building other projects; the matrix timings are medians, the throughput table gives ranges.
- Windows shell results depend on the installed image codecs.
- webm, mpg and mpeg were not built.

## Proposed changes

Requirements (`introduction`):

- WRT-3 and the matrix: add `m4a` to the native patch as well (the `lofty` `(c)day` write does not touch `mvhd`, `tkhd`, `mdhd`).
- WRT-4: state the shape-match rule from RTM-Q5 (same length and layout as the existing string; ExifTool is not used for this key).
- WRT-5: WAV is written through an explicit RIFF INFO `ICRD` tag (measured, +6 bytes); the default tag of a WAV in `lofty` is ID3v2 and must not be used. ID3v2.3 files keep `TYER`/`TDAT`/`TIME` only with `use_id3v23(true)`; the default upgrades the tag to v2.4, and `TIME` drops the seconds. AAC stays file times only.
- TZ-3: close it. Retime converts to UTC itself; `QuickTimeUTC` converts with the process zone and must not be used.
- READ-1: add that `nom-exif` misreads version 1 `mvhd` atoms (reports 1904), answers `unsupported media format` for moov-first M4V/M4A written by ExifTool, fails on JPEG with XMP and no EXIF, and has no GIF, BMP, MP3, FLAC, OGG, WAV, AAC or AVI reader. Those cases go to the ExifTool batch read.
- Capability matrix: `png` row gets `PNG:CreationTime` next to the EXIF tags; `m4a` row as above; `wav` row `lofty RIFF INFO ICRD` verified; `bmp`, `mkv`, `avi` confirmed as file times only; `webm`, `mpg`, `mpeg` still unmeasured.
- SAF-2: the patch itself needs no flush; flush the journal before the first write. With `sync_data` on the patch the 61.5 MB file took 35 to 73 ms against 0.3 to 0.4 ms without it.
- SAF-6: the free-space check also applies to ExifTool on large videos only if a QuickTime date is ever written by ExifTool (a full copy); native patches need none.

Roadmap:

- Phase 2 gate "Spike S1 results fill the capability matrix and close the engine-replacement question": met by this report; the Phase 3 gate gains a HEIC row from a real encoder file.
- Phase 3 `engine::exiftool`: use one stay_open session per run, one command per file with `-echo4` as the stderr end marker, and a per-command timeout.

Decisions:

- RTM-Q5, RTM-Q6, RTM-Q7 can be closed with the answers above.
