#![windows_subsystem = "windows"]
//! Spike S2: Slint 1.19 table with 50 000 rows, filters, sorting, folder picker, drop and a background job.
//! Throw-away prototype. All measurements are taken in-process and written to a JSON file (`--bench <file>`).

mod bench;
mod data;

use data::*;
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, Weak};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

slint::include_modules!();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feed {
    /// `slint::invoke_from_event_loop` every 50 ms with the finished rows.
    Invoke,
    /// `Weak::upgrade_in_event_loop` every 50 ms.
    Weak,
    /// Worker only writes atomics and a shared batch; a 50 ms UI timer polls them.
    Poll,
    /// `invoke_from_event_loop` after every row (negative control).
    Naive,
}

#[derive(Default)]
pub struct JobStats {
    pub calls: u32,
    pub cb_total: Duration,
    pub cb_max: Duration,
    pub started: Option<Instant>,
    pub finished: Option<Instant>,
    pub cancelled: bool,
    pub processed: usize,
}

pub struct Job {
    pub cancel: Arc<AtomicBool>,
    pub done: Arc<AtomicUsize>,
    pub finished: Arc<AtomicBool>,
    pub pending: Arc<Mutex<Vec<u32>>>,
    pub poll_timer: Option<Timer>,
}

pub struct App {
    pub ui: Weak<MainWindow>,
    pub core: Rc<RefCell<Core>>,
    pub table: Rc<TableModel>,
    pub std: Rc<StdModel>,
    pub filter: RefCell<String>,
    pub mismatched: Cell<bool>,
    pub sort: Cell<(i32, bool)>,
    pub job: RefCell<Option<Job>>,
    pub feed: Cell<Feed>,
    pub job_rows: Cell<usize>,
    pub jstats: RefCell<JobStats>,
    pub job_active: Cell<bool>,
}

thread_local! {
    pub static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

pub fn app() -> Rc<App> {
    APP.with(|a| a.borrow().clone().expect("app"))
}

impl App {
    /// Recompute the view and tell both models. Returns the time spent on the model side.
    pub fn refresh(&self) -> Duration {
        let t = Instant::now();
        let (col, asc) = self.sort.get();
        {
            let mut c = self.core.borrow_mut();
            rebuild_view(&mut c, &self.filter.borrow(), self.mismatched.get(), col, asc);
        }
        self.table.notify.reset();
        self.std.notify.reset();
        let d = t.elapsed();
        if let Some(ui) = self.ui.upgrade() {
            let c = self.core.borrow();
            let sel = c.data.iter().filter(|r| r.selected).count();
            ui.set_count_text(format!("{} shown of {}, {} selected", c.view.len(), c.data.len(), sel).into());
            ui.set_sort_col(col);
            ui.set_sort_asc(asc);
        }
        d
    }

    pub fn load(&self, n: usize) -> Duration {
        let t = Instant::now();
        let data = generate(n);
        self.core.borrow_mut().data = data;
        self.refresh();
        t.elapsed()
    }

    pub fn sort_by(&self, col: i32, asc: bool) -> Duration {
        self.sort.set((col, asc));
        self.refresh()
    }

    pub fn set_filter(&self, text: &str, mismatched: bool) -> Duration {
        *self.filter.borrow_mut() = text.to_ascii_lowercase();
        self.mismatched.set(mismatched);
        self.refresh()
    }

    pub fn select_all(&self, on: bool) {
        {
            let mut c = self.core.borrow_mut();
            let Core { data, view, .. } = &mut *c;
            for &i in view.iter() {
                data[i as usize].selected = on;
            }
        }
        // The row contents changed but not the order: a reset is the cheapest correct notification.
        self.table.notify.reset();
        self.std.notify.reset();
        if let Some(ui) = self.ui.upgrade() {
            let c = self.core.borrow();
            let sel = c.data.iter().filter(|r| r.selected).count();
            ui.set_count_text(format!("{} shown of {}, {} selected", c.view.len(), c.data.len(), sel).into());
        }
    }

    pub fn flip_row(&self, view_row: usize) {
        let idx = self.core.borrow().view.get(view_row).copied();
        if let Some(i) = idx {
            {
                let mut c = self.core.borrow_mut();
                let r = &mut c.data[i as usize];
                r.selected = !r.selected;
            }
            self.table.notify.row_changed(view_row);
            self.std.notify.row_changed(view_row);
        }
    }

    /// UI-thread side of the progress feed. Applies finished rows and updates the progress bar.
    pub fn apply_batch(&self, batch: &[u32], done: usize, total: usize) {
        let t = Instant::now();
        {
            let mut c = self.core.borrow_mut();
            for &i in batch {
                c.data[i as usize].status = Status::Done;
            }
        }
        {
            let c = self.core.borrow();
            for &i in batch {
                let p = c.pos[i as usize];
                if p != u32::MAX {
                    self.table.notify.row_changed(p as usize);
                    self.std.notify.row_changed(p as usize);
                }
            }
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.set_progress(done as f32 / total.max(1) as f32);
            ui.set_job_text(format!("{done} / {total}").into());
        }
        let d = t.elapsed();
        let mut s = self.jstats.borrow_mut();
        s.calls += 1;
        s.cb_total += d;
        s.cb_max = s.cb_max.max(d);
        s.processed = done;
    }

    pub fn finish_job(&self, cancelled: bool) {
        if !self.job_active.get() {
            return;
        }
        self.job_active.set(false);
        {
            let mut s = self.jstats.borrow_mut();
            s.finished = Some(Instant::now());
            s.cancelled = cancelled;
        }
        *self.job.borrow_mut() = None;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_busy(false);
            let s = self.jstats.borrow();
            ui.set_job_text(format!("{} {} rows", if cancelled { "cancelled after" } else { "finished" }, s.processed).into());
        }
    }

    pub fn cancel_job(&self) {
        if let Some(j) = self.job.borrow().as_ref() {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn start_job(&self) {
        if self.job_active.get() {
            return;
        }
        let total = self.job_rows.get().min(self.core.borrow().data.len());
        if total == 0 {
            return;
        }
        self.job_active.set(true);
        *self.jstats.borrow_mut() = JobStats { started: Some(Instant::now()), ..Default::default() };
        let cancel = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicUsize::new(0));
        let finished = Arc::new(AtomicBool::new(false));
        let pending = Arc::new(Mutex::new(Vec::<u32>::new()));
        let feed = self.feed.get();
        let ui = self.ui.upgrade().unwrap();
        ui.set_busy(true);
        ui.set_progress(0.0);

        let mut poll_timer = None;
        if feed == Feed::Poll {
            let t = Timer::default();
            let (d, p, f, c) = (done.clone(), pending.clone(), finished.clone(), cancel.clone());
            t.start(TimerMode::Repeated, Duration::from_millis(50), move || {
                let batch = std::mem::take(&mut *p.lock().unwrap());
                let a = app();
                a.apply_batch(&batch, d.load(Ordering::Relaxed), total);
                if f.load(Ordering::Acquire) {
                    a.finish_job(c.load(Ordering::Relaxed));
                }
            });
            poll_timer = Some(t);
        }

        *self.job.borrow_mut() = Some(Job { cancel: cancel.clone(), done: done.clone(), finished: finished.clone(), pending: pending.clone(), poll_timer });

        let weak = self.ui.clone();
        std::thread::spawn(move || {
            let mut batch: Vec<u32> = Vec::new();
            let mut last = Instant::now();
            let mut cancelled = false;
            let mut processed = 0usize;
            for i in 0..total {
                if cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
                processed = i + 1;
                done.store(processed, Ordering::Relaxed);
                match feed {
                    Feed::Poll => pending.lock().unwrap().push(i as u32),
                    Feed::Naive => {
                        let ok = slint::invoke_from_event_loop(move || app().apply_batch(&[i as u32], i + 1, total));
                        if ok.is_err() {
                            return;
                        }
                    }
                    Feed::Invoke | Feed::Weak => {
                        batch.push(i as u32);
                        if last.elapsed() >= Duration::from_millis(50) {
                            last = Instant::now();
                            let b = std::mem::take(&mut batch);
                            if feed == Feed::Invoke {
                                if slint::invoke_from_event_loop(move || app().apply_batch(&b, processed, total)).is_err() {
                                    return;
                                }
                            } else if weak.upgrade_in_event_loop(move |_ui| app().apply_batch(&b, processed, total)).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            match feed {
                Feed::Poll => {
                    finished.store(true, Ordering::Release);
                    if cancelled {
                        // the polling timer reads the flag on its next tick
                        cancel.store(true, Ordering::Relaxed);
                    }
                }
                _ => {
                    let b = std::mem::take(&mut batch);
                    let _ = slint::invoke_from_event_loop(move || {
                        let a = app();
                        a.apply_batch(&b, processed, total);
                        a.finish_job(cancelled);
                    });
                }
            }
        });
    }
}

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

fn log_drop(path: &Option<String>, msg: &str) {
    if let Some(p) = path {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "{msg}");
        }
    }
}

fn main() {
    let t_main = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let bench_out = arg_value(&args, "--bench");
    let drop_log = arg_value(&args, "--drop-log");

    if let Some(out) = arg_value(&args, "--bench-models") {
        bench::bench_models(&out);
        return;
    }

    let renderer = std::env::var("SPIKE_RENDERER").unwrap_or_else(|_| {
        if cfg!(feature = "skia") {
            "skia"
        } else if cfg!(feature = "femtovg") {
            "femtovg"
        } else {
            "software"
        }
        .to_string()
    });
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name(renderer.clone()).select().expect("backend");

    let ui = MainWindow::new().unwrap();
    let use_standard = arg_value(&args, "--table").map(|v| v == "standard").unwrap_or(false);
    ui.set_use_standard(use_standard);

    let core = Rc::new(RefCell::new(Core::new()));
    let table = Rc::new(TableModel { core: core.clone(), notify: Default::default() });
    let std_m = Rc::new(StdModel { core: core.clone(), notify: Default::default() });
    ui.set_rows(ModelRc::from(table.clone()));
    ui.set_std_rows(ModelRc::from(std_m.clone()));

    let feed = match arg_value(&args, "--feed").as_deref() {
        Some("weak") => Feed::Weak,
        Some("poll") => Feed::Poll,
        Some("naive") => Feed::Naive,
        _ => Feed::Invoke,
    };
    let a = Rc::new(App {
        ui: ui.as_weak(),
        core,
        table,
        std: std_m,
        filter: RefCell::new(String::new()),
        mismatched: Cell::new(false),
        sort: Cell::new((-1, true)),
        job: RefCell::new(None),
        feed: Cell::new(feed),
        job_rows: Cell::new(arg_value(&args, "--job-rows").and_then(|v| v.parse().ok()).unwrap_or(50_000)),
        jstats: RefCell::new(JobStats::default()),
        job_active: Cell::new(false),
    });
    APP.with(|s| *s.borrow_mut() = Some(a.clone()));

    ui.on_load_rows(|n| {
        app().load(n as usize);
    });
    ui.on_sort_by(|c, asc| {
        app().sort_by(c, asc);
    });
    ui.on_filter_changed(|t, m| {
        app().set_filter(&t, m);
    });
    ui.on_select_all(|on| app().select_all(on));
    ui.on_toggle_row(|row, c| {
        let a = app();
        let idx = a.core.borrow().view.get(row as usize).copied();
        if let Some(i) = idx {
            a.core.borrow_mut().data[i as usize].selected = c;
        }
    });
    ui.on_flip_row(|row| app().flip_row(row as usize));
    ui.on_start_job(|| app().start_job());
    ui.on_cancel_job(|| app().cancel_job());

    let dl = drop_log.clone();
    let weak = ui.as_weak();
    ui.on_drop_seen(move |what| {
        log_drop(&dl, &format!("slint DropArea: {what}"));
        if let Some(ui) = weak.upgrade() {
            ui.set_drop_text(format!("DropArea {what}").into());
        }
    });

    // Folder picker: async dialog, parented to the Slint window, polled by the Slint executor.
    let weak = ui.as_weak();
    ui.on_choose_folder(move || {
        let weak = weak.clone();
        let _ = slint::spawn_local(async move {
            let Some(ui) = weak.upgrade() else { return };
            let handle = ui.window().window_handle();
            let picked = rfd::AsyncFileDialog::new().set_title("Choose a folder").set_parent(&handle).pick_folder().await;
            if let Some(p) = picked {
                ui.set_folder_text(SharedString::from(p.path().display().to_string()));
            }
        });
    });

    // Operating-system drops: winit delivers them as window events; the Slint DropArea does not see them.
    {
        use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
        let weak = ui.as_weak();
        let dl = drop_log.clone();
        ui.window().on_winit_window_event(move |_w, ev| {
            match ev {
                winit::event::WindowEvent::DroppedFile(p) => {
                    log_drop(&dl, &format!("winit DroppedFile: {}", p.display()));
                    if let Some(ui) = weak.upgrade() {
                        ui.set_folder_text(SharedString::from(p.display().to_string()));
                        ui.set_drop_text("winit DroppedFile".into());
                    }
                }
                winit::event::WindowEvent::HoveredFile(p) => log_drop(&dl, &format!("winit HoveredFile: {}", p.display())),
                winit::event::WindowEvent::HoveredFileCancelled => log_drop(&dl, "winit HoveredFileCancelled"),
                _ => {}
            }
            EventResult::Propagate
        });
    }

    bench::install_frame_notifier(&ui);

    if let Some(n) = arg_value(&args, "--rows").and_then(|v| v.parse::<usize>().ok()) {
        a.load(n);
    }

    ui.show().unwrap();
    let t_shown = t_main.elapsed();
    if let Some(out) = bench_out {
        bench::start(ui.as_weak(), out, renderer, use_standard, t_main, t_shown, arg_value(&args, "--rows").and_then(|v| v.parse().ok()).unwrap_or(50_000));
    }
    slint::run_event_loop().unwrap();
}
