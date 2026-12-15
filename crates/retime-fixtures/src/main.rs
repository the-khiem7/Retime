//! `gen-fixtures [dir]`: writes the standard corpus (default `tests/fixtures/generated/corpus`).
#![allow(clippy::print_stdout)]

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| retime_fixtures::generated_root().join("corpus"));
    std::fs::create_dir_all(&dir)?;
    let files = retime_fixtures::generate_corpus(&dir)?;
    for f in &files {
        println!("{} ({} bytes)", f.display(), std::fs::metadata(f)?.len());
    }
    println!("{} files in {}", files.len(), dir.display());
    Ok(())
}
