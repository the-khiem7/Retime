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
