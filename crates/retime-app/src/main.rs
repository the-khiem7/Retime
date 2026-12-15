//! Retime desktop application. Phase 0: a window that shows the version and the Slint attribution.
#![cfg_attr(not(test), windows_subsystem = "windows")]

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
mod ui {
    slint::include_modules!();
}

fn main() -> Result<()> {
    let window = ui::MainWindow::new()?;
    window.set_version(retime_core::VERSION.into());
    window.run()?;
    Ok(())
}
