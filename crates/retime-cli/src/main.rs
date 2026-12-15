//! Retime command-line tool (CLI-1 to CLI-4): the same engine as the window, headless.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod apply_cmd;
mod cli;
mod common;
mod console;
mod info_cmd;
mod plan_cmd;
mod progress;
mod prompt;
mod recover;
mod render;
mod scan_cmd;
mod undo_cmd;

use clap::Parser;
use cli::{Cli, Command};
use common::{code_of, Code, Mode};
use std::io::IsTerminal;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn run(cli: &Cli) -> anyhow::Result<Code> {
    let color = std::io::stdout().is_terminal()
        && !cli.json
        && std::env::var_os("NO_COLOR").is_none()
        && console::enable_ansi();
    let mode = Mode {
        json: cli.json,
        quiet: cli.quiet,
        verbose: cli.verbose,
        color,
    };
    let cancel = Arc::new(AtomicBool::new(false));
    console::install_ctrl_c(Arc::clone(&cancel));
    match &cli.command {
        Command::Scan(a) => scan_cmd::run(&mode, a, &cancel),
        Command::Plan(a) => plan_cmd::run(&mode, a, &cancel),
        Command::Apply(a) => apply_cmd::run(&mode, a, &cancel),
        Command::Undo(a) => undo_cmd::run(&mode, a, &cancel),
        Command::Patterns(a) => info_cmd::patterns(&mode, a),
        Command::TestName(a) => info_cmd::test_name(&mode, a),
    }
}

fn main() -> std::process::ExitCode {
    // clap exits with code 2 on a usage error and 0 on --help and --version.
    let cli = Cli::parse();
    match run(&cli) {
        Ok(code) => std::process::ExitCode::from(code as u8),
        Err(e) => {
            let code = code_of(&e);
            if cli.json {
                render::emit_json(&serde_json::json!({
                    "schema": render::SCHEMA_VERSION,
                    "error": e.to_string(),
                    "exit_code": code as u8,
                }));
            }
            render::note(format!("error: {e}"));
            std::process::ExitCode::from(code as u8)
        }
    }
}
