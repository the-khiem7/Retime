//! Phase 0: the binary starts and answers `--version` and `--help`.

use std::process::Command;

fn run(arg: &str) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_retime-cli"))
        .arg(arg)
        .output()
        .expect("run retime-cli");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn version_prints_name_and_version() {
    let (ok, text) = run("--version");
    assert!(ok);
    assert_eq!(text.trim(), format!("retime-cli {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn help_lists_usage_and_options() {
    let (ok, text) = run("--help");
    assert!(ok);
    assert!(text.contains("Usage:"), "{text}");
    assert!(text.contains("--version"), "{text}");
    assert!(text.contains("--help"), "{text}");
}
