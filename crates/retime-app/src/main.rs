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
mod startsize;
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
    window.show()?;
    if !autotest::hook_is_set() {
        // The native window appears a moment after the event loop starts; try until it is there.
        let weak = window.as_weak();
        let tries = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let timer = std::rc::Rc::new(slint::Timer::default());
        let t = std::rc::Rc::clone(&timer);
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(50),
            move || {
                tries.set(tries.get() + 1);
                let done = weak.upgrade().is_none_or(|w| fit_to_screen(&w));
                if done || tries.get() >= 40 {
                    t.stop();
                }
            },
        );
        // The callback holds the timer, so it lives until it stops itself.
        drop(timer);
    }
    slint::run_event_loop()?;
    window.hide()?;
    drop(app);
    tracing::info!("retime closed");
    Ok(())
}

/// Shrinks and centres the first window when the screen it opens on is smaller than the layout.
fn fit_to_screen(window: &ui::MainWindow) -> bool {
    use slint::winit_030::WinitWindowAccessor;
    // The factor the window draws with (it follows SLINT_SCALE_FACTOR when that is set), not the
    // monitor's own one, so the fit matches the layout's real size in pixels.
    let scale = f64::from(window.window().scale_factor());
    let Some((screen, origin)) = window
        .window()
        .with_winit_window(|w| {
            let m = w.current_monitor().or_else(|| w.primary_monitor())?;
            let s = m.size().to_logical::<f64>(scale);
            #[allow(clippy::cast_possible_truncation)]
            Some(((s.width as f32, s.height as f32), m.position()))
        })
        .flatten()
    else {
        // No native window yet: try again on the next tick.
        return false;
    };
    let f = startsize::fit((1380.0, 720.0), (1300.0, 600.0), screen);
    if f.shrunk {
        window.set_min_w(f.min_width);
        window.set_min_h(f.min_height);
        window
            .window()
            .set_size(slint::LogicalSize::new(f.width, f.height));
    }
    // Centre the window always: the default cascade position can push even a window that fits
    // past the bottom of the screen.
    #[allow(clippy::cast_possible_truncation)]
    let x = origin.x + (((screen.0 - f.width) / 2.0) as f64 * scale) as i32;
    #[allow(clippy::cast_possible_truncation)]
    let y = origin.y
        + ((((screen.1 - f.height) / 2.0 - startsize::VERTICAL_MARGIN / 4.0).max(0.0)) as f64 * scale) as i32;
    window.window().set_position(slint::PhysicalPosition::new(x, y));
    tracing::info!(
        "screen {:.0}x{:.0} logical at scale {scale:.2}: window fitted to {:.0}x{:.0}",
        screen.0,
        screen.1,
        f.width,
        f.height
    );
    true
}
