# Retime

Put the date from the file name back into the file.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light-whitebg.svg)](https://slint.dev)

Retime is a Windows app that reads the capture date written in the name of a photo, video or audio file (`IMG_20250105_220723.jpg`, `VID20250105215316.mp4`, `Screenshot_20250629-020900.png`) and writes it into the file's embedded metadata and, if you want, the Windows file times. Review everything in a table first, apply in one click, undo any run.

![The Retime window with a scanned folder](docs/screenshots/02-preview.png)

## The problem

Google Photos, OneDrive and iCloud sort media by the date stored inside the file. Files that came through a chat app, a screenshot tool, a transfer or an export often lost that date or never had one, so they pile up at the day you uploaded them. The true time is usually still in the file name. Retime turns the name into metadata, in bulk, with a preview and a way back.

## Features

- Detects the date in 17 built-in name patterns (camera, Android, WhatsApp, Telegram, screenshots, DJI, epoch-style exports) and in your own regular expressions, with a live test.
- Reads the date already stored in each file and preselects only files where it is missing or bogus; a valid, different date is flagged and left alone.
- Shows every file in a sortable, filterable table (50 000 rows tested) with every candidate pattern and the reason for the choice.
- Writes the right fields per format with the right writer: ExifTool for images, an in-place patch for MP4/MOV, tag writers for audio. Videos are never rewritten.
- Time zone aware: the name time is read in the zone you choose (default: system) and daylight-saving gaps and folds are flagged.
- Safe: temporary copy, verified, then swapped in; an undo journal for every run; dry run; optional `_original` copies.
- Same engine in a window (`retime.exe`) and in a terminal (`retime-cli.exe`, with `--json` and exit codes for scripts).
- English UI, Unicode and very long paths supported, no network access.

## Supported formats

| Format | What Retime writes |
|---|---|
| JPEG, TIFF, WebP, HEIC, HEIF, AVIF | EXIF dates and time zone offset |
| PNG | EXIF dates, offset and the PNG creation time chunk |
| GIF | XMP dates (GIF has no EXIF) |
| MP4, M4V, MOV, 3GP | Movie, track and media creation and modification times; the `Keys` creation date when the file already has it |
| M4A | `(c)day` tag plus the movie header times |
| MP3, FLAC, OGG, WAV | ID3 `TDRC`, Vorbis `DATE`, RIFF INFO `ICRD` |
| BMP, MKV, AVI, WEBM, MPG, MPEG, AAC | File times only (these formats have no usable writer) |

<details>
<summary>How names are matched</summary>

Patterns are token-bounded: a date never starts or ends inside a longer run of digits. When several patterns match, the longest matched text wins (`IMG20250105220012.jpg` is read by the `IMG` pattern, not as a bare 14-digit number). Impossible dates (`2025-02-30`) and years outside 1970 to next year are rejected with a reason. Names with only a date (`IMG-20250105-WA0001.jpg`) get the label `date only`. Names with no date in them (`GOPR0001.JPG`) are not detectable and are listed as such. `retime-cli patterns` lists all patterns with examples.

</details>

## Download and run

Download `Retime-<version>-win-x64.zip` from the Releases page, check it against the `.sha256` file, unpack it anywhere and keep the folder together. Windows 10 or 11, 64-bit. Nothing to install; ExifTool 13.68 is bundled in the `exiftool` folder.

### Window

1. Start `retime.exe`. Choose a folder (button, drag and drop or a pasted path).
2. Pick the time zone and options. Review the table: use *Mismatched only*, open a row to see every candidate.
3. Press **Apply N files** and confirm. Watch the progress, read the result, export a CSV if you like.
4. Changed your mind? **Undo last run** restores the files of that run.

![Confirmation before writing](docs/screenshots/03-confirm.png)

<details>
<summary>More pictures</summary>

![Result screen](docs/screenshots/07-result.png)
![Progress](docs/screenshots/06-progress.png)
![Custom patterns](docs/screenshots/04-patterns.png)
![About](docs/screenshots/05-about.png)

</details>

### Command line

```
retime-cli plan D:\Photos -r --tz Asia/Ho_Chi_Minh        # preview, writes nothing
retime-cli apply D:\Photos -r --dry-run                   # what would be written
retime-cli apply D:\Photos -r --yes --csv result.csv      # write, with a journal
retime-cli undo --list                                    # earlier runs
retime-cli undo 20261215T101530Z-0a1b                     # restore one run
retime-cli test-name IMG_20250105_220723.jpg              # try a name
```

Exit codes: 0 success, 1 some files failed, 2 invalid arguments, 3 ExifTool missing, 4 cancelled. `apply` asks first (default No) unless `--yes` is given. The JSON documents and every flag are described in `docs/baseline/retime/retime.useguide.md`.

## Safety

- Nothing is written until you press Apply (CLI: confirm, or `--yes`). Dry run writes nothing, not even a journal.
- Each file is written to a temporary copy, read back and compared, then swapped in. A failed write leaves the original byte-identical.
- Every run is journaled under `%LOCALAPPDATA%\Retime\journal`. Undo restores the old values and refuses a file you changed after the run. A run cut short by a crash is rolled back at the next start.
- `_original` copies are optional and off by default.

## Build from source

Needs Windows, Rust 1.100.1 (pinned by `rust-toolchain.toml`) with the MSVC toolchain and the Windows SDK.

```
scripts\fetch-exiftool.ps1     # ExifTool 13.68 into vendor/, hash checked
scripts\check.ps1              # fmt, clippy (warnings denied), tests
cargo build --release          # target\release\retime.exe and retime-cli.exe
scripts\package.ps1            # dist\Retime-<version>-win-x64.zip and its SHA-256
```

The project notes (requirements, decisions, roadmap) are in `docs/baseline/retime/`; measurements behind the design are in `docs/spikes/`.

## License and attribution

Retime is released under the MIT License (`LICENSE`).

The window is built with [Slint](https://slint.dev), used under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0. Made with Slint (see the badge above and the About dialog).

Image metadata is written with [ExifTool](https://exiftool.org) 13.68 by Phil Harvey, bundled unmodified as a separate program (Perl Artistic License or GPL). All other components are listed in `THIRD_PARTY_NOTICES.md`.
