//! In-process measurements. The bench runs as one async task on the Slint event loop.
use crate::data::*;
use crate::{app, Feed, MainWindow, Row};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelExt, RenderingState, Timer, TimerMode, Weak};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

pub fn stats(v: &[f64]) -> Value {
    if v.is_empty() {
        return json!({"count": 0});
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pick = |q: f64| s[((s.len() - 1) as f64 * q).round() as usize];
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    json!({"count": s.len(), "mean": r(mean), "p50": r(pick(0.5)), "p95": r(pick(0.95)), "p99": r(pick(0.99)), "max": r(*s.last().unwrap())})
}

pub fn memory() -> Value {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, c.cb);
        json!({"working_set_mb": (c.WorkingSetSize as f64 / 1048576.0 * 10.0).round() / 10.0,
               "private_mb": (c.PrivateUsage as f64 / 1048576.0 * 10.0).round() / 10.0,
               "peak_working_set_mb": (c.PeakWorkingSetSize as f64 / 1048576.0 * 10.0).round() / 10.0})
    }
}

fn private_mb() -> f64 {
    memory()["private_mb"].as_f64().unwrap_or(0.0)
}

// ---------------------------------------------------------------- frame notifier

#[derive(Default)]
struct Frames {
    supported: bool,
    recording: bool,
    last_before: Option<Instant>,
    t_before: Option<Instant>,
    intervals: Vec<f64>,
    renders: Vec<f64>,
    first_frame: Option<Instant>,
    total_frames: u64,
}

thread_local! {
    static FRAMES: RefCell<Frames> = RefCell::new(Frames::default());
}

pub fn install_frame_notifier(ui: &MainWindow) {
    let r = ui.window().set_rendering_notifier(|state, _api| {
        FRAMES.with(|f| {
            let mut f = f.borrow_mut();
            let now = Instant::now();
            match state {
                RenderingState::BeforeRendering => {
                    if f.recording {
                        if let Some(l) = f.last_before {
                            f.intervals.push(ms(now - l));
                        }
                    }
                    f.last_before = Some(now);
                    f.t_before = Some(now);
                }
                RenderingState::AfterRendering => {
                    f.total_frames += 1;
                    if f.recording {
                        if let Some(t) = f.t_before {
                            f.renders.push(ms(now - t));
                        }
                    }
                    if f.first_frame.is_none() {
                        f.first_frame = Some(now);
                    }
                }
                _ => {}
            }
        });
    });
    FRAMES.with(|f| f.borrow_mut().supported = r.is_ok());
}

fn frames_begin() {
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        f.recording = true;
        f.intervals.clear();
        f.renders.clear();
        f.last_before = None;
    });
}

fn frames_end(label: &str, wall: f64) -> Value {
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        f.recording = false;
        if !f.supported {
            return json!({"label": label, "note": "rendering notifier not supported by this renderer"});
        }
        json!({"label": label, "wall_ms": wall.round(), "frames": f.renders.len(), "fps": (f.renders.len() as f64 / (wall / 1000.0) * 10.0).round() / 10.0,
               "frame_interval_ms": stats(&f.intervals), "render_cpu_ms": stats(&f.renders)})
    })
}

// ---------------------------------------------------------------- async helpers

struct Sleep {
    done: Rc<Cell<bool>>,
    started: bool,
    dur: Duration,
}

impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.done.get() {
            return Poll::Ready(());
        }
        if !self.started {
            self.started = true;
            let d = self.done.clone();
            let w = cx.waker().clone();
            Timer::single_shot(self.dur, move || {
                d.set(true);
                w.wake();
            });
        }
        Poll::Pending
    }
}

async fn sleep_ms(n: u64) {
    Sleep { done: Rc::new(Cell::new(false)), started: false, dur: Duration::from_millis(n) }.await
}

fn snapshot_ms(ui: &MainWindow) -> f64 {
    let t = Instant::now();
    let _ = ui.window().take_snapshot();
    ms(t.elapsed())
}

// ---------------------------------------------------------------- UI-thread latency probe

thread_local! {
    static PROBE: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    static PROBE_LAST: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn probe_start() -> Timer {
    PROBE.with(|p| p.borrow_mut().clear());
    PROBE_LAST.with(|l| l.set(Some(Instant::now())));
    let t = Timer::default();
    t.start(TimerMode::Repeated, Duration::from_millis(10), || {
        let now = Instant::now();
        if let Some(l) = PROBE_LAST.with(|l| l.replace(Some(now))) {
            PROBE.with(|p| p.borrow_mut().push(ms(now - l) - 10.0));
        }
    });
    t
}

fn probe_take() -> Value {
    PROBE.with(|p| {
        let v = std::mem::take(&mut *p.borrow_mut());
        stats(&v)
    })
}

// ---------------------------------------------------------------- scenarios

/// Scroll continuously for `secs` seconds, one step per timer tick, and record frame statistics.
async fn scroll_for(ui: &MainWindow, secs: u64, label: &str) -> Value {
    let max = (ui.get_table_h() - 560.0).max(1000.0);
    let pos = Rc::new(Cell::new(0f32));
    let timer = Timer::default();
    let weak = ui.as_weak();
    let p = pos.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(8), move || {
        let mut y = p.get() + 36.0;
        if y > max {
            y = 0.0;
        }
        p.set(y);
        if let Some(ui) = weak.upgrade() {
            ui.set_table_y(-y);
        }
    });
    frames_begin();
    let t = Instant::now();
    sleep_ms(secs * 1000).await;
    let wall = ms(t.elapsed());
    drop(timer);
    frames_end(label, wall)
}

async fn snapshot_scroll(ui: &MainWindow) -> Value {
    let max = (ui.get_table_h() - 560.0).max(1000.0);
    let mut v = Vec::new();
    for k in 0..40 {
        ui.set_table_y(-(max * k as f32 / 40.0));
        v.push(snapshot_ms(ui));
        sleep_ms(2).await;
    }
    stats(&v)
}

async fn sort_filter_ops(ui: &MainWindow) -> Value {
    let a = app();
    ui.set_table_y(0.0);
    sleep_ms(200).await;
    let mut sorts = Vec::new();
    for col in 1..=6 {
        for asc in [true, false] {
            let m = ms(a.sort_by(col, asc));
            let t = Instant::now();
            let s = snapshot_ms(ui);
            let _ = t;
            sorts.push(json!({"col": col, "asc": asc, "model_ms": (m * 100.0).round() / 100.0, "snapshot_ms": (s * 100.0).round() / 100.0}));
            sleep_ms(50).await;
        }
    }
    let model: Vec<f64> = sorts.iter().map(|s| s["model_ms"].as_f64().unwrap()).collect();
    let snap: Vec<f64> = sorts.iter().map(|s| s["snapshot_ms"].as_f64().unwrap()).collect();
    let sort_summary = json!({"model_ms": stats(&model), "first_frame_after_ms": stats(&snap), "ops": sorts});

    a.sort_by(-1, true);
    let mut filters = Vec::new();
    for (needle, mm) in [("i", false), ("im", false), ("img", false), ("img_", false), ("img_2", false), ("img_20", false), ("img_2022", false), ("screenshot", false), ("", true), ("img", true), ("zzz", false), ("", false)] {
        let m = ms(a.set_filter(needle, mm));
        let s = snapshot_ms(ui);
        let rows = a.core.borrow().view.len();
        filters.push(json!({"needle": needle, "mismatched_only": mm, "rows": rows, "model_ms": (m * 100.0).round() / 100.0, "snapshot_ms": (s * 100.0).round() / 100.0}));
        sleep_ms(50).await;
    }
    let fm: Vec<f64> = filters.iter().map(|s| s["model_ms"].as_f64().unwrap()).collect();
    let fs: Vec<f64> = filters.iter().map(|s| s["snapshot_ms"].as_f64().unwrap()).collect();
    let filter_summary = json!({"model_ms": stats(&fm), "first_frame_after_ms": stats(&fs), "ops": filters});

    // select all / none on the full list
    let t = Instant::now();
    a.select_all(true);
    let sel_all_model = ms(t.elapsed());
    let sel_all_snap = snapshot_ms(ui);
    let t = Instant::now();
    a.select_all(false);
    let sel_none_model = ms(t.elapsed());
    json!({"sort": sort_summary, "filter": filter_summary,
           "select_all": {"model_ms": sel_all_model, "snapshot_ms": sel_all_snap}, "select_none": {"model_ms": sel_none_model}})
}

async fn run_job_scenario(ui: &MainWindow, feed: Feed, job_rows: usize, with_scroll: bool) -> Value {
    let a = app();
    a.feed.set(feed);
    a.job_rows.set(job_rows);
    // reset statuses so every run starts from the same data
    {
        let mut c = a.core.borrow_mut();
        for r in c.data.iter_mut() {
            if r.status == Status::Done {
                r.status = Status::Mismatch;
            }
        }
    }
    a.refresh();
    sleep_ms(300).await;
    let probe = probe_start();
    let max = (ui.get_table_h() - 560.0).max(1000.0);
    let pos = Rc::new(Cell::new(0f32));
    let scroll_timer = Timer::default();
    if with_scroll {
        let w = ui.as_weak();
        let p = pos.clone();
        scroll_timer.start(TimerMode::Repeated, Duration::from_millis(8), move || {
            let mut y = p.get() + 36.0;
            if y > max {
                y = 0.0;
            }
            p.set(y);
            if let Some(ui) = w.upgrade() {
                ui.set_table_y(-y);
            }
        });
        frames_begin();
    }
    let mem_before = private_mb();
    let t0 = Instant::now();
    a.start_job();
    let mut mid_op = Value::Null;
    let mut did_mid = false;
    while a.job_active.get() {
        sleep_ms(20).await;
        if !did_mid && t0.elapsed() > Duration::from_millis(2500) {
            did_mid = true;
            let t = Instant::now();
            let m = ms(a.set_filter("img", true));
            let s = snapshot_ms(ui);
            let back = ms(a.set_filter("", false));
            mid_op = json!({"filter_model_ms": m, "filter_snapshot_ms": s, "reset_model_ms": back, "op_wall_ms": ms(t.elapsed())});
        }
    }
    let wall = ms(t0.elapsed());
    let frames = if with_scroll { frames_end("scroll_during_job", wall) } else { Value::Null };
    drop(scroll_timer);
    let lateness = probe_take();
    drop(probe);
    let s = a.jstats.borrow();
    json!({
        "feed": format!("{feed:?}"), "rows": job_rows, "wall_ms": wall.round(), "rows_per_s": (s.processed as f64 / (wall / 1000.0)).round(),
        "ui_callbacks": s.calls, "callback_total_ms": (ms(s.cb_total) * 10.0).round() / 10.0, "callback_max_ms": (ms(s.cb_max) * 100.0).round() / 100.0,
        "ui_lateness_ms_10ms_timer": lateness, "frames": frames, "mid_job_filter": mid_op,
        "private_mb_before": mem_before, "private_mb_after": private_mb(),
    })
}

async fn cancel_scenario() -> Value {
    let a = app();
    a.feed.set(Feed::Invoke);
    a.job_rows.set(50_000);
    a.start_job();
    sleep_ms(1000).await;
    let t = Instant::now();
    a.cancel_job();
    while a.job_active.get() {
        sleep_ms(1).await;
    }
    let lat = ms(t.elapsed());
    let processed = a.jstats.borrow().processed;
    json!({"cancel_to_finished_ms": (lat * 10.0).round() / 10.0, "rows_done_at_cancel": processed, "cancelled_flag": a.jstats.borrow().cancelled})
}

pub fn start(weak: Weak<MainWindow>, out: String, renderer: String, standard: bool, t_main: Instant, t_shown: Duration, rows: usize) {
    let _ = slint::spawn_local(async move {
        let ui = weak.unwrap();
        let a = app();
        let mut res = serde_json::Map::new();
        res.insert("renderer".into(), renderer.into());
        res.insert("table".into(), if standard { "standard" } else { "custom" }.into());
        res.insert("rows".into(), rows.into());
        let t_first_tick = ms(t_main.elapsed());
        sleep_ms(1500).await;
        let first_frame = FRAMES.with(|f| f.borrow().first_frame.map(|t| ms(t.duration_since(t_main))));
        res.insert("startup".into(), json!({"show_returned_ms": ms(t_shown), "event_loop_first_tick_ms": t_first_tick, "first_frame_ms": first_frame}));
        res.insert("mem_idle".into(), memory());

        let load = ms(a.load(rows));
        sleep_ms(1500).await;
        if std::env::var("SPIKE_JOBS_ONLY").is_ok() {
            let mut jobs = Vec::new();
            for feed in [Feed::Poll, Feed::Invoke, Feed::Poll, Feed::Invoke, Feed::Poll, Feed::Invoke, Feed::Poll, Feed::Invoke] {
                jobs.push(run_job_scenario(&ui, feed, 10_000, true).await);
                sleep_ms(500).await;
            }
            res.insert("jobs".into(), Value::Array(jobs));
            let _ = std::fs::write(&out, serde_json::to_string_pretty(&Value::Object(res)).unwrap());
            let _ = slint::quit_event_loop();
            return;
        }
        res.insert("load".into(), json!({"generate_and_view_ms": load}));
        res.insert("mem_loaded".into(), memory());
        let snap_first = snapshot_ms(&ui);
        res.insert("snapshot_ms_loaded_first".into(), snap_first.into());
        sleep_ms(300).await;
        res.insert("snapshot_scroll_ms".into(), snapshot_scroll(&ui).await);
        ui.set_table_y(0.0);
        sleep_ms(300).await;
        res.insert("scroll_frames".into(), scroll_for(&ui, 4, "scroll_idle").await);
        res.insert("ops".into(), sort_filter_ops(&ui).await);
        a.sort_by(-1, true);
        a.set_filter("", false);
        sleep_ms(300).await;
        res.insert("mem_after_ops".into(), memory());

        // Progress feed patterns, each on the same rows. The full 50 000 rows run only for Invoke.
        let quick = rows.min(10_000);
        let mut jobs = Vec::new();
        for (feed, n) in [(Feed::Invoke, rows), (Feed::Weak, quick), (Feed::Poll, quick), (Feed::Naive, 5_000)] {
            jobs.push(run_job_scenario(&ui, feed, n, true).await);
            sleep_ms(500).await;
        }
        // control: same job with no scrolling, to separate the job cost from the scroll cost
        jobs.push(run_job_scenario(&ui, Feed::Invoke, quick, false).await);
        res.insert("jobs".into(), Value::Array(jobs));
        res.insert("cancel".into(), cancel_scenario().await);
        res.insert("mem_end".into(), memory());
        let _ = std::fs::write(&out, serde_json::to_string_pretty(&Value::Object(res)).unwrap());
        let _ = slint::quit_event_loop();
    });
}

// ---------------------------------------------------------------- headless model comparison

pub fn bench_models(out: &str) {
    let n = 50_000;
    let mut res = serde_json::Map::new();
    let m0 = private_mb();
    let t = Instant::now();
    let data = generate(n);
    res.insert("generate_ms".into(), ms(t.elapsed()).into());
    let m1 = private_mb();
    res.insert("rowdata_private_mb_delta".into(), (m1 - m0).into());

    let t = Instant::now();
    let vm = make_vec_rows(&data);
    res.insert("vecmodel_build_ms".into(), ms(t.elapsed()).into());
    let m2 = private_mb();
    res.insert("vecmodel_private_mb_delta".into(), (m2 - m1).into());

    // builtin FilterModel / SortModel over VecModel<Row>
    let ci = |hay: &str, needle: &str| hay.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle.as_bytes()));
    let mut rows = Vec::new();
    for needle in ["img", "img_2022", "zzz"] {
        let t = Instant::now();
        let needle_s = needle.to_string();
        let f = vm.clone().filter(move |r: &Row| ci(r.name.as_str(), &needle_s));
        let cnt = f.row_count();
        let first = f.row_data(0).is_some();
        let d1 = ms(t.elapsed());
        rows.push(json!({"op": format!("FilterModel contains '{needle}'"), "ms": d1, "rows": cnt, "first_row_ok": first}));
    }
    let t = Instant::now();
    let s = vm.clone().sort_by(|a: &Row, b: &Row| a.name.as_str().cmp(b.name.as_str()));
    let _ = s.row_data(0);
    rows.push(json!({"op": "SortModel by name (build + first row)", "ms": ms(t.elapsed())}));
    let t = Instant::now();
    let s = vm.clone().sort_by(|a: &Row, b: &Row| a.delta.as_str().cmp(b.delta.as_str()));
    let _ = s.row_data(0);
    rows.push(json!({"op": "SortModel by delta text (build + first row)", "ms": ms(t.elapsed())}));
    let t = Instant::now();
    let fs = vm.clone().filter(move |r: &Row| ci(r.name.as_str(), "img")).sort_by(|a: &Row, b: &Row| a.name.as_str().cmp(b.name.as_str()));
    let c = fs.row_count();
    let _ = fs.row_data(0);
    rows.push(json!({"op": "Filter('img') + Sort(name) chained", "ms": ms(t.elapsed()), "rows": c}));
    // mutate one row under the filter+sort chain (what a progress update does)
    let t = Instant::now();
    for i in 0..50 {
        vm.set_row_data(i * 7, Row { status: "Done".into(), ..vm.row_data(i * 7).unwrap() });
    }
    let _ = fs.row_count();
    let _ = fs.row_data(0);
    rows.push(json!({"op": "50 row updates under Filter+Sort chain, then read", "ms": ms(t.elapsed())}));

    // custom index model
    let mut core = Core { data, view: Vec::new(), pos: Vec::new() };
    for (label, needle, mm, col) in [("filter 'img'", "img", false, -1), ("filter 'img_2022'", "img_2022", false, -1), ("mismatched only", "", true, -1), ("sort name", "", false, 1), ("sort delta", "", false, 5), ("sort name date", "", false, 3), ("filter 'img' + sort name", "img", false, 1), ("no filter, no sort", "", false, -1)] {
        let t = Instant::now();
        rebuild_view(&mut core, needle, mm, col, true);
        rows.push(json!({"op": format!("custom index model: {label}"), "ms": ms(t.elapsed()), "rows": core.view.len()}));
    }
    res.insert("model_ops".into(), Value::Array(rows));
    res.insert("memory".into(), memory());
    let _ = std::fs::write(out, serde_json::to_string_pretty(&Value::Object(res)).unwrap());
}
