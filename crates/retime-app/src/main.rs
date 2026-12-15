//! Retime desktop application: the Slint window over `retime-core` (Phase 4).
//!
//! `retime.exe [folder]` opens the window and, when a folder is given, scans it at start.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod autotest;
mod jobs;
mod logging;
mod model;
mod settings;
mod table;

use anyhow::Result;
use slint::ComponentHandle;

/// Code generated from `ui/app.slint`; it is not written by hand and is exempt from the project lints.
#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::todo,
    clippy::print_stdout,
    clippy::print_stderr
)]
pub(crate) mod ui {
    slint::include_modules!();
}

/// The folder given on the command line: the first argument that is not a switch.
fn folder_argument() -> Option<std::path::PathBuf> {
    std::env::args_os()
        .skip(1)
        .find(|a| !a.to_string_lossy().starts_with("--"))
        .map(|a| retime_core::scan::normalize_input_path(&a.to_string_lossy()))
}

/// For a script run: the window opens off-screen and is not activated, so it never takes the focus
/// of the person using the machine. A screenshot run uses the software renderer, which renders
/// `take_snapshot` without a GPU surface.
fn select_test_backend() -> Result<()> {
    use slint::winit_030::winit;
    let mut sel = slint::BackendSelector::new().backend_name("winit".into());
    if std::env::var_os("RETIME_SCREENSHOT").is_some_and(|v| !v.is_empty()) {
        sel = sel.renderer_name("software".into());
    }
    sel.with_winit_window_attributes_hook(|a| {
        a.with_active(false)
            .with_position(winit::dpi::PhysicalPosition::new(-20_000, -20_000))
    })
    .select()?;
    Ok(())
}

fn main() -> Result<()> {
    let paths = settings::AppPaths::discover();
    let settings = settings::Settings::load(&paths.settings_file);
    let log = logging::init(&paths.logs_dir, settings.verbose_log);
    std::panic::set_hook(Box::new(|info| {
        tracing::error!("panic: {info}");
    }));
    tracing::info!(
        "retime {} starting, log {}",
        retime_core::VERSION,
        log.as_deref()
            .map_or_else(|| "none".to_string(), |p| p.display().to_string())
    );
    if autotest::hook_is_set() {
        select_test_backend()?;
    }
    let window = ui::MainWindow::new()?;
    let app = app::App::new(
        &window,
        paths,
        settings,
        folder_argument(),
        autotest::AutoTest::from_env(),
    );
    window.run()?;
    drop(app);
    tracing::info!("retime closed");
    Ok(())
}
