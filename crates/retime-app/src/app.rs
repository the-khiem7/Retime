//! The application: wires the window to the core. It owns the plan, the settings and the running
//! job, and reacts to the 50 ms timer that drains the worker (RTM-D28).

use crate::autotest::{AutoTest, Mode, Step};
use crate::jobs::{eta_from, format_bytes, format_clock, group, Bg};
use crate::logging;
use crate::model::TableModel;
use crate::settings::{AppPaths, Settings, StoredPattern};
use crate::table::{Column, DetailText, TableData, STATUS_FILTER_LABELS};
use crate::ui::{
    CandidateItem, Counts, DetailInfo, FieldItem, MainWindow, OutcomeItem, PatternItem, TestItem,
};
use retime_core::apply::{apply, ApplyOptions, ApplyReport, Outcome};
use retime_core::detect::{test_custom_pattern, DetectContext, ParsedDate};
use retime_core::engine::exiftool;
use retime_core::job::{ApplyJob, JobControl, Progress, Stage};
use retime_core::journal::{self, EntryStatus, UndoOptions, UndoReport};
use retime_core::kinds::Engine;
use retime_core::patterns::{CustomPattern, PatternSet};
use retime_core::pipeline::{plan_folder, PipelineOptions};
use retime_core::plan::{Plan, RowStatus};
use retime_core::report::Report;
use retime_core::scan::normalize_input_path;
use retime_core::time::{format_display, format_offset, zone_names, Zone};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How often the window drains the workers.
const TICK: Duration = Duration::from_millis(50);

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

fn model_of<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

type ScanOut = retime_core::Result<Plan>;
type UndoOut = retime_core::Result<UndoReport>;

struct ApplyRun {
    job: ApplyJob,
    plan: Plan,
    zone: Zone,
    dry: bool,
    started: Instant,
}

enum Job {
    Scan(Bg<ScanOut>, Zone),
    Apply(ApplyRun),
    Undo(Bg<UndoOut>),
    Recover(Bg<UndoOut>),
    Check(Bg<retime_core::Result<String>>),
}

/// What the confirm dialog will do when accepted.
enum Pending {
    Apply,
    Undo(String),
    Recover,
    DeleteTemps(Vec<PathBuf>),
}

/// What happens when the message dialog is closed.
#[derive(Clone)]
enum After {
    Nothing,
    Rescan,
    Quit,
    OfferTemps(Vec<PathBuf>),
}

#[derive(Clone)]
struct OutcomeData {
    name: String,
    status: String,
    kind: i32,
    message: String,
    failed: bool,
}

pub struct App {
    ui: Weak<MainWindow>,
    paths: AppPaths,
    settings: RefCell<Settings>,
    data: Rc<RefCell<TableData>>,
    model: Rc<TableModel>,
    outcome_rows: Rc<VecModel<OutcomeItem>>,
    zone_list: Vec<String>,
    system_zone: Option<Zone>,
    exiftool: RefCell<Option<PathBuf>>,
    job: RefCell<Option<Job>>,
    timer: Timer,
    current: Cell<Option<usize>>,
    outcomes: RefCell<Vec<OutcomeData>>,
    report: RefCell<Option<Report>>,
    pending: RefCell<Option<Pending>>,
    after: RefCell<After>,
    auto: RefCell<Option<AutoTest>>,
    folder: RefCell<Option<PathBuf>>,
    startup_folder: RefCell<Option<PathBuf>>,
    last_tick: Cell<Instant>,
    max_gap: Cell<Duration>,
    scan_started: Cell<Instant>,
}

impl App {
    pub fn new(
        ui: &MainWindow,
        paths: AppPaths,
        settings: Settings,
        startup_folder: Option<PathBuf>,
        auto: Option<AutoTest>,
    ) -> Rc<App> {
        let data = Rc::new(RefCell::new(TableData::empty()));
        let model = Rc::new(TableModel::new(data.clone()));
        let system_zone = Zone::system().ok();
        let mut zone_list = vec![format!(
            "System default ({})",
            system_zone.as_ref().map_or("unknown, using UTC", Zone::name)
        )];
        zone_list.extend(zone_names());
        let app = Rc::new(App {
            ui: ui.as_weak(),
            paths,
            settings: RefCell::new(settings),
            data,
            model,
            outcome_rows: Rc::new(VecModel::default()),
            zone_list,
            system_zone,
            exiftool: RefCell::new(None),
            job: RefCell::new(None),
            timer: Timer::default(),
            current: Cell::new(None),
            outcomes: RefCell::new(Vec::new()),
            report: RefCell::new(None),
            pending: RefCell::new(None),
            after: RefCell::new(After::Nothing),
            auto: RefCell::new(auto),
            folder: RefCell::new(None),
            startup_folder: RefCell::new(startup_folder),
            last_tick: Cell::new(Instant::now()),
            max_gap: Cell::new(Duration::ZERO),
            scan_started: Cell::new(Instant::now()),
        });
        app.init_ui(ui);
        app.wire(ui);
        let a = app.clone();
        app.timer.start(TimerMode::Repeated, TICK, move || a.tick());
        app.start_check();
        app
    }

    // ------------------------------------------------------------------------------------------
    // Setup

    fn init_ui(&self, ui: &MainWindow) {
        let s = self.settings.borrow().clone();
        ui.set_version(ss(retime_core::VERSION));
        ui.set_rows(ModelRc::from(self.model.clone()));
        ui.set_outcomes(ModelRc::from(self.outcome_rows.clone()));
        ui.set_status_filter_labels(model_of(STATUS_FILTER_LABELS.iter().map(ss).collect::<Vec<_>>()));
        ui.set_zone_names(model_of(self.zone_list.iter().map(ss).collect::<Vec<_>>()));
        ui.set_zone_index(self.zone_index_of(&s.zone));
        ui.set_zone_info(ss(self.zone_info(&self.current_zone())));
        ui.set_recursive(s.recursive);
        ui.set_kind_image(s.kind_image);
        ui.set_kind_video(s.kind_video);
        ui.set_kind_audio(s.kind_audio);
        ui.set_extensions(ss(&s.extensions));
        ui.set_set_file_times(s.set_file_times);
        ui.set_backup_original(s.backup_original);
        ui.set_include_hidden(s.include_hidden);
        ui.set_verbose_log(s.verbose_log);
        ui.set_data_dir(ss(self.paths.data_dir.display().to_string()));
        ui.set_folder_text(ss(&s.last_folder));
        ui.set_exiftool_text(ss(
            "ExifTool by Phil Harvey is bundled unmodified as a separate program under the Perl Artistic License or the GNU General Public License. Retime starts it only to read and write the files you pick.",
        ));
        self.refresh_counts();
        self.refresh_undo();
    }

    fn wire(self: &Rc<Self>, ui: &MainWindow) {
        let a = self.clone();
        ui.on_choose_folder(move || a.choose_folder());
        let a = self.clone();
        ui.on_open_path(move |t| a.open_text(&t));
        let a = self.clone();
        ui.on_rescan(move || a.rescan());
        let a = self.clone();
        ui.on_options_changed(move || a.options_changed(true));
        let a = self.clone();
        ui.on_zone_changed(move |i| a.zone_changed(i));
        let a = self.clone();
        ui.on_sort_by(move |c, asc| a.sort_by(c, asc));
        let a = self.clone();
        ui.on_row_clicked(move |i| a.set_current_view(i));
        let a = self.clone();
        ui.on_row_toggled(move |i| a.toggle_view_row(i));
        let a = self.clone();
        ui.on_move_current(move |d| a.move_current(d));
        let a = self.clone();
        ui.on_toggle_current(move || a.toggle_current());
        let a = self.clone();
        ui.on_unselect_current(move || a.unselect_current());
        let a = self.clone();
        ui.on_filter_changed(move |t, m, s| a.filter_changed(&t, m, usize::try_from(s).unwrap_or(0)));
        let a = self.clone();
        ui.on_select_all(move || a.selection(|d| d.select_shown()));
        let a = self.clone();
        ui.on_select_none(move || a.selection(|d| d.clear_shown()));
        let a = self.clone();
        ui.on_invert_selection(move || a.selection(|d| d.invert_shown()));
        let a = self.clone();
        ui.on_select_flagged(move || a.selection(|d| d.select_flagged()));
        let a = self.clone();
        ui.on_request_apply(move || a.request_apply(false));
        let a = self.clone();
        ui.on_request_dry_run(move || a.request_apply(true));
        let a = self.clone();
        ui.on_cancel_job(move || a.cancel_job());
        let a = self.clone();
        ui.on_confirm_accepted(move || a.confirm_accepted());
        let a = self.clone();
        ui.on_confirm_dismissed(move || a.confirm_dismissed());
        let a = self.clone();
        ui.on_message_closed(move || a.message_closed());
        let a = self.clone();
        ui.on_export_csv(move || a.export_csv());
        let a = self.clone();
        ui.on_undo_last(move || a.request_undo());
        let a = self.clone();
        ui.on_close_result(move || a.close_result());
        let a = self.clone();
        ui.on_failures_only_changed(move |_| a.fill_outcomes());
        let a = self.clone();
        ui.on_open_logs(move || a.open_logs());
        let a = self.clone();
        ui.on_settings_changed(move || a.settings_changed());
        let a = self.clone();
        ui.on_pattern_edited(move || a.pattern_edited());
        let a = self.clone();
        ui.on_add_pattern(move || a.add_pattern());
        let a = self.clone();
        ui.on_remove_pattern(move |i| a.remove_pattern(i));
        let a = self.clone();
        ui.on_open_patterns(move || a.open_patterns());

        // Closing the window during a job asks the job to stop first, so no file stays half written.
        let a = self.clone();
        ui.window().on_close_requested(move || {
            if a.job.borrow().is_some() {
                a.cancel_job();
                slint::CloseRequestResponse::KeepWindowShown
            } else {
                slint::CloseRequestResponse::HideWindow
            }
        });

        // Operating-system drops arrive as winit events; the Slint DropArea does not see them (S2).
        {
            use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
            let a = self.clone();
            ui.window().on_winit_window_event(move |_w, ev| {
                match ev {
                    winit::event::WindowEvent::DroppedFile(p) => {
                        a.set_drop_hover(false);
                        a.dropped(p.clone());
                    }
                    winit::event::WindowEvent::HoveredFile(_) => a.set_drop_hover(true),
                    winit::event::WindowEvent::HoveredFileCancelled => a.set_drop_hover(false),
                    _ => {}
                }
                EventResult::Propagate
            });
        }
    }

    fn set_drop_hover(&self, on: bool) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_drop_hover(on);
        }
    }

    fn ui(&self) -> Option<MainWindow> {
        self.ui.upgrade()
    }

    // ------------------------------------------------------------------------------------------
    // Start-up: the ExifTool self-check and the recovery prompt

    fn start_check(self: &Rc<Self>) {
        match exiftool::locate() {
            Ok(path) => {
                let p = path.clone();
                let bg = Bg::spawn("retime-exiftool-check", move |_| {
                    exiftool::check_version(&p).map(|()| p.display().to_string())
                });
                match bg {
                    Some(bg) => {
                        *self.exiftool.borrow_mut() = Some(path);
                        *self.job.borrow_mut() = Some(Job::Check(bg));
                    }
                    None => self.fatal("Retime could not start a background worker."),
                }
            }
            Err(e) => {
                tracing::error!("exiftool self-check failed: {e}");
                self.fatal(&format!(
                    "ExifTool was not found. Retime needs the folder \"exiftool\" (with exiftool.exe inside) next to retime.exe, and it never uses the PATH.\n\nReinstall or unpack the complete Retime package and start it again.\n\nDetail: {e}"
                ));
            }
        }
    }

    fn exiftool_checked(self: &Rc<Self>, result: retime_core::Result<String>) {
        match result {
            Ok(path) => {
                tracing::info!("exiftool {} ok at {path}", exiftool::PINNED_VERSION);
                if let Some(ui) = self.ui() {
                    ui.set_exiftool_text(ss(format!(
                        "ExifTool {} by Phil Harvey is bundled unmodified as a separate program in the exiftool folder, under the Perl Artistic License or the GNU General Public License. Retime starts it only to read and write the files you pick.",
                        exiftool::PINNED_VERSION
                    )));
                }
                self.after_start();
            }
            Err(e) => {
                tracing::error!("exiftool self-check failed: {e}");
                self.fatal(&format!(
                    "The bundled ExifTool does not work as expected.\n\n{e}\n\nReinstall or unpack the complete Retime package and start it again."
                ));
            }
        }
    }

    /// A message the program cannot go on after: the only button quits.
    fn fatal(&self, text: &str) {
        *self.after.borrow_mut() = After::Quit;
        self.message("Retime cannot start", text, "Quit");
        let mut auto = self.auto.borrow_mut();
        if let Some(t) = auto.as_mut() {
            t.error = Some(text.to_string());
        }
        drop(auto);
        self.auto_finish();
    }

    fn after_start(self: &Rc<Self>) {
        if self.auto.borrow().is_none() && self.pending_recovery() > 0 {
            let n = self.pending_recovery();
            self.ask(
                Pending::Recover,
                "An earlier run was interrupted",
                vec![
                    format!(
                        "{} file{} may be left half changed by a run that did not finish.",
                        group(n),
                        if n == 1 { "" } else { "s" }
                    ),
                    "Roll back restores every file to the values the journal recorded before it was touched. Nothing else is changed.".to_string(),
                ],
                "Roll back now",
                "Later",
            );
            return;
        }
        self.begin();
    }

    /// Opens the folder of the command line or the hook, once the start-up checks are done.
    fn begin(self: &Rc<Self>) {
        let mode = self.auto.borrow().as_ref().map(|t| t.mode);
        let folder = self.startup_folder.borrow_mut().take();
        if let Some(f) = folder {
            self.open_folder(f);
        } else if let Some(Mode::Dialog(name)) = mode {
            self.show_dialog_for_hook(name);
        } else if mode == Some(Mode::Empty) {
            self.auto_shot();
        }
    }

    fn pending_recovery(&self) -> usize {
        journal::list_runs(&self.paths.journal_dir)
            .map(|runs| runs.iter().map(|r| r.pending).sum())
            .unwrap_or(0)
    }

    // ------------------------------------------------------------------------------------------
    // Folder, options and settings

    fn choose_folder(self: &Rc<Self>) {
        let a = self.clone();
        let start = self.folder.borrow().clone();
        let _ = slint::spawn_local(async move {
            let Some(ui) = a.ui() else { return };
            let handle = ui.window().window_handle();
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title("Choose a folder")
                .set_parent(&handle);
            if let Some(dir) = start.filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(p) = dialog.pick_folder().await {
                a.open_folder(p.path().to_path_buf());
            }
        });
    }

    fn open_text(self: &Rc<Self>, text: &str) {
        let p = normalize_input_path(text);
        self.open_folder(p);
    }

    fn dropped(self: &Rc<Self>, path: PathBuf) {
        let folder = if path.is_dir() {
            path
        } else {
            path.parent().map(Path::to_path_buf).unwrap_or(path)
        };
        if self.job.borrow().is_some() {
            return;
        }
        self.open_folder(folder);
    }

    fn open_folder(self: &Rc<Self>, path: PathBuf) {
        if self.job.borrow().is_some() {
            return;
        }
        let Some(ui) = self.ui() else { return };
        if !path.is_dir() {
            ui.set_folder_error(ss(format!("\"{}\" is not a folder that exists.", path.display())));
            return;
        }
        ui.set_folder_error(ss(""));
        ui.set_folder_text(ss(path.display().to_string()));
        self.settings.borrow_mut().last_folder = path.display().to_string();
        self.save_settings();
        *self.folder.borrow_mut() = Some(path);
        self.start_scan();
    }

    fn rescan(self: &Rc<Self>) {
        if self.job.borrow().is_some() {
            return;
        }
        let typed = self.ui().map(|u| u.get_folder_text().to_string());
        // Copy the folder out first: a borrow inside the match scrutinee lives until the end
        // of the match, and `open_folder` below takes a mutable borrow of the same cell.
        let current = self.folder.borrow().clone();
        match (current.clone(), typed) {
            (_, Some(t)) if !t.trim().is_empty() && Some(normalize_input_path(&t)) != current => {
                self.open_text(&t);
            }
            (Some(f), _) => self.open_folder(f),
            _ => {}
        }
    }

    /// Reads the option controls into the settings.
    fn read_options(&self) {
        let Some(ui) = self.ui() else { return };
        let mut s = self.settings.borrow_mut();
        s.recursive = ui.get_recursive();
        s.kind_image = ui.get_kind_image();
        s.kind_video = ui.get_kind_video();
        s.kind_audio = ui.get_kind_audio();
        s.extensions = ui.get_extensions().to_string();
        s.set_file_times = ui.get_set_file_times();
        s.backup_original = ui.get_backup_original();
        s.include_hidden = ui.get_include_hidden();
        s.verbose_log = ui.get_verbose_log();
    }

    fn save_settings(&self) {
        if let Err(e) = self.settings.borrow().save(&self.paths.settings_file) {
            tracing::warn!("cannot save the settings: {e}");
        }
    }

    fn options_changed(self: &Rc<Self>, rescan: bool) {
        self.read_options();
        self.save_settings();
        if rescan && self.folder.borrow().is_some() && self.job.borrow().is_none() {
            self.start_scan();
        }
    }

    fn settings_changed(&self) {
        self.read_options();
        logging::set_verbose(self.settings.borrow().verbose_log);
        self.save_settings();
    }

    fn zone_index_of(&self, name: &str) -> i32 {
        if name.is_empty() {
            return 0;
        }
        self.zone_list
            .iter()
            .position(|n| n == name)
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(0)
    }

    fn zone_changed(self: &Rc<Self>, index: i32) {
        let name = usize::try_from(index)
            .ok()
            .filter(|&i| i > 0)
            .and_then(|i| self.zone_list.get(i).cloned())
            .unwrap_or_default();
        self.settings.borrow_mut().zone = name;
        if let Some(ui) = self.ui() {
            ui.set_zone_info(ss(self.zone_info(&self.current_zone())));
        }
        self.options_changed(true);
    }

    /// The zone of the settings: the named one, else the system zone, else UTC.
    fn current_zone(&self) -> Zone {
        let name = self.settings.borrow().zone.clone();
        if !name.is_empty() {
            if let Ok(z) = Zone::named(&name) {
                return z;
            }
        }
        self.system_zone.clone().unwrap_or_else(Zone::utc)
    }

    fn zone_info(&self, zone: &Zone) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
        match zone.offset_at(now) {
            Ok(off) => format!("{}  UTC{} now", zone.name(), format_offset(off)),
            Err(_) => zone.name().to_string(),
        }
    }

    // ------------------------------------------------------------------------------------------
    // Scan

    fn pipeline_options(&self) -> PipelineOptions {
        let s = self.settings.borrow().clone();
        let zone = self.current_zone();
        let mut opts = PipelineOptions::new(zone);
        opts.scan = s.scan_options();
        opts.set_file_times = s.set_file_times;
        opts.exiftool = self.exiftool.borrow().clone();
        match PatternSet::with_custom(&s.customs()) {
            Ok(set) => opts.patterns = set,
            Err(e) => {
                tracing::warn!("a saved custom pattern is invalid and was skipped: {e}");
            }
        }
        opts
    }

    fn start_scan(self: &Rc<Self>) {
        if self.job.borrow().is_some() {
            return;
        }
        let Some(root) = self.folder.borrow().clone() else {
            return;
        };
        self.read_options();
        let opts = self.pipeline_options();
        let zone = opts.zone.clone();
        tracing::info!("scan started: {}", root.display());
        let bg = Bg::spawn("retime-scan", move |ctl| plan_folder(&root, &opts, &ctl));
        let Some(bg) = bg else {
            self.show_error("Retime could not start a background worker.");
            return;
        };
        self.scan_started.set(Instant::now());
        *self.job.borrow_mut() = Some(Job::Scan(bg, zone));
        if let Some(ui) = self.ui() {
            ui.set_job_title(ss("Scanning the folder"));
            ui.set_job_current(ss(""));
            ui.set_job_text(ss("Looking for files..."));
            ui.set_job_indeterminate(true);
            ui.set_job_progress(0.0);
            ui.set_busy(true);
        }
    }

    fn scan_finished(self: &Rc<Self>, result: Result<ScanOut, ()>, zone: Zone) {
        self.set_idle();
        let elapsed = self.scan_started.get().elapsed();
        match result {
            Ok(Ok(plan)) => {
                tracing::info!(
                    "scan finished: {} rows in {} ms",
                    plan.rows.len(),
                    elapsed.as_millis()
                );
                self.current.set(None);
                self.data.borrow_mut().set_plan(plan, zone);
                self.refresh();
                self.auto_scan_done(elapsed);
            }
            Ok(Err(retime_core::Error::Cancelled)) => {
                tracing::info!("scan cancelled");
                self.refresh();
                if let Some(ui) = self.ui() {
                    ui.set_shown_text(ss("Scan cancelled."));
                }
            }
            Ok(Err(e)) => {
                tracing::error!("scan failed: {e}");
                self.show_error(&format!("The folder could not be scanned.\n\n{e}"));
                self.auto_fail(&format!("scan failed: {e}"));
            }
            Err(()) => {
                self.show_error("The scan ended without a result.");
                self.auto_fail("scan worker ended without a result");
            }
        }
    }

    // ------------------------------------------------------------------------------------------
    // Table interaction

    fn sort_by(&self, col: i32, asc: bool) {
        let sort = Column::from_index(col).map(|c| (c, asc));
        self.data.borrow_mut().set_sort(sort);
        self.refresh();
    }

    fn filter_changed(&self, text: &str, mismatched: bool, status: usize) {
        self.data.borrow_mut().set_filter(text, mismatched, status);
        self.refresh();
    }

    fn selection(&self, f: impl FnOnce(&mut TableData)) {
        f(&mut self.data.borrow_mut());
        self.refresh();
    }

    fn toggle_view_row(&self, view_row: i32) {
        let Ok(row) = usize::try_from(view_row) else {
            return;
        };
        let changed = self.data.borrow_mut().toggle(row).is_some();
        if changed {
            self.model.notify.row_changed(row);
            self.refresh_counts();
        }
    }

    fn set_current_view(&self, view_row: i32) {
        let plan_index = usize::try_from(view_row)
            .ok()
            .and_then(|r| self.data.borrow().plan_index(r));
        self.current.set(plan_index);
        if let Some(ui) = self.ui() {
            ui.set_current_row(if plan_index.is_some() { view_row } else { -1 });
        }
        self.update_detail();
    }

    fn move_current(&self, delta: i32) {
        let len = i32::try_from(self.data.borrow().view_len()).unwrap_or(0);
        if len == 0 {
            return;
        }
        let Some(ui) = self.ui() else { return };
        let cur = ui.get_current_row();
        let next = if cur < 0 {
            0
        } else {
            (cur + delta).clamp(0, len - 1)
        };
        self.set_current_view(next);
        // Keep the row inside the visible part of the list.
        let row_h = 34.0_f32;
        let top = next as f32 * row_h;
        let view_h = ui.get_list_h();
        let y = -ui.get_list_y();
        if top < y {
            ui.set_list_y(-top);
        } else if top + row_h > y + view_h {
            ui.set_list_y(-(top + row_h - view_h));
        }
    }

    fn toggle_current(&self) {
        let Some(ui) = self.ui() else { return };
        let cur = ui.get_current_row();
        if cur >= 0 {
            self.toggle_view_row(cur);
            self.update_detail();
        }
    }

    fn unselect_current(&self) {
        let Some(ui) = self.ui() else { return };
        let Ok(cur) = usize::try_from(ui.get_current_row()) else {
            return;
        };
        self.data.borrow_mut().set_selected(cur, false);
        self.model.notify.row_changed(cur);
        self.refresh_counts();
    }

    // ------------------------------------------------------------------------------------------
    // Refresh of the window from the table

    fn counts_of(plan: &Plan, selected: usize) -> Counts {
        let s = plan.summary();
        Counts {
            total: ss(group(s.total)),
            ok: ss(group(s.ok)),
            no_match: ss(group(s.no_match)),
            skipped: ss(group(s.skipped)),
            unsupported: ss(group(s.unsupported)),
            failed: ss(group(s.failed)),
            selected: ss(group(selected)),
            no_match_detail: ss(if s.no_match > 0 {
                format!(
                    "No match: {} no pattern, {} invalid date, {} out of range",
                    group(s.no_pattern),
                    group(s.invalid_date),
                    group(s.out_of_range)
                )
            } else {
                String::new()
            }),
        }
    }

    fn refresh_counts(&self) {
        let Some(ui) = self.ui() else { return };
        let d = self.data.borrow();
        let selected = d.selected_count();
        ui.set_counts(Self::counts_of(&d.plan, selected));
        ui.set_apply_count(i32::try_from(selected).unwrap_or(i32::MAX));
        let zone = if d.plan.rows.is_empty() {
            self.current_zone().name().to_string()
        } else {
            d.zone().name().to_string()
        };
        let mut text = format!(
            "{} of {} files shown   {} selected   zone {zone}",
            group(d.view_len()),
            group(d.plan.rows.len()),
            group(selected)
        );
        if !d.plan.scan_errors.is_empty() {
            text.push_str(&format!(
                "   {} item{} could not be read",
                group(d.plan.scan_errors.len()),
                if d.plan.scan_errors.len() == 1 { "" } else { "s" }
            ));
        }
        ui.set_shown_text(ss(text));
    }

    /// Redraws everything that depends on the view: the table, the counters and the detail.
    fn refresh(&self) {
        let Some(ui) = self.ui() else { return };
        {
            let d = self.data.borrow();
            ui.set_has_plan(!d.plan.rows.is_empty() || self.folder.borrow().is_some());
            let (col, asc) = d.sort().map_or((-1, true), |(c, a)| (c as i32, a));
            ui.set_sort_col(col);
            ui.set_sort_asc(asc);
            let pos = self
                .current
                .get()
                .and_then(|p| d.view_position(p))
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(-1);
            ui.set_current_row(pos);
            if pos < 0 {
                self.current.set(None);
            }
        }
        self.model.notify.reset();
        self.refresh_counts();
        self.update_detail();
    }

    fn detail_info(
        &self,
        d: &DetailText,
        status: &str,
        kind: i32,
        fields: Vec<FieldItem>,
        extra: &str,
    ) -> DetailInfo {
        let mut warnings = d.warnings.clone();
        if !extra.is_empty() {
            if !warnings.is_empty() {
                warnings.push('\n');
            }
            warnings.push_str(extra);
        }
        DetailInfo {
            has_row: true,
            name: ss(&d.name),
            folder: ss(&d.folder),
            reason: ss(&d.reason),
            engine: ss(&d.engine),
            warnings: ss(warnings),
            status: ss(status),
            status_kind: kind,
            candidates: model_of(
                d.candidates
                    .iter()
                    .map(|c| CandidateItem {
                        pattern: ss(&c.pattern),
                        matched: ss(&c.matched),
                        result: ss(&c.result),
                        winner: c.winner,
                    })
                    .collect(),
            ),
            fields: model_of(fields),
        }
    }

    fn update_detail(&self) {
        let Some(ui) = self.ui() else { return };
        let Some(plan_index) = self.current.get() else {
            ui.set_detail(DetailInfo::default());
            return;
        };
        let (view_row, detail, text, fields_plan) = {
            let d = self.data.borrow();
            let Some(v) = d.view_position(plan_index) else {
                ui.set_detail(DetailInfo::default());
                return;
            };
            let Some(detail) = d.detail(v) else { return };
            let row = &d.plan.rows[plan_index];
            let t = d.row_text(v);
            let mut one = row.clone();
            one.selected = row.selectable;
            let plan = Plan {
                rows: vec![one],
                scan_errors: Vec::new(),
                zone_name: d.plan.zone_name.clone(),
            };
            (v, detail, t, (row.selectable, plan, d.zone().clone()))
        };
        let _ = view_row;
        let Some(text) = text else { return };
        let (selectable, plan, zone) = fields_plan;
        let mut fields = Vec::new();
        let mut extra = String::new();
        if selectable {
            let mut o = ApplyOptions::new(zone);
            o.dry_run = true;
            o.set_file_times = self.settings.borrow().set_file_times;
            o.exiftool = self.exiftool.borrow().clone();
            match apply(&plan, &o, &JobControl::new()) {
                Ok(rep) => {
                    if let Some(f) = rep.outcomes.first() {
                        fields = f
                            .fields
                            .iter()
                            .map(|(n, old, new)| FieldItem {
                                field: ss(n),
                                old: ss(old),
                                new: ss(new),
                            })
                            .collect();
                        if let Outcome::Failed(reason) = &f.outcome {
                            extra = format!("Cannot be written: {reason}");
                        }
                    }
                }
                Err(e) => extra = format!("Cannot be checked: {e}"),
            }
        }
        ui.set_detail(self.detail_info(&detail, &text.status, text.status_kind, fields, &extra));
    }

    // ------------------------------------------------------------------------------------------
    // Dialogs

    fn message(&self, title: &str, body: &str, button: &str) {
        if let Some(ui) = self.ui() {
            ui.set_message_title(ss(title));
            ui.set_message_body(ss(body));
            ui.set_message_button(ss(button));
            ui.set_dialog(ss("message"));
        }
    }

    fn show_error(&self, body: &str) {
        *self.after.borrow_mut() = After::Nothing;
        self.message("Something went wrong", body, "Close");
    }

    fn message_closed(self: &Rc<Self>) {
        if let Some(ui) = self.ui() {
            ui.set_dialog(ss(""));
        }
        let after = std::mem::replace(&mut *self.after.borrow_mut(), After::Nothing);
        match after {
            After::Nothing => {}
            After::Rescan => self.rescan(),
            After::Quit => {
                let _ = slint::quit_event_loop();
            }
            After::OfferTemps(temps) => self.ask(
                Pending::DeleteTemps(temps.clone()),
                "Delete leftover temporary files?",
                vec![
                    format!(
                        "{} temporary file{} from an interrupted run {} still on disk.",
                        group(temps.len()),
                        if temps.len() == 1 { "" } else { "s" },
                        if temps.len() == 1 { "is" } else { "are" }
                    ),
                    "They are copies Retime made beside your files. The originals are intact. Deleting them frees the space.".to_string(),
                ],
                "Delete them",
                "Keep them",
            ),
        }
    }

    fn ask(&self, pending: Pending, title: &str, lines: Vec<String>, ok: &str, cancel: &str) {
        *self.pending.borrow_mut() = Some(pending);
        if let Some(ui) = self.ui() {
            ui.set_confirm_title(ss(title));
            ui.set_confirm_lines(model_of(lines.iter().map(ss).collect::<Vec<_>>()));
            ui.set_confirm_ok(ss(ok));
            ui.set_confirm_cancel(ss(cancel));
            ui.set_dialog(ss("confirm"));
        }
    }

    fn confirm_dismissed(self: &Rc<Self>) {
        if let Some(ui) = self.ui() {
            ui.set_dialog(ss(""));
        }
        let p = self.pending.borrow_mut().take();
        // A dismissed recovery prompt still lets the program go on.
        if matches!(p, Some(Pending::Recover)) {
            self.begin();
        }
    }

    fn confirm_accepted(self: &Rc<Self>) {
        if let Some(ui) = self.ui() {
            ui.set_dialog(ss(""));
        }
        let p = self.pending.borrow_mut().take();
        match p {
            Some(Pending::Apply) => self.start_apply(false),
            Some(Pending::Undo(id)) => self.start_undo(id),
            Some(Pending::Recover) => self.start_recover(),
            Some(Pending::DeleteTemps(paths)) => {
                let n = journal::remove_stale_temps(&paths);
                tracing::info!("deleted {n} stale temporary files");
                self.begin();
            }
            None => {}
        }
    }

    // ------------------------------------------------------------------------------------------
    // Apply

    fn apply_options(&self, dry: bool) -> ApplyOptions {
        let s = self.settings.borrow();
        let mut o = ApplyOptions::new(self.data.borrow().zone().clone());
        o.set_file_times = s.set_file_times;
        o.backup_original = s.backup_original;
        o.dry_run = dry;
        o.journal_dir = Some(self.paths.journal_dir.clone());
        o.exiftool = self.exiftool.borrow().clone();
        o
    }

    fn request_apply(self: &Rc<Self>, dry: bool) {
        if self.job.borrow().is_some() {
            return;
        }
        let (n, plan_zone, engines, space) = {
            let d = self.data.borrow();
            let n = d.selected_count();
            let mut counts = [0usize; 4];
            for r in d.plan.rows.iter().filter(|r| r.will_write()) {
                let i = match r.engine {
                    Engine::ExifTool => 0,
                    Engine::QuickTime => 1,
                    Engine::Audio | Engine::AudioAndQuickTime => 2,
                    Engine::FileTimesOnly => 3,
                };
                counts[i] += 1;
            }
            let space = retime_core::apply::space_warnings(&d.plan, &self.apply_options(dry));
            (n, d.zone().clone(), counts, space)
        };
        if n == 0 {
            return;
        }
        if dry {
            self.start_apply(true);
            return;
        }
        let s = self.settings.borrow().clone();
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let mut lines = vec![format!("{} file{} will be changed.", group(n), plural(n))];
        if engines[0] > 0 {
            lines.push(format!(
                "{} image{}: dates written through ExifTool to a temporary copy that is checked and then swapped in.",
                group(engines[0]),
                plural(engines[0])
            ));
        }
        if engines[1] > 0 {
            lines.push(format!(
                "{} movie{}: dates patched in place; the file size never changes.",
                group(engines[1]),
                plural(engines[1])
            ));
        }
        if engines[2] > 0 {
            lines.push(format!(
                "{} audio file{}: the tag date is rewritten.",
                group(engines[2]),
                plural(engines[2])
            ));
        }
        if engines[3] > 0 {
            lines.push(format!(
                "{} file{}: file times only, no metadata writer exists for the format.",
                group(engines[3]),
                plural(engines[3])
            ));
        }
        lines.push(format!("Time zone: {}.", self.zone_info(&plan_zone)));
        lines.push(
            if s.set_file_times {
                "File times: created, modified and accessed are set to the name date."
            } else {
                "File times: left as they are."
            }
            .to_string(),
        );
        lines.push(
            if s.backup_original {
                "Each original is first copied beside it as name_original.ext."
            } else {
                "No _original copy; the journal alone restores the old values."
            }
            .to_string(),
        );
        lines.extend(space);
        lines.push("A journal is saved, so you can undo this run.".to_string());
        self.ask(
            Pending::Apply,
            &format!("Apply to {} file{}?", group(n), plural(n)),
            lines,
            &format!("Apply {} file{}", group(n), plural(n)),
            "Cancel",
        );
    }

    fn start_apply(self: &Rc<Self>, dry: bool) {
        if self.job.borrow().is_some() {
            return;
        }
        let opts = self.apply_options(dry);
        let zone = opts.zone.clone();
        let plan = self.data.borrow().plan.clone();
        let job = ApplyJob::start(plan.clone(), opts);
        tracing::info!("apply started: dry_run={dry}, {} selected", plan.selected_count());
        *self.job.borrow_mut() = Some(Job::Apply(ApplyRun {
            job,
            plan,
            zone,
            dry,
            started: Instant::now(),
        }));
        if let Some(ui) = self.ui() {
            ui.set_job_title(ss(if dry { "Dry run" } else { "Applying dates" }));
            ui.set_job_current(ss(""));
            ui.set_job_text(ss("Starting..."));
            ui.set_job_indeterminate(true);
            ui.set_job_progress(0.0);
            ui.set_busy(true);
        }
    }

    fn apply_progress(self: &Rc<Self>, p: &Progress) {
        let progress_shot = p.stage == Stage::Apply
            && p.total > 0
            && p.done * 10 >= p.total
            && self
                .auto
                .borrow()
                .as_ref()
                .is_some_and(|t| t.mode == Mode::Progress);
        if progress_shot {
            self.auto_shot();
        }
        let Some(ui) = self.ui() else { return };
        ui.set_job_indeterminate(p.total == 0);
        if p.total > 0 {
            let frac = if p.bytes_total > 0 {
                p.bytes_done as f32 / p.bytes_total as f32
            } else {
                p.done as f32 / p.total as f32
            };
            ui.set_job_progress(frac.clamp(0.0, 1.0));
        }
        ui.set_job_current(ss(p.current.clone().unwrap_or_default()));
        let mut text = format!("{} of {} files", group(p.done), group(p.total));
        if p.bytes_total > 0 {
            text.push_str(&format!(
                "   {} of {}",
                format_bytes(p.bytes_done),
                format_bytes(p.bytes_total)
            ));
        }
        text.push_str(&format!("   elapsed {}", format_clock(p.elapsed)));
        if let Some(eta) = p.eta() {
            text.push_str(&format!("   about {} left", format_clock(eta)));
        }
        ui.set_job_text(ss(text));
    }

    fn mark_finished_files(&self, files: &[retime_core::apply::FileOutcome], dry: bool) {
        if dry || files.is_empty() {
            return;
        }
        for f in files {
            let status = match f.outcome {
                Outcome::Written => RowStatus::Written,
                Outcome::Skipped => RowStatus::Skipped,
                Outcome::Unsupported => RowStatus::Unsupported,
                Outcome::Failed(_) => RowStatus::Failed,
                Outcome::Cancelled => RowStatus::Cancelled,
            };
            let pos = {
                let mut d = self.data.borrow_mut();
                if let Some(r) = d.plan.rows.get_mut(f.index) {
                    r.status = status;
                }
                d.view_position(f.index)
            };
            if let Some(p) = pos {
                self.model.notify.row_changed(p);
            }
        }
    }

    fn apply_finished(self: &Rc<Self>, run: ApplyRun) {
        let ApplyRun {
            job,
            plan,
            zone,
            dry,
            started,
        } = run;
        let result = job.wait();
        self.set_idle();
        match result {
            Ok(report) => {
                let rep = Report::from_run(&plan, &report, &zone);
                tracing::info!(
                    "apply finished: dry_run={dry} written={} failed={} cancelled={} in {} ms",
                    report.written(),
                    report.failed(),
                    report.cancelled,
                    started.elapsed().as_millis()
                );
                if !dry {
                    let mut d = self.data.borrow_mut();
                    report.apply_to_plan(&mut d.plan);
                    for o in &report.outcomes {
                        if o.outcome == Outcome::Written {
                            if let Some(r) = d.plan.rows.get_mut(o.index) {
                                r.selected = false;
                                r.selectable = false;
                            }
                        }
                    }
                }
                self.show_result(&rep, &report);
                self.refresh();
                self.refresh_undo();
                self.auto_apply_done(&report, &rep, started.elapsed());
                *self.report.borrow_mut() = Some(rep);
            }
            Err(e) => {
                tracing::error!("apply failed: {e}");
                self.show_error(&format!("The run could not start.\n\n{e}"));
                self.auto_fail(&format!("apply failed: {e}"));
            }
        }
    }

    fn show_result(&self, rep: &Report, run: &ApplyReport) {
        let Some(ui) = self.ui() else { return };
        let c = &rep.counters;
        ui.set_result_title(ss(rep.updated_line()));
        let mut sub = if rep.dry_run {
            "Nothing was written. This is what Apply would do with the selected files.".to_string()
        } else if run.cancelled {
            "The run was cancelled. Files not reached are marked Cancelled and are unchanged.".to_string()
        } else {
            "Every change is journaled. Undo this run puts the previous values back.".to_string()
        };
        if c.scan_errors > 0 {
            sub.push_str(&format!(
                "  {} item{} could not be read during the scan and are listed in the CSV.",
                group(c.scan_errors),
                if c.scan_errors == 1 { "" } else { "s" }
            ));
        }
        ui.set_result_subtitle(ss(sub));
        ui.set_result_hint(ss(rep.parse_hint().unwrap_or_default()));
        ui.set_result_dry_run(rep.dry_run);
        ui.set_result_counts(Counts {
            total: ss(group(c.total)),
            ok: ss(group(c.written)),
            no_match: ss(group(c.no_match)),
            skipped: ss(group(c.skipped)),
            unsupported: ss(group(c.unsupported)),
            failed: ss(group(c.failed)),
            selected: ss(""),
            no_match_detail: ss(""),
        });
        let data: Vec<OutcomeData> = run
            .outcomes
            .iter()
            .map(|o| {
                let name = o.path.file_name().map_or_else(
                    || o.path.display().to_string(),
                    |n| n.to_string_lossy().to_string(),
                );
                let (status, kind, message) = match &o.outcome {
                    Outcome::Written if run.dry_run => ("Would write".to_string(), 6, fields_text(o)),
                    Outcome::Written => {
                        let mut m = fields_text(o);
                        if !o.warnings.is_empty() {
                            m = format!("{} {m}", o.warnings.join(" "));
                        }
                        ("Written".to_string(), 4, m)
                    }
                    Outcome::Failed(r) => ("Failed".to_string(), 5, r.clone()),
                    Outcome::Skipped => ("Skipped".to_string(), 0, String::new()),
                    Outcome::Unsupported => ("Unsupported".to_string(), 3, String::new()),
                    Outcome::Cancelled => ("Cancelled".to_string(), 0, "Not started".to_string()),
                };
                OutcomeData {
                    name,
                    status,
                    kind,
                    message,
                    failed: matches!(o.outcome, Outcome::Failed(_)),
                }
            })
            .collect();
        let has_failures = data.iter().any(|d| d.failed);
        *self.outcomes.borrow_mut() = data;
        ui.set_failures_only(has_failures);
        self.fill_outcomes();
        ui.set_page(ss("result"));
    }

    fn fill_outcomes(&self) {
        let only = self.ui().is_some_and(|u| u.get_failures_only());
        let items: Vec<OutcomeItem> = self
            .outcomes
            .borrow()
            .iter()
            .filter(|o| !only || o.failed)
            .map(|o| OutcomeItem {
                name: ss(&o.name),
                status: ss(&o.status),
                status_kind: o.kind,
                message: ss(&o.message),
            })
            .collect();
        self.outcome_rows.set_vec(items);
    }

    fn close_result(&self) {
        if let Some(ui) = self.ui() {
            ui.set_page(ss("table"));
        }
    }

    fn export_csv(self: &Rc<Self>) {
        let Some(rep) = self.report.borrow().clone() else {
            return;
        };
        let a = self.clone();
        let name = format!(
            "retime-report-{}.csv",
            rep.run_id.clone().unwrap_or_else(|| "dry-run".to_string())
        );
        let start = self.folder.borrow().clone();
        let _ = slint::spawn_local(async move {
            let Some(ui) = a.ui() else { return };
            let handle = ui.window().window_handle();
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_title("Export the report as CSV")
                .set_file_name(name)
                .add_filter("CSV", &["csv"])
                .set_parent(&handle);
            if let Some(dir) = start.filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(f) = dialog.save_file().await {
                match rep.write_csv(f.path()) {
                    Ok(()) => tracing::info!("csv written: {}", f.path().display()),
                    Err(e) => a.show_error(&format!("The CSV file could not be written.\n\n{e}")),
                }
            }
        });
    }

    // ------------------------------------------------------------------------------------------
    // Undo and recovery

    /// The newest run that still has files to restore: its id, the file count and its start.
    fn latest_undoable(&self) -> Option<(String, usize, i64)> {
        let runs = journal::list_runs(&self.paths.journal_dir).ok()?;
        for run in runs.iter().rev() {
            let file = self.paths.journal_dir.join(format!("{}.jsonl", run.run_id));
            let log = journal::read_log(&file).ok()?;
            let done = log
                .entries
                .iter()
                .filter(|e| e.status == EntryStatus::Done)
                .count();
            if done > 0 {
                return Some((run.run_id.clone(), done, run.started));
            }
        }
        None
    }

    fn refresh_undo(&self) {
        let Some(ui) = self.ui() else { return };
        match self.latest_undoable() {
            Some((id, n, started)) => {
                ui.set_can_undo(true);
                let when = retime_core::time::utc_wall(started)
                    .map(format_display)
                    .unwrap_or_default();
                ui.set_undo_text(ss(format!(
                    "Last run: {} file{} changed at {when} UTC ({id})",
                    group(n),
                    if n == 1 { "" } else { "s" }
                )));
            }
            None => {
                ui.set_can_undo(false);
                ui.set_undo_text(ss("No run to undo."));
            }
        }
    }

    fn request_undo(self: &Rc<Self>) {
        if self.job.borrow().is_some() {
            return;
        }
        let Some((id, n, started)) = self.latest_undoable() else {
            self.show_error("There is no run to undo.");
            return;
        };
        let when = retime_core::time::utc_wall(started)
            .map(format_display)
            .unwrap_or_default();
        self.ask(
            Pending::Undo(id.clone()),
            "Undo the last run?",
            vec![
                format!(
                    "{} file{} changed at {when} UTC will get back the dates they had before that run.",
                    group(n),
                    if n == 1 { "" } else { "s" }
                ),
                "A file that was edited after the run is left alone and reported.".to_string(),
                format!("Run {id}"),
            ],
            "Undo the run",
            "Cancel",
        );
    }

    fn undo_options(&self) -> UndoOptions {
        UndoOptions {
            journal_dir: Some(self.paths.journal_dir.clone()),
            exiftool: self.exiftool.borrow().clone(),
        }
    }

    fn start_undo(self: &Rc<Self>, run_id: String) {
        let opts = self.undo_options();
        tracing::info!("undo started: {run_id}");
        let bg = Bg::spawn("retime-undo", move |ctl| journal::undo_with(&opts, &run_id, &ctl));
        let Some(bg) = bg else {
            self.show_error("Retime could not start a background worker.");
            return;
        };
        *self.job.borrow_mut() = Some(Job::Undo(bg));
        self.busy_ui("Restoring the previous dates");
    }

    fn start_recover(self: &Rc<Self>) {
        let opts = self.undo_options();
        tracing::info!("recovery started");
        let bg = Bg::spawn("retime-recover", move |ctl| journal::recover_with(&opts, &ctl));
        let Some(bg) = bg else {
            self.show_error("Retime could not start a background worker.");
            return;
        };
        *self.job.borrow_mut() = Some(Job::Recover(bg));
        self.busy_ui("Rolling back the interrupted run");
    }

    fn busy_ui(&self, title: &str) {
        if let Some(ui) = self.ui() {
            ui.set_job_title(ss(title));
            ui.set_job_current(ss(""));
            ui.set_job_text(ss("Working..."));
            ui.set_job_indeterminate(true);
            ui.set_busy(true);
        }
    }

    fn undo_finished(self: &Rc<Self>, result: Result<UndoOut, ()>, recovery: bool) {
        self.set_idle();
        self.refresh_undo();
        match result {
            Ok(Ok(rep)) => {
                tracing::info!(
                    "{} finished: restored={} skipped={} failed={}",
                    if recovery { "recovery" } else { "undo" },
                    rep.restored,
                    rep.skipped,
                    rep.failed.len()
                );
                self.auto_undo_done(&rep);
                if self.auto.borrow().is_some() {
                    return;
                }
                let mut text = format!(
                    "{} file{} restored, {} skipped.",
                    group(rep.restored),
                    if rep.restored == 1 { "" } else { "s" },
                    group(rep.skipped)
                );
                if !rep.failed.is_empty() {
                    text.push_str(&format!("\n\n{} could not be restored:", group(rep.failed.len())));
                    for (p, why) in rep.failed.iter().take(6) {
                        text.push_str(&format!("\n{}: {why}", p.display()));
                    }
                }
                *self.after.borrow_mut() = if !rep.stale_temps.is_empty() && recovery {
                    After::OfferTemps(rep.stale_temps.clone())
                } else if recovery {
                    After::Nothing
                } else {
                    After::Rescan
                };
                if recovery && rep.stale_temps.is_empty() {
                    // Continue with the folder of the command line after the message.
                    *self.after.borrow_mut() = After::Nothing;
                }
                self.close_result();
                self.message(
                    if recovery {
                        "Rollback finished"
                    } else {
                        "Undo finished"
                    },
                    &text,
                    "OK",
                );
            }
            Ok(Err(e)) => {
                tracing::error!("undo failed: {e}");
                self.show_error(&format!("The run could not be undone.\n\n{e}"));
                self.auto_fail(&format!("undo failed: {e}"));
            }
            Err(()) => self.show_error("The undo ended without a result."),
        }
    }

    // ------------------------------------------------------------------------------------------
    // Custom patterns (DET-9)

    fn open_patterns(self: &Rc<Self>) {
        let Some(ui) = self.ui() else { return };
        self.fill_patterns();
        ui.set_dialog(ss("patterns"));
        self.pattern_edited();
    }

    fn fill_patterns(&self) {
        let Some(ui) = self.ui() else { return };
        let items: Vec<PatternItem> = self
            .settings
            .borrow()
            .custom_patterns
            .iter()
            .map(|p| PatternItem {
                label: ss(&p.label),
                body: ss(&p.body),
            })
            .collect();
        ui.set_custom_patterns(model_of(items));
    }

    /// Live test of the pattern being typed against the selected names (DET-9).
    fn pattern_edited(&self) {
        let Some(ui) = self.ui() else { return };
        let body = ui.get_pattern_body().to_string();
        let extra = ui.get_pattern_sample().to_string();
        let mut names: Vec<String> = Vec::new();
        let caption;
        {
            let d = self.data.borrow();
            let selected: Vec<String> = d
                .plan
                .rows
                .iter()
                .filter(|r| r.will_write())
                .take(200)
                .map(|r| r.file.name.clone())
                .collect();
            if selected.is_empty() {
                names.extend(d.plan.rows.iter().take(50).map(|r| r.file.name.clone()));
                caption = format!("LIVE TEST AGAINST THE FIRST {} NAMES", names.len());
            } else {
                caption = format!("LIVE TEST AGAINST {} SELECTED NAMES", selected.len());
                names = selected;
            }
        }
        if !extra.trim().is_empty() {
            names.insert(0, extra.trim().to_string());
        }
        ui.set_test_caption(ss(caption));
        if body.trim().is_empty() {
            ui.set_pattern_error(ss(""));
            ui.set_test_results(model_of(Vec::<TestItem>::new()));
            return;
        }
        let custom = CustomPattern::new("custom-test", "test", body);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        match test_custom_pattern(&custom, &refs, &DetectContext::default()) {
            Ok(results) => {
                ui.set_pattern_error(ss(""));
                let zone = self.current_zone();
                let items = results
                    .into_iter()
                    .map(|r| {
                        let (text, ok) = match r.outcome {
                            Ok(ParsedDate::Local(w)) => (format_display(w), true),
                            Ok(ParsedDate::Instant(t)) => (
                                zone.local(t)
                                    .map_or_else(|_| format!("epoch {t}"), |l| format_display(l.wall)),
                                true,
                            ),
                            Ok(ParsedDate::DateOnly(d)) => (format!("{d} (date only)"), true),
                            Err(retime_core::detect::FailReason::NoPattern) => {
                                ("no match".to_string(), false)
                            }
                            Err(retime_core::detect::FailReason::InvalidDate) => {
                                ("invalid date".to_string(), false)
                            }
                            Err(retime_core::detect::FailReason::OutOfRange) => {
                                ("out of range".to_string(), false)
                            }
                        };
                        TestItem {
                            name: ss(r.name),
                            result: ss(text),
                            ok,
                        }
                    })
                    .collect::<Vec<_>>();
                ui.set_test_results(model_of(items));
            }
            Err(e) => {
                ui.set_pattern_error(ss(e.to_string()));
                ui.set_test_results(model_of(Vec::<TestItem>::new()));
            }
        }
    }

    fn add_pattern(self: &Rc<Self>) {
        let Some(ui) = self.ui() else { return };
        let label = ui.get_pattern_label().to_string();
        let body = ui.get_pattern_body().to_string();
        let slug: String = label
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let mut id = format!("custom-{}", slug.trim_matches('-'));
        {
            let s = self.settings.borrow();
            let mut n = 2;
            while s.custom_patterns.iter().any(|p| p.id == id) || PatternSet::builtin().get(&id).is_some() {
                id = format!("custom-{}-{n}", slug.trim_matches('-'));
                n += 1;
            }
        }
        let stored = StoredPattern { id, label, body };
        let mut all = self.settings.borrow().customs();
        all.push(stored.to_custom());
        if let Err(e) = PatternSet::with_custom(&all) {
            ui.set_pattern_error(ss(e.to_string()));
            return;
        }
        self.settings.borrow_mut().custom_patterns.push(stored);
        self.save_settings();
        ui.set_pattern_label(ss(""));
        ui.set_pattern_body(ss(""));
        ui.set_pattern_sample(ss(""));
        self.fill_patterns();
        self.pattern_edited();
        self.after_pattern_change();
    }

    fn remove_pattern(self: &Rc<Self>, index: i32) {
        let Ok(i) = usize::try_from(index) else { return };
        {
            let mut s = self.settings.borrow_mut();
            if i < s.custom_patterns.len() {
                s.custom_patterns.remove(i);
            }
        }
        self.save_settings();
        self.fill_patterns();
        self.after_pattern_change();
    }

    /// A new pattern set changes detection, so the folder is scanned again.
    fn after_pattern_change(self: &Rc<Self>) {
        if self.folder.borrow().is_some() && self.job.borrow().is_none() {
            if let Some(ui) = self.ui() {
                ui.set_dialog(ss(""));
            }
            self.start_scan();
        }
    }

    fn open_logs(&self) {
        let _ = std::fs::create_dir_all(&self.paths.logs_dir);
        let _ = std::process::Command::new("explorer.exe")
            .arg(&self.paths.logs_dir)
            .spawn();
    }

    // ------------------------------------------------------------------------------------------
    // Jobs: cancel, tick and the idle state

    fn cancel_job(&self) {
        let job = self.job.borrow();
        match job.as_ref() {
            Some(Job::Scan(bg, _)) => bg.control.cancel(),
            Some(Job::Undo(bg)) | Some(Job::Recover(bg)) => bg.control.cancel(),
            Some(Job::Apply(run)) => run.job.cancel(),
            Some(Job::Check(_)) | None => return,
        }
        if let Some(ui) = self.ui() {
            ui.set_job_text(ss("Cancelling after the file in hand..."));
        }
    }

    fn set_idle(&self) {
        if let Some(ui) = self.ui() {
            ui.set_busy(false);
        }
    }

    fn scan_progress(&self, p: &Progress, started: Instant) {
        let Some(ui) = self.ui() else { return };
        match p.stage {
            Stage::Scan => {
                ui.set_job_title(ss("Scanning the folder"));
                ui.set_job_indeterminate(true);
                ui.set_job_text(ss(format!("{} files found", group(p.done))));
            }
            Stage::Read => {
                ui.set_job_title(ss("Reading the dates stored in the files"));
                ui.set_job_indeterminate(p.total == 0);
                if p.total > 0 {
                    ui.set_job_progress((p.done as f32 / p.total as f32).clamp(0.0, 1.0));
                }
                let mut text = format!("{} of {} files", group(p.done), group(p.total));
                if let Some(eta) = eta_from(p.done, p.total, started.elapsed()) {
                    text.push_str(&format!("   about {} left", format_clock(eta)));
                }
                ui.set_job_text(ss(text));
            }
            Stage::Plan | Stage::Apply => {
                ui.set_job_title(ss("Building the preview"));
                ui.set_job_indeterminate(true);
                ui.set_job_text(ss(format!("{} files", group(p.total))));
            }
        }
        ui.set_job_current(ss(p.current.clone().unwrap_or_default()));
    }

    /// The 50 ms timer: drains the active worker into the window.
    fn tick(self: &Rc<Self>) {
        let now = Instant::now();
        let gap = now.duration_since(self.last_tick.replace(now));
        if gap > self.max_gap.get() {
            self.max_gap.set(gap);
        }
        enum Done {
            Nothing,
            Scan(Result<ScanOut, ()>, Zone),
            Apply,
            Undo(Result<UndoOut, ()>),
            Recover(Result<UndoOut, ()>),
            Check(Result<retime_core::Result<String>, ()>),
        }
        let done = {
            let job = self.job.borrow();
            match job.as_ref() {
                None => Done::Nothing,
                Some(Job::Scan(bg, zone)) => {
                    if let Some(p) = bg.latest() {
                        self.scan_progress(&p, bg.started);
                    }
                    bg.try_result()
                        .map_or(Done::Nothing, |r| Done::Scan(r, zone.clone()))
                }
                Some(Job::Apply(run)) => {
                    let batch = run.job.poll();
                    if let Some(p) = &batch.progress {
                        self.apply_progress(p);
                    }
                    self.mark_finished_files(&batch.files, run.dry);
                    if batch.finished {
                        Done::Apply
                    } else {
                        Done::Nothing
                    }
                }
                Some(Job::Undo(bg)) => {
                    if let Some(p) = bg.latest() {
                        self.apply_progress(&p);
                    }
                    bg.try_result().map_or(Done::Nothing, Done::Undo)
                }
                Some(Job::Recover(bg)) => bg.try_result().map_or(Done::Nothing, Done::Recover),
                Some(Job::Check(bg)) => bg.try_result().map_or(Done::Nothing, Done::Check),
            }
        };
        if matches!(done, Done::Nothing) {
            return;
        }
        let finished = self.job.borrow_mut().take();
        match (done, finished) {
            (Done::Scan(r, zone), _) => self.scan_finished(r, zone),
            (Done::Apply, Some(Job::Apply(run))) => self.apply_finished(run),
            (Done::Undo(r), _) => self.undo_finished(r, false),
            (Done::Recover(r), _) => self.undo_finished(r, true),
            (Done::Check(Ok(r)), _) => self.exiftool_checked(r),
            (Done::Check(Err(())), _) => self.fatal("The ExifTool check ended without a result."),
            _ => {}
        }
    }

    // ------------------------------------------------------------------------------------------
    // The test hook

    fn auto_active(&self) -> bool {
        self.auto.borrow().is_some()
    }

    fn auto_fail(&self, why: &str) {
        let mut a = self.auto.borrow_mut();
        if let Some(t) = a.as_mut() {
            t.error = Some(why.to_string());
        }
        drop(a);
        self.auto_finish();
    }

    fn auto_finish(&self) {
        let a = self.auto.borrow();
        if let Some(t) = a.as_ref() {
            if t.mode == Mode::ApplyUndo || t.error.is_some() {
                t.write();
                drop(a);
                let _ = slint::quit_event_loop();
            }
        }
    }

    fn auto_scan_done(self: &Rc<Self>, elapsed: Duration) {
        if !self.auto_active() {
            return;
        }
        let (rows, selected, summary) = {
            let d = self.data.borrow();
            (d.plan.rows.len(), d.selected_count(), d.plan.summary())
        };
        let step = self.auto.borrow().as_ref().map(|t| t.step);
        let mode = self.auto.borrow().as_ref().map(|t| t.mode);
        let stage = match step {
            Some(Step::Rescan) => "rescan",
            _ => "scan",
        };
        {
            let mut a = self.auto.borrow_mut();
            if let Some(t) = a.as_mut() {
                t.put(&format!("{stage}_rows"), rows);
                t.put(&format!("{stage}_selected"), selected);
                t.put(&format!("{stage}_ms"), elapsed.as_millis() as u64);
                if step == Some(Step::Scan) {
                    t.preselected = selected;
                    t.put("ok_rows", summary.ok);
                    t.put("no_match_rows", summary.no_match);
                }
            }
        }
        match (step, mode) {
            (Some(Step::Scan), Some(Mode::Preview)) => {
                let first = {
                    let d = self.data.borrow();
                    (0..d.view_len()).find(|&v| d.row_text(v).is_some_and(|r| r.status == "Ready"))
                };
                self.set_current_view(first.and_then(|v| i32::try_from(v).ok()).unwrap_or(0));
                self.auto_shot();
            }
            (Some(Step::Scan), Some(Mode::Dialog(name))) => self.show_dialog_for_hook(name),
            (Some(Step::Scan), Some(Mode::Confirm)) => {
                self.data.borrow_mut().select_shown();
                self.refresh();
                self.request_apply(false);
                self.auto_shot();
            }
            (Some(Step::Scan), Some(Mode::ApplyUndo | Mode::Apply | Mode::Progress)) => {
                self.data.borrow_mut().select_shown();
                self.refresh();
                let n = self.data.borrow().selected_count();
                if let Some(t) = self.auto.borrow_mut().as_mut() {
                    t.put("apply_selected", n);
                    t.step = Step::Apply;
                }
                if n == 0 {
                    self.auto_fail("nothing selectable to apply");
                } else {
                    self.start_apply(false);
                }
            }
            (Some(Step::Rescan), _) => {
                let pre = self.auto.borrow().as_ref().map_or(0, |t| t.preselected);
                let unchanged = self
                    .data
                    .borrow()
                    .plan
                    .rows
                    .iter()
                    .filter(|r| r.status == RowStatus::Unchanged)
                    .count();
                {
                    let mut a = self.auto.borrow_mut();
                    if let Some(t) = a.as_mut() {
                        t.put("rescan_preselected_matches_first_scan", selected == pre);
                        t.put("rescan_unchanged", unchanged);
                        t.put("ui_max_tick_gap_ms", self.max_gap.get().as_millis() as u64);
                        t.step = Step::Done;
                    }
                }
                self.auto_finish();
            }
            _ => {}
        }
    }

    /// Shows the dialog a script asked for; the pattern editor gets an example so its live test has content.
    fn show_dialog_for_hook(self: &Rc<Self>, name: &str) {
        let Some(ui) = self.ui() else { return };
        if name == "patterns" {
            ui.set_pattern_label(ss("Compact date and time"));
            ui.set_pattern_body(ss(
                "(?P<year>[0-9]{4})(?P<mon>[0-9]{2})(?P<day>[0-9]{2})_(?P<hour>[0-9]{2})(?P<minute>[0-9]{2})(?P<second>[0-9]{2})",
            ));
            ui.set_pattern_sample(ss("WIN_20250105_22_07_23_Pro.jpg"));
            self.open_patterns();
        } else {
            ui.set_dialog(ss(name));
        }
        self.auto_shot();
    }

    /// Saves the picture of the window a script asked for, a moment after the state is shown, then
    /// ends the program (a running job is cancelled first and the exit follows its end).
    fn auto_shot(self: &Rc<Self>) {
        let path = {
            let mut a = self.auto.borrow_mut();
            let Some(t) = a.as_mut() else { return };
            if t.shot_taken {
                return;
            }
            let Some(p) = t.screenshot.clone() else { return };
            t.shot_taken = true;
            p
        };
        let a = self.clone();
        Timer::single_shot(Duration::from_millis(700), move || {
            let Some(ui) = a.ui() else { return };
            let saved = ui
                .window()
                .take_snapshot()
                .map_err(|e| e.to_string())
                .and_then(|b| crate::autotest::encode_png(b.width(), b.height(), b.as_bytes()))
                .and_then(|png| std::fs::write(&path, png).map_err(|e| e.to_string()));
            match saved {
                Ok(()) => tracing::info!("screenshot saved: {}", path.display()),
                Err(e) => tracing::error!("screenshot failed: {e}"),
            }
            if a.job.borrow().is_some() {
                a.cancel_job();
            } else {
                let _ = slint::quit_event_loop();
            }
        });
    }

    fn auto_apply_done(self: &Rc<Self>, report: &ApplyReport, rep: &Report, elapsed: Duration) {
        if !self.auto_active() {
            return;
        }
        let after_shot = self.auto.borrow().as_ref().is_some_and(|t| t.shot_taken);
        if after_shot {
            let _ = slint::quit_event_loop();
            return;
        }
        let mode = {
            let mut a = self.auto.borrow_mut();
            let Some(t) = a.as_mut() else { return };
            t.put("apply_written", report.written());
            t.put("apply_failed", report.failed());
            t.put("apply_outcomes", report.outcomes.len());
            t.put("apply_ms", elapsed.as_millis() as u64);
            t.put("run_id", report.run_id.clone());
            t.mode
        };
        if mode == Mode::Apply {
            self.auto_shot();
        }
        if mode != Mode::ApplyUndo {
            return;
        }
        // Export the CSV the way the result screen does, then undo.
        let out_path = self.auto.borrow().as_ref().and_then(|t| t.out.clone());
        if let Some(out) = out_path {
            let path = out.with_extension("csv");
            match rep.write_csv(&path) {
                Ok(()) => {
                    let bytes = std::fs::read(&path).unwrap_or_default();
                    let bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
                    let lines = bytes.iter().filter(|&&b| b == b'\n').count();
                    if let Some(t) = self.auto.borrow_mut().as_mut() {
                        t.put("csv_bytes", bytes.len());
                        t.put("csv_bom", bom);
                        t.put("csv_lines", lines);
                    }
                }
                Err(e) => {
                    self.auto_fail(&format!("csv failed: {e}"));
                    return;
                }
            }
        }
        if let Some(t) = self.auto.borrow_mut().as_mut() {
            t.put("updated_line", rep.updated_line());
            t.step = Step::Undo;
        }
        let id = report.run_id.clone();
        self.start_undo(id);
    }

    fn auto_undo_done(self: &Rc<Self>, rep: &UndoReport) {
        if !self.auto_active() {
            return;
        }
        {
            let mut a = self.auto.borrow_mut();
            if let Some(t) = a.as_mut() {
                t.put("undo_restored", rep.restored);
                t.put("undo_skipped", rep.skipped);
                t.put("undo_failed", rep.failed.len());
                if t.mode == Mode::ApplyUndo {
                    t.step = Step::Rescan;
                }
            }
        }
        let mode = self.auto.borrow().as_ref().map(|t| t.mode);
        if mode == Some(Mode::ApplyUndo) {
            // Same path as the Rescan button, so the autotest covers the button handler.
            self.rescan();
        }
    }
}

fn fields_text(o: &retime_core::apply::FileOutcome) -> String {
    if o.fields.is_empty() {
        return format!("{}: file times only", o.engine.as_str());
    }
    format!("{}: {} fields", o.engine.as_str(), o.fields.len())
}
