mod cases;
mod etx;
mod extras;
mod fixtures;
mod heif;
mod payload;
mod qt;
mod readers;
mod util;

fn main() -> anyhow::Result<()> {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "fixtures" => {
            let n = fixtures::generate()?;
            for f in n {
                let p = fixtures::dir().join(&f);
                println!("{:<22} {:>10} bytes", f, std::fs::metadata(p)?.len());
            }
        }
        "run" => {
            let mut c = cases::Ctx::new()?;
            cases::run_all(&mut c)?;
            let mut extra = vec![];
            extras::run(&mut c, &mut extra)?;
            let dir = util::spike_dir().join("results");
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join("matrix.json"), scrub(serde_json::to_string_pretty(&c.rows)?)?)?;
            std::fs::write(dir.join("experiments.json"), scrub(serde_json::to_string_pretty(&extra)?)?)?;
            c.et.close()?;
        }
        "nom" => {
            for f in std::env::args().skip(2) {
                println!("{f}: {:?}", readers::nomexif(std::path::Path::new(&f)));
            }
        }
        _ => eprintln!("usage: s1-engine fixtures|run"),
    }
    Ok(())
}

/// Replaces local absolute paths with placeholders and refuses to write a result that still holds one.
fn scrub(mut s: String) -> anyhow::Result<String> {
    let tmp = std::env::temp_dir();
    let repo = util::spike_dir().join("..").join("..").canonicalize()?;
    for (base, name) in [(tmp, "%TEMP%"), (repo, "<repo>")] {
        let b = base.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        for form in [b.replace('\\', "\\\\"), b.replace('\\', "/"), b.clone()] {
            s = s.replace(&form, name);
        }
    }
    // Any folder name of the repository location or the user name still present means a path leaked.
    let low = s.to_lowercase();
    let mut bad: Vec<String> = repo_parts();
    if let Ok(u) = std::env::var("USERNAME") {
        bad.push(u);
    }
    bad.push("users\\".into());
    for b in bad.iter().map(|b| b.to_lowercase()).filter(|b| b.len() > 3) {
        if low.contains(&b) {
            anyhow::bail!("result still contains a local path fragment: {b}");
        }
    }
    Ok(s)
}
fn repo_parts() -> Vec<String> {
    let repo = util::spike_dir().join("..").join("..").canonicalize().unwrap_or_default();
    let mut v: Vec<String> = repo.components().filter_map(|c| c.as_os_str().to_str().map(|s| s.trim_start_matches(r"\\?\").to_string())).collect();
    v.pop(); // the repository folder itself is a public name
    v.retain(|s| !s.ends_with(':') && !s.ends_with(":\\") && s != "\\");
    v
}