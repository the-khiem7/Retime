fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".to_string());
    if let Err(e) = slint_build::compile_with_config("ui/app.slint", config) {
        panic!("slint compile failed: {e}");
    }
    embed_windows_resources();
}

/// Embeds the executable icon and the version information (Explorer properties, file details).
/// The version comes from the workspace `Cargo.toml` through the package fields.
fn embed_windows_resources() {
    println!("cargo:rerun-if-changed=assets/retime.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/retime.ico");
    res.set("ProductName", "Retime");
    res.set(
        "FileDescription",
        "Retime - write the date from a file name into its metadata",
    );
    res.set("InternalName", "retime");
    res.set("OriginalFilename", "retime.exe");
    res.set("LegalCopyright", "MIT License");
    if let Err(e) = res.compile() {
        panic!("embedding the Windows resources failed: {e}");
    }
}
