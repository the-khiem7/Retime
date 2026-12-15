//! Retime command-line tool. Phase 0: `--version` and `--help` only.
#![allow(clippy::print_stdout)]

use anyhow::Result;
use clap::Parser;

/// Writes the date found in a media file name into its metadata and file times.
#[derive(Parser, Debug)]
#[command(name = "retime-cli", version, about)]
struct Cli {}

fn main() -> Result<()> {
    let _cli = Cli::parse();
    println!(
        "retime-cli {}: no command given, see --help",
        retime_core::VERSION
    );
    Ok(())
}
