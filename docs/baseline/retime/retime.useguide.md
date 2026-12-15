---
baseline_schema: "3.1.0"
pack: "retime"
document: "useguide"
status: "draft"
updated: "2026-12-15"
code_ref: "55b2ce5"
---

# Retime - command-line usage guide

## Current truth

`retime-cli.exe` is the headless front end of Retime (CLI-1 to CLI-4). It calls the same core functions as the window: `pipeline::plan_folder`, `apply::apply_with`, `journal::undo_with` and `journal::recover_with`, `report::Report`. It is built from `crates/retime-cli` and has six commands: `scan`, `plan`, `apply`, `undo`, `patterns` and `test-name`. The executable is named `retime-cli.exe` because `retime.exe` is the window (PKG-1). This guide is the contract for scripts: flags, output, exit codes and the JSON documents. The tests in `crates/retime-cli/tests/cli.rs` assert every key listed here (`the_json_documents_have_the_documented_keys`).

## Reading order for a script author

1. Run `retime-cli plan <folder> --json` and read `rows`.
2. Run `retime-cli apply <folder> --dry-run --json` to see what a write would do.
3. Run `retime-cli apply <folder> --yes --json` to write; keep `run_id`.
4. Run `retime-cli undo <run_id> --json` to restore.

## Commands

| Command | What it does | Writes files |
|---|---|---|
| `scan <folder>` | Lists the supported files of a folder with the date found in each name. Reads no metadata and needs no ExifTool. | no |
| `plan <folder>` | Scan, detect, read the current metadata dates, apply the selection rules, show every row. | no (only `--csv`) |
| `apply <folder>` | `plan`, then the confirmation, then the write with a journal. | yes |
| `undo [run-id]` | Restores a run from its journal; the newest run when no id is given. `--list` lists the runs. | yes |
| `patterns` | Lists the 17 built-in patterns (and `--pattern` ones) with an example and its result. | no |
| `test-name <name>...` | Shows the detection result and every candidate of each name. | no |

## Flags

Global flags (every command): `--json`, `-q/--quiet`, `-v/--verbose` (quiet and verbose exclude each other), `-h/--help`, `-V/--version`.

Source flags (`scan`, `plan`, `apply`):

| Flag | Meaning |
|---|---|
| `<folder>` | Folder to scan. Quotes around a pasted path are removed (SCN-1). |
| `-r, --recursive` | Also scan sub-folders. Off by default (the window has it on) so a headless run never reaches further than asked. |
| `--types <list>` | Comma separated: `image`, `video`, `audio` or single extensions such as `jpg` (SCN-4). Kinds and extensions combine as a union; an empty list is every supported type. |
| `--tz <zone>` | IANA name (`Asia/Bangkok`) or `system` (default). The zone name that was used is in every document as `zone`. |
| `--exclude-hidden` | Leave out hidden and system files. They are listed and never preselected by default (SCN-7). |
| `--pattern <ID=REGEX>` | A custom pattern, repeatable. `ID=` is taken when the text before the first `=` is a plain identifier; otherwise the id is `custom-N`. The expression follows DET-2 and RTM-D36; custom patterns win ties over built-ins. |

Plan flags (`plan`, `apply`):

| Flag | Meaning |
|---|---|
| `--file-times` / `--no-file-times` | Set (default) or leave the file times (WRT-6, WRT-7). The last one on the line wins. |
| `--select <rule>` | `default`: the SEL rules (missing or bogus dates selected, a valid differing date flagged and not selected, hidden rows not selected). `all-detected`: every selectable row (flagged and hidden rows too). `mismatched`: every selectable row whose metadata date differs from the name date (flagged rows included; rows that already match are not). `NoMatch`, `Unchanged` and `Unsupported` rows are never selectable (SEL-3). |
| `--csv <path>` | Writes the report as CSV (RPT-2: UTF-8 with a byte order mark, CRLF, ten columns). For `apply` it holds the outcomes. The folder of the path must exist (else exit code 2). |

Apply flags: `--dry-run` (nothing is written, not even a journal, and no question is asked), `-y/--yes` (no question), `--keep-original` (alias `--backup`; copy `NAME_original.EXT` first, SAF-5), `--journal <dir>` (journal folder, default `%LOCALAPPDATA%\Retime\journal`), `--recover` and `--no-recover` (below).

Undo flags: `--journal <dir>`, `--list`, `-y/--yes` (delete temporary files an interrupted run left, SAF-9).

`patterns` and `test-name` take `--tz` (default `UTC` for `patterns`, `system` for `test-name`) and `--pattern`.

## The question before a write (CLI-2)

`apply` shows the plan summary and asks `Write N files? [y/N]` on stderr. Only `y` or `yes` (any case) writes. An empty line, any other text and the end of input mean No: the output says `Cancelled, nothing written.` and the exit code is 4. With `--yes` or `--dry-run` no question is asked. When stdin is not a terminal and neither flag is given, `apply` refuses with a message that names `--yes` and `--dry-run` and exits with code 2. When no row is selected the output says `Nothing to write: no row is selected.` and nothing is asked. Environment variable `RETIME_ASSUME_INTERACTIVE` makes a piped stdin count as a terminal; it exists for tests.

## Recovery of an interrupted run

At the start of a real `apply` the journal folder is searched for runs with unfinished files (SAF-4). `--recover` rolls them back without asking; `--no-recover` skips the check; with neither flag a terminal gets the question `N interrupted run(s) left M file(s) unfinished. Roll them back now? [y/N]`, and a non-terminal gets a note on stderr and nothing is rolled back. Temporary files an interrupted run left are listed and deleted only after a Yes, or with `--yes` (SAF-9). `undo` rolls back the unfinished files of the run it is asked to undo as part of that undo.

## Progress, colour and streams

- stdout carries the result: the text summary, or the one JSON document with `--json`.
- stderr carries notes, warnings, questions and progress. The progress line is one updating line (`\r`), shown only when stderr is a terminal and not with `--quiet`.
- Colour (status words) only when stdout is a terminal, `NO_COLOR` is not set and not with `--json`.
- Ctrl+C and Ctrl+Break set the cancel flag. A running apply finishes the file in hand, records it in the journal, reports the remaining files as `Cancelled` and exits with code 4; no file is left half written (JOB-2).
- Verbose output adds one line per file: the plan table before the question, and one `Written ... (engine)` line per file during the write.
- Quiet output is the last line only: `N files, M selected to write` for `plan`, `Updated X of Y` for `apply`.

## Exit codes (CLI-3)

| Code | Meaning |
|---|---|
| 0 | Success. A scan error (an unreadable folder) is listed and does not change the code. |
| 1 | Some files failed (apply, undo), or another run-time failure such as an unwritable CSV path. |
| 2 | Invalid arguments or path: unknown flag or command, folder that is not a folder, unknown time zone, unknown type, invalid pattern, missing run id, `apply` refused without a terminal and without `--yes` or `--dry-run`. |
| 3 | ExifTool missing or not version 13.68. `plan` and `apply` check it before any work; `scan`, `patterns`, `test-name` and `undo --list` need none. |
| 4 | Cancelled: Ctrl+C or Ctrl+Break, or No at the question. |

With `--json`, a failure that ends a command before its document prints `{"schema": 1, "error": "...", "exit_code": N}` on stdout and the same message on stderr. Argument errors found by the parser itself (an unknown flag) print the usage text on stderr and exit with 2.

## JSON documents

Every document is one pretty-printed JSON object on stdout with a numeric `schema` (now `1`; it changes when a key is removed or its meaning changes, and new keys may be added without a change) and a `command`. Dates are text `yyyy-MM-dd HH:mm:ss` in the zone of the document (TZ-6); a date-only name is `yyyy-MM-dd`. Paths are strings. `null` means not available.

### Shared pieces

`counters` (plan and apply; the counters of PRV-4 and RPT-1), all integers: `total`, `ok`, `no_match`, `no_pattern`, `invalid_date`, `out_of_range`, `unchanged`, `skipped`, `unsupported`, `failed`, `cancelled`, `written` (written, or would be in a dry run), `attempted` (rows the run tried to write; for `plan` the selected count), `scan_errors`.

`scan_errors[]`: `path`, `kind` (`AccessDenied`, `PathTooLong`, `NotFound`, `Other`), `message`.

`rows[]` of `plan` and `apply` (one per scanned file, in scan order):

| Key | Type | Meaning |
|---|---|---|
| `path` | string | Full path of the file. |
| `pattern` | string or null | Id of the winning pattern. |
| `name_date` | string or null | The date in the name in the chosen zone. |
| `precision` | string or null | `exact` or `date only`. |
| `metadata_date` | string or null | The current metadata date as the file stores it; `unknown` when it could not be read; null when there is none. |
| `delta_seconds` | integer or null | Name date minus metadata date, when both are instants. |
| `status` | string | Plan: `Ready`, `Flagged`, `Unchanged`, `NoMatch`, `Unsupported`, `FileTimesOnly`. Apply: also `Written`, `WouldWrite` (dry run), `Skipped`, `Failed`, `Cancelled`. |
| `reason` | string or null | For `NoMatch` the plan reason: `NoPattern`, `InvalidDate`, `OutOfRange`. |
| `selectable` | boolean | The row can be written (SEL-3). |
| `selected` | boolean | The row is selected by `--select` (and is selectable). |
| `hidden` | boolean | Hidden or system file, or a dot name (SCN-7). |
| `engine` | string or null | `exiftool`, `quicktime`, `audio`, `audio+quicktime`, `file-times`. |
| `warning` | string or null | Row warnings joined with `; ` (DST gap or fold, unknown `Keys` shape, rounded file times). |
| `message` | string or null | The failure reason of a failed row, the no-match reason, or why a row was skipped. |

### `scan`

`schema`, `command`, `folder`, `zone`, `counters` (`files`, `detected`, `no_match`, `no_pattern`, `invalid_date`, `out_of_range`, `skipped_unsupported`, `skipped_hidden`, `scan_errors`), `rows[]`, `scan_errors[]`. A scan row has `path`, `kind` (`Image`, `Video`, `Audio`), `extension`, `hidden`, `size` (bytes), `pattern`, `name_date`, `precision`, `reason` (`NoPattern`, `InvalidDate`, `OutOfRange` or null).

### `plan`

`schema`, `command`, `folder`, `zone`, `selection` (the `--select` rule), `file_times` (boolean), `counters`, `status_counts` (object: status label to count, labels with a zero count are left out), `selected` (integer), `rows[]`, `scan_errors[]`.

### `apply`

`schema`, `command`, `folder`, `zone`, `selection`, `file_times`, `keep_original`, `dry_run`, `declined` (the answer was No), `cancelled` (Ctrl+C or No), `run_id` (null for a dry run, a declined question and an empty selection), `journal` (path of the journal file, or null), `selected`, `updated` (`Updated X of Y`, `Would update X of Y` for a dry run), `counters`, `rows[]`, `failures[]` (`path`, `message`), `parse_hint` (text or null), `warnings[]` (strings; for example low disk space, `dry run: nothing was written`), `scan_errors[]`.

### `undo`

Restore: `schema`, `command`, `run_id`, `cancelled`, `restored`, `skipped`, `failed[]` (`path`, `message`), `stale_temps[]` (paths), `stale_temps_deleted`. With `--list`: `schema`, `command`, `journal`, `runs[]` with `run_id`, `started` (Unix seconds), `files`, `pending` (files with no end record).

### `patterns`

`schema`, `command`, `zone`, `patterns[]` with `order` (1 based, the tie-break order), `id`, `label`, `kind` (`date-time`, `epoch-ms`, `epoch-s`, `epoch`, `date-only`), `precision`, `builtin`, `body`, `example` (null for a custom pattern), `example_result` (the date the example gives in `zone`, or `NoMatch (reason)`).

### `test-name`

`schema`, `command`, `zone`, `names[]` with `name`, `result` (`ok` or `NoMatch`), `date`, `reason`, `pattern`, `precision`, `candidates[]` (`pattern`, `matched`, `date`, `reason`, `winner`). Candidates are every hit in table order; exactly one is the winner when the result is `ok` (DET-3, DET-4).

## Examples

```text
retime-cli plan D:\Photos -r --tz Asia/Ho_Chi_Minh --json > plan.json
retime-cli apply D:\Photos -r --dry-run
retime-cli apply D:\Photos -r --yes --csv result.csv
retime-cli undo --list
retime-cli undo 20261215T101530Z-0a1b
retime-cli test-name IMG_20250105_220723.jpg 20250229_120000.jpg
```
