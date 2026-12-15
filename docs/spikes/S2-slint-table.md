# Spike S2: Slint 1.19 GUI shell, large table and background progress

Answers RTM-Q9 and checks the GUI architecture of `docs/baseline/retime/retime.sourcecode.md` (GUI thread owns Slint, worker threads, `slint::invoke_from_event_loop`, atomic cancel flag).

## Question

1. Does Slint 1.19 handle a table of 50 000 rows (sort, text filter, "mismatched only" filter, per-row checkbox, select all/none) with a background job pushing progress, without frame times above 16 ms? Is paging needed? (RTM-Q9)
2. Which renderer (femtovg, skia, software), which table widget (`StandardTableView` or a custom `ListView` row component) and which row model design should Phase 4 use?
3. What does Slint 1.19 on Windows deliver for a folder dropped on the window?
4. What does the Royalty-free license require as attribution?

## Setup

| Item | Value |
|---|---|
| OS | Windows 11 Pro, build 22631 |
| CPU | 8 cores / 16 threads, mobile x86-64 class (Zen 3+), integrated GPU |
| RAM | 23 GB |
| Display | 1920x1080 |
| Toolchain | Rust 1.100.1 stable, MSVC target |
| Crates (from `Cargo.lock`) | `slint` 1.19.1 (`i-slint-core`, `i-slint-backend-winit`, `i-slint-renderer-femtovg`, `i-slint-renderer-software`, `i-slint-renderer-skia` all 1.19.1), `winit` 0.30.13, `femtovg` 0.28.0, `glutin` 0.32.3, `skia-bindings` 0.157.0, `rfd` 0.18.0, `serde_json` 1.0.157, `windows-sys` 0.61.2 (memory counters) |
| Slint features | `std`, `backend-winit`, `compat-1-2`, `unstable-winit-030`, `raw-window-handle-06`, and exactly one of `renderer-femtovg`, `renderer-software`, `renderer-skia` per build. Default features (accessibility, system tray, both default renderers) are off. |
| Style | Fluent (set in `build.rs` with `with_style("fluent")`) |
| Release profile | `opt-level=3`, `lto="thin"`, `codegen-units=1`, `panic="abort"`, `strip=true`, `#![windows_subsystem = "windows"]` |

The machine also ran two other builds and benchmarks during part of the work. Numbers marked "run 1" were taken with that load and with the window behind other windows; "run 2" had the window topmost and a quieter machine. Run 2 is the reference; run 1 shows the spread.

Prototype: `spikes/s2-slint-table/` (standalone cargo project, not a workspace member). Raw JSON: `spikes/s2-slint-table/results/`.

## Method

The prototype window has: a toolbar (folder picker through `rfd::AsyncFileDialog` parented to the Slint window, load 50 000 / 10 000, About popup with `AboutSlint`), a text filter, a "mismatched only" check box, select all/none, the table inside a `DropArea`, start/cancel job buttons with a `ProgressIndicator`, and a status line. The table has 7 columns (check box, name, pattern, name date, metadata date, delta, status) and runs in two variants chosen by `--table`:

- `custom`: header row of clickable cells plus `ListView` with one `DataRow` component per row (a real `CheckBox`, six `Text` cells, 28 px rows).
- `standard`: `StandardTableView` (`rows: [[StandardListViewItem]]`). The check box column is a text glyph (U+2610/U+2611) toggled from `row-pointer-event`, because `StandardListViewItem` has only `text` in 1.19.

50 000 synthetic rows come from a seeded generator in `src/data.rs` (six name shapes such as `IMG_<date>_<time>_<n>.jpg`, `Screenshot_...`, 13-digit epoch names; 45 % unchanged, 50 % mismatched, 5 % no match). No media files are used.

Row model: `Vec<RowData>` in Rust (`SharedString` cells, sort keys), a `view: Vec<u32>` of data indices after filter and sort, and a `pos: Vec<u32>` inverse map. `TableModel` (custom `slint::Model<Data = Row>`) and `StdModel` (custom model returning a nested `ModelRc` per row, built on demand) read the same core. Filter or sort rebuilds `view` and calls `ModelNotify::reset()`. A progress batch calls `row_changed(pos)` only for finished rows that are in view. A headless mode (`--bench-models`) compares this with the built-in `ModelExt::filter()` / `sort_by()` over a `VecModel<Row>`.

Background job: a thread sleeps 1 ms per row (about 1.2 ms effective, so about 800 to 860 rows per second) over the rows, checks an `AtomicBool` cancel flag per row and publishes progress every 50 ms. Four feed patterns were compared:

| Feed | Mechanism |
|---|---|
| Invoke | worker batches finished row indices and calls `slint::invoke_from_event_loop` every 50 ms |
| Weak | same with `Weak::upgrade_in_event_loop` every 50 ms |
| Poll | worker writes an `AtomicUsize` and a `Mutex<Vec>`; a 50 ms Slint `Timer` on the UI thread drains it |
| Naive | `invoke_from_event_loop` after every row (negative control) |

The bench runs inside the process on the Slint event loop (`--bench <file>`) and writes JSON:

- Memory: `GetProcessMemoryInfo` working set and private bytes.
- Start-up: time from `main` to `show()` returning, to the first event-loop tick and (GL renderers only) to the first `AfterRendering`.
- Frame times while scrolling: a timer moves the viewport by 36 px every 8 ms for 4 s; a rendering notifier records `BeforeRendering` to `AfterRendering` (CPU render time) and the interval between frames. The notifier exists for femtovg only. For skia (D3D path) it never fired and the software renderer rejects it, so for those two and for cross-renderer comparison the bench also uses `Window::take_snapshot()` after each scroll step. That is a full-window render plus pixel read-back, so it is an upper bound on a frame, not a frame time.
- Sort and filter: model time (rebuild plus reset) and the snapshot time right after it (cost to get the new content on screen).
- UI responsiveness during the job: lateness of a 10 ms repeating timer (actual interval minus 10 ms) while the table scrolls and the job runs, against a control run with no scrolling.
- Cancel: time from the cancel request to the job reporting finished.
- External start-up: `Start-Process` until the process has a main window handle (5 runs each). This is window creation, not first paint.

Reproduce: `pwsh spikes/s2-slint-table/build-all.ps1` (three release builds), `run-bench.ps1 -Topmost -Tag run2`, `summarize.ps1 -Dir bench-out/run2`, `droptest.ps1` (drop simulation).

## Results

### Build, size, subsystem

| Renderer | Clean release build | Exe size | PE subsystem |
|---|---|---|---|
| femtovg | 360.7 s | 10 988 544 B (10.5 MiB) | 2 (GUI, no console) |
| software | 268.3 s | 11 389 952 B (10.9 MiB) | 2 |
| skia | 444.4 s | 19 127 808 B (18.2 MiB) | 2 |

Clean builds ran while other cargo builds used the CPU, so treat times as upper bounds. An incremental rebuild after editing only the app (femtovg, release, thin LTO) took 35.4 s. The Skia build downloaded prebuilt Skia binaries through `skia-bindings`; no C++ toolchain was needed. The software exe is larger than the femtovg one because it carries its own text and path rasteriser.

### Start-up and memory (run 2, 50 000 rows, custom table; standard table within 1 to 3 MB)

| Renderer | First tick / first frame from `main` | Window handle (median of 5) | Idle private / working set | After loading 50 000 rows | After sort, filter and scroll tests |
|---|---|---|---|---|---|
| femtovg | tick 479 to 571 ms, first frame 438 to 528 ms | 44 ms | 129 / 128 MB | 151 / 151 MB | 158 / 176 MB |
| software | tick 86 to 144 ms | 59 ms | 6.4 / 20 MB | 29 / 42 MB | 30 / 43 MB |
| skia | tick 363 to 1026 ms | 223 ms (custom), 45 ms (standard) | 213 / 234 MB | 239 / 259 MB | 262 / 290 MB |

Run 1 gave the same ordering with more spread (femtovg first frame 2.0 to 2.3 s under load). The 50 000 rows cost 22 to 25 MB (about 450 B per row: five `SharedString` cells, the lower-case name, sort keys). In the headless model test, the `RowData` vector is +21.6 MB and an extra `VecModel<Row>` of the same rows adds +5.2 MB. The first-frame figure for software and skia is not measured (no notifier); the first tick bounds it from below.

### Scrolling (run 2; frame budget 16.7 ms)

| Renderer / table | CPU render time per frame mean / p95 / max | Frame interval p50 / p95 | Frames per second | Full-window snapshot mean / p95 / max |
|---|---|---|---|---|
| femtovg, custom | 1.77 / 2.23 / 2.43 ms | 16.4 / 31.7 ms | 57.0 | 10.2 / 15.3 / 18.4 ms |
| femtovg, standard | 1.28 / 1.78 / 5.23 ms | 16.3 / 17.7 ms | 60.0 | 9.8 / 13.1 / 30.0 ms |
| software, custom | n/a | n/a | n/a | 13.6 / 21.8 / 26.7 ms |
| software, standard | n/a | n/a | n/a | 13.4 / 32.9 / 46.7 ms |
| skia, custom | n/a (notifier silent) | n/a | n/a | 27.8 / 109 / 188 ms (p50 12.9; first frames slow) |
| skia, standard | n/a | n/a | n/a | 4.3 / 5.7 / 7.1 ms |

Run 1 (loaded machine) for femtovg gave CPU render mean 3.59 ms, p95 6.29 ms, max 17.6 ms for custom and mean 1.05 ms, max 1.7 ms for standard. The frame interval stays at the 60 Hz vsync period (16.3 to 16.4 ms median); the p95 interval above 16.7 ms in the custom run is one or two late frames in 230.

### Sort, filter and select (run 2, 50 000 rows)

Model time is the rebuild of the view plus `reset()`. "Next frame" is a full snapshot right after the operation.

| Operation | femtovg custom | femtovg standard | software custom | skia custom |
|---|---|---|---|---|
| Sort, 12 operations (6 columns, both directions): model mean / max | 11.8 / 26.0 ms | 23.7 / 61.7 ms | 28.9 / 89.5 ms | 44.5 / 102.7 ms |
| Sort: next frame mean / max | 8.4 / 9.9 ms | 11.0 / 24.9 ms | 15.5 / 35.7 ms | 26.3 / 51.6 ms |
| Filter, 12 operations (text and mismatched): model mean / max | 2.3 / 5.8 ms | 4.3 / 16.2 ms | 3.6 / 7.7 ms | 5.1 / 13.2 ms |
| Filter: next frame mean / max | 8.8 / 10.6 ms | 14.4 / 28.1 ms | 13.3 / 23.2 ms | 19.4 / 45.8 ms |
| Select all: model / next frame | 0.64 / 14.8 ms | 1.74 / 9.8 ms | 1.39 / 13.1 ms | 2.35 / 347 ms (first draw of check boxes) |
| Select none: model | 0.8 ms | 1.0 ms | 1.4 ms | 1.3 ms |

Time to apply a filter, as the user sees it (model plus next frame): about 11 ms (femtovg), 17 ms (software), 25 ms (skia). The model-time differences between the custom and standard columns come from machine noise (same sort code); the run 1 pair showed the same code at 23.1 ms (custom) and 11.6 ms (standard).

Headless model comparison (50 000 rows, two runs, release):

| Operation | Built-in `FilterModel` / `SortModel` over `VecModel<Row>` | Custom index model (`Vec<u32>`) |
|---|---|---|
| Filter "img" (16 721 rows) | 9.4 to 12.0 ms | 1.8 to 4.4 ms |
| Filter "img_2022" (753 rows) | 11.2 to 17.0 ms | 1.6 to 2.5 ms |
| Mismatched only (24 846 rows) | not measured | 0.3 ms |
| Sort by name | 139 to 142 ms | 21 to 46 ms |
| Sort by delta (text key vs integer key) | 82 to 83 ms | 5.7 to 6.2 ms |
| Sort by name date (integer key) | not measured | 5.4 to 9.2 ms |
| Filter "img" and sort by name | 46 to 56 ms | 8.2 to 10.1 ms |
| 50 row updates under filter and sort, then read | 1.9 to 3.0 ms | `row_changed` per visible row, below 1 ms |
| Build the model | `VecModel<Row>` 15.5 ms and +5.2 MB | 0 (view reuses the data) |

Generating the 50 000 rows takes 95 ms (headless) and 76 to 190 ms inside the app.

### Background job and UI responsiveness (run 2, femtovg unless noted)

Job of 10 000 rows (50 000 for the first line), with the table scrolling at 8 ms steps during the job. Callback totals are the UI-thread time spent in the progress handler.

| Feed | Rows per second | UI callbacks | Handler total / max | Timer lateness p50 / p95 / p99 | Frames per second |
|---|---|---|---|---|---|
| Invoke, 50 000 rows (custom) | 723 | 1334 | 45.1 / 0.58 ms | 0.44 / 13.5 / 28.7 ms | 57.5 |
| Invoke, 50 000 rows (software, custom) | 816 | 1211 | 34.5 / 0.19 ms | 0.41 / 3.5 / 5.5 ms | n/a |
| Weak (custom) | 675 | 283 | 10.2 / 0.39 ms | 0.48 / 11.2 / 30.3 ms | 57.0 |
| Poll (custom, run 2) | 230 (machine load, see below) | 788 | 25.1 / 0.9 ms | 0.44 / 16.3 / 46.3 ms | 54.7 |
| Naive, 5 000 rows (custom) | 798 | 5001 | 68.0 / 0.53 ms | 0.47 / 3.8 / 13.9 ms | 59.7 |
| Invoke, 10 000 rows, no scrolling (custom) | 750 | 258 | 14.0 / 0.37 ms | 0.31 / 0.61 / 2.4 ms | n/a |

Findings:

- Every feed kept the window responsive. Handler cost is 0.05 to 0.1 % of wall time (34 to 45 ms over 61 to 69 s for 50 000 rows). Frames stay at 54 to 60 fps with the table scrolling.
- Timer lateness p95 of 11 to 16 ms under scrolling is the vsync wait of the render path, not the progress handler: the same job without scrolling shows p95 0.5 to 0.65 ms and p99 0.8 to 3.5 ms. Software rendering shows p95 2 to 3.5 ms.
- Skia showed a timer lateness median of 4.3 to 10.7 ms during scrolling (femtovg and software: 0.3 to 0.5 ms).
- Per-row posting (Naive) was affordable only because the worker is slow (800 events per second). It costs 5001 closures and wake-ups for 5000 rows against 100 for the batched feed; it is not a pattern to keep.
- Poll showed rows-per-second drops (196 to 277) in 3 of 6 first-pass runs and 230 in 1 of 6 in the second (one more at 560), while other builds were running on the machine. A focused repeat (femtovg, custom, 10 000 rows, 4 Poll and 4 Invoke runs interleaved) gave Poll 763 to 841 rows per second and Invoke 804 to 848: no difference. The slow runs follow machine load, not the feed.
- Mid-job filter (apply "img" plus mismatched, then reset): model 1.6 to 4.8 ms, next frame 4 to 22 ms in most runs, with single spikes of 150 ms in run 2 for femtovg custom.
- Cancel through the atomic flag: finished 1.9 to 6.6 ms after the request (all runs).

### Drag and drop

Test: `droptest.ps1` starts the spike, makes its window topmost, and runs an OLE drag of a folder (a CF_HDROP data object from a helper form, driven with simulated mouse input). The helper was first checked against a plain WinForms drop target, which received `DragEnter` and `DragDrop` with the path. Result for the Slint window (femtovg build):

```
winit HoveredFile: <folder>
winit HoveredFileCancelled
winit HoveredFile: <folder>
winit DroppedFile: <folder>
```

The Slint `DropArea` callbacks (`can-drop`, `dropped`) logged nothing for this OS drag. Reading the 1.19.1 sources: `DropArea` and `DragArea` are in-application drag items (`DataTransfer`); `i-slint-backend-winit` forwards no `HoveredFile` or `DroppedFile` to them. winit 0.30.13 registers the OLE drop target by default on Windows (`RegisterDragDrop`), so the events exist at the winit layer.

Workaround that works: enable the `unstable-winit-030` feature and register `slint::winit_030::WinitWindowAccessor::on_winit_window_event` on the window, matching `WindowEvent::DroppedFile(path)` (and `HoveredFile` / `HoveredFileCancelled` for a highlight). About 15 lines. A folder arrives as one path; several dropped items arrive as several `DroppedFile` events. Cost: the API is marked unstable and is tied to winit 0.30, so a Slint upgrade can break it; pin `slint` exactly and re-run `droptest.ps1` on each upgrade. Other options, not built: a Win32 `IDropTarget` registered on the window handle from `raw-window-handle` (about 100 lines of COM, stable but must revoke winit's registration first); or leave drag and drop out and keep the folder picker plus a pasted-path field (SCN-1 already has the pasted path). Not tested: a drag from an elevated Explorer to a normal process (Windows blocks it by design), and the other two renderers (the event layer does not depend on the renderer).

### Folder picker

`rfd::AsyncFileDialog::new().set_parent(&window_handle).pick_folder()` runs under `slint::spawn_local` and compiles and links with `raw-window-handle-06`. The dialog was not opened interactively in this run (no interactive session), so modality and focus behavior are unverified.

### License attribution

The Royalty-free Desktop, Mobile, and Web Applications License 2.0 (text in the `slint` 1.19.1 crate, `LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`) section 2 asks for:

- (a) the `AboutSlint` widget shown in an About screen or dialog "accessible from the top level menu of the Application", or on the splash screen when there is no such dialog;
- (b) the Slint attribution badge (the "Made with Slint" image) on a public web page, preferably where the binaries can be downloaded.

The spike's About popup contains `AboutSlint` and it renders from the std widgets (it shows the logo, the version text "Version 1.19.1" and a link to the Slint site). It adds no measurable size. The popup content was not inspected visually.

## Conclusion

Slint 1.19 handles 50 000 rows. Rendering is virtualized, so frame cost does not depend on the row count: femtovg draws a scrolling frame in 1.3 to 1.8 ms of CPU on average (max 5.2 ms) at 57 to 60 fps. Costs that scale with the row count are filter and sort (about 2 to 5 ms for a text filter and 5 to 46 ms for a sort in the custom model) and memory (22 to 25 MB for 50 000 rows). The background job with a 50 ms progress feed did not disturb the UI.

## Answers to open questions

**RTM-Q9 (Slint table scale): closed. Paging is not needed.** At 50 000 rows no frame exceeded 16 ms of CPU render time on femtovg in the clean run (max 2.4 ms custom, 5.2 ms standard), filters apply in about 11 ms end to end (17 ms software, 25 ms skia) and sorts in about 20 to 70 ms end to end. The fallback of paging stays unused. Keep it out of Phase 4 scope. Memory and filter time grow linearly with the row count (about 450 B per row), so a much larger table would need a new measurement.

Recommendations for Phase 4:

- **Renderer: femtovg first, software as fallback; do not ship Skia.** Compile both with Slint's default `renderer-femtovg` and `renderer-software` features and let the winit backend pick. Femtovg gives the lowest frame cost (CPU 1.3 to 1.8 ms) and 10.5 MiB. Software gives the smallest memory (6 MB private idle vs 129 MB), the fastest first window (about 100 ms vs about 500 ms to first frame) and no driver dependence; its full-window repaint is 13 to 14 ms mean, 22 to 33 ms p95 on this CPU, so it is usable but marginal for scrolling on slower CPUs. Skia costs +8 MB exe, +85 MB idle memory, the longest build (7.4 min clean) and showed slow first frames and 4 to 10 ms timer lateness, with no benefit at this table size. Whether the default selector falls back from femtovg to software when OpenGL is missing was not tested here; add that check on a machine or VM without GPU drivers to the Phase 4 test script.
- **Table widget: custom `ListView` with a row component and a header row.** Both variants meet the budget, and `StandardTableView` was equal or slightly cheaper (CPU render 1.3 vs 1.8 ms). The custom row is chosen because the requirements need what `StandardListViewItem` (text only) cannot hold: a real check box per row (SEL-4), status styling, a row detail action (PRV-1, the detail view of DET-4), the folder column. `StandardTableView` remains an option if a glyph check box and plain text cells are acceptable; it gives sortable headers and column resizing for free, but resizing and sort indicators then follow its own look.
- **Row model: a custom `slint::Model` over a Rust-owned `Vec<RowData>` plus a `Vec<u32>` view and an inverse position map.** Filter and sort rebuild the index vector and call `reset()`; a toggle calls `row_changed`; progress calls `row_changed` for finished rows in view. It filters in 2 to 4 ms and sorts integer keys in 5 to 9 ms for 50 000 rows, against 9 to 17 ms and 82 to 142 ms for the built-in `FilterModel`/`SortModel` over `VecModel<Row>`, and it needs no second copy of the rows (+5.2 MB). Sort by string columns takes 21 to 46 ms; precompute a sort key per column if that matters. At the Phase 4 gate size (10 000 rows) the built-in models would also pass; choose custom for the headroom and because the core `PlanRow` vector stays the single source of truth.
- **Progress feed: coalesce.** The worker keeps an atomic counter and a batch of finished indices and calls `slint::invoke_from_event_loop` (or `upgrade_in_event_loop`) at most every 50 ms; the UI handler applies the batch and sets the progress property. Polling an atomic from a 50 ms UI timer performs the same. Do not post per row. Cancel is an `AtomicBool` checked per file; it stopped the job within 7 ms in every run. The handler takes under 1 ms per call.
- **Drag and drop: winit hook.** `unstable-winit-030` with `on_winit_window_event` and `WindowEvent::DroppedFile` (see above). Keep the folder picker and pasted path as the stable path.
- **Release build:** `#![windows_subsystem = "windows"]` produces PE subsystem 2 (no console). Files written by the app (logs, results) must not use `println!`; the spike writes JSON files instead.

## Proposed changes to requirements, roadmap or capability matrix

1. `retime.hallucination.md`: close RTM-Q9 with the answer above (no paging). Add decisions: femtovg plus software fallback (no Skia), custom `ListView` row component, custom index model, 50 ms coalesced progress feed.
2. `retime.introduction.md` LIC-2: the license asks for the `AboutSlint` widget in an About dialog reachable from the top-level menu, and the "Made with Slint" badge image on a public web page (preferably the download page). The README text alone does not meet (b); add the badge image to the README and the release page.
3. `retime.sourcecode.md` Threading: add that drag and drop needs `unstable-winit-030` and `Window::on_winit_window_event` because Slint's `DropArea` does not receive OS file drags; pin `slint` with `=1.19.x` in `Cargo.toml`.
4. `retime.roadmap.md` Phase 4 gate: add "after a Slint upgrade, `droptest.ps1` still logs `DroppedFile`" and "app starts with the software renderer when OpenGL is unavailable (`SLINT_BACKEND=winit-software`)". Phase 0 gate text "Spike S2 numbers are recorded and the open question about table scale is closed" is met.
5. `retime.sourcecode.md` Crates planned: add `raw-window-handle-06` to the `slint` features (needed to parent the `rfd` dialog to the window).

## Limits of the measurement

- One machine, one display; the second pass had the window topmost and a quieter CPU, the first did not. Absolute numbers on slower hardware will be higher; the ratios between renderers are the useful part.
- Frame time (render CPU) exists for femtovg only. For software and skia the snapshot time is an upper bound that includes pixel read-back; GPU time is not measured for any renderer.
- Cold start is the first launch after each build; the disk cache was not flushed, so "cold" here means first run, not a reboot. First paint for software and skia is not measured; the first event-loop tick is.
- Folder picker interaction and the About popup appearance were not checked by eye.
- Rows are synthetic and use ASCII names; the table was not measured with Vietnamese names or long paths (S3 covers file names).
