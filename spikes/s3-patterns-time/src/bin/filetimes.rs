//! NTFS file time experiments: set_times + FileTimesExt::set_created, read-back
//! precision, read-only files, long paths, Vietnamese names, order of operations.
//! All paths are created under `fixtures/ft` next to this project (git-ignored).
#![cfg(windows)]

use s3_patterns_time::civil_from_epoch;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;

fn st(secs: i64, nanos: u32) -> SystemTime {
    if secs >= 0 {
        UNIX_EPOCH + Duration::new(secs as u64, nanos)
    } else {
        // negative seconds with positive nanos: (secs + nanos/1e9)
        UNIX_EPOCH - Duration::new((-secs) as u64, 0) + Duration::new(0, nanos)
    }
}

fn ns(t: SystemTime) -> i128 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_nanos() as i128,
        Err(e) => -(e.duration().as_nanos() as i128),
    }
}

fn fmt(t: SystemTime) -> String {
    let n = ns(t);
    let secs = n.div_euclid(1_000_000_000) as i64;
    let frac = n.rem_euclid(1_000_000_000);
    let (y, mo, d, h, mi, s) = civil_from_epoch(secs);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}.{frac:09}")
}

struct Times {
    c: SystemTime,
    m: SystemTime,
    a: SystemTime,
}

fn read(p: &Path) -> std::io::Result<Times> {
    let md = fs::metadata(p)?;
    Ok(Times { c: md.created()?, m: md.modified()?, a: md.accessed()? })
}

fn show(label: &str, t: &Times) {
    println!("| {label} | {} | {} | {} |", fmt(t.c), fmt(t.m), fmt(t.a));
}

/// Set all three times the way WRT-6 plans to.
fn set_all(p: &Path, c: SystemTime, m: SystemTime, a: SystemTime, attr_access: bool) -> std::io::Result<()> {
    let mut oo = OpenOptions::new();
    if attr_access {
        oo.access_mode(FILE_WRITE_ATTRIBUTES);
    } else {
        oo.write(true);
    }
    let f = oo.open(p)?;
    f.set_times(FileTimes::new().set_created(c).set_modified(m).set_accessed(a))
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn replace_file_w(replaced: &Path, replacement: &Path) -> std::io::Result<()> {
    let a = wide(replaced);
    let b = wide(replacement);
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
            a.as_ptr(),
            b.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn header(title: &str) {
    println!("\n### {title}");
    println!("| step | created | modified | accessed |");
    println!("|---|---|---|---|");
}

fn main() {
    let root = std::path::absolute("fixtures/ft").unwrap();
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let rel = |p: &Path| -> String { p.strip_prefix(&root).map(|x| x.display().to_string()).unwrap_or_else(|_| p.display().to_string()) };

    let c0 = st(1_736_114_843, 123_456_789); // 2025-01-05 22:07:23.123456789
    let m0 = st(1_736_114_844, 987_654_321);
    let a0 = st(1_736_121_600, 500_000_000);

    // ---- 1. precision on a plain NTFS file ----
    header("1. set created, modified, accessed with nanosecond inputs; read back");
    let p = root.join("precision.jpg");
    File::create(&p).unwrap().write_all(b"x").unwrap();
    set_all(&p, c0, m0, a0, false).unwrap();
    println!("| requested created / modified / accessed | {} | {} | {} |", fmt(c0), fmt(m0), fmt(a0));
    let r = read(&p).unwrap();
    show("read back", &r);
    println!("\ndifference read back minus requested (ns): created {}, modified {}, accessed {} (NTFS ticks are 100 ns)", ns(r.c) - ns(c0), ns(r.m) - ns(m0), ns(r.a) - ns(a0));

    // whole seconds are exact (TZ-6)
    let (c1, m1, a1) = (st(1_736_114_843, 0), st(1_736_114_844, 0), st(1_736_121_600, 0));
    set_all(&p, c1, m1, a1, false).unwrap();
    let r = read(&p).unwrap();
    println!("whole-second inputs: created exact = {}, modified exact = {}, accessed exact = {}", ns(r.c) == ns(c1), ns(r.m) == ns(m1), ns(r.a) == ns(a1));

    // ---- 2. range ----
    header("2. date range (modified time, other two set to the same value)");
    for (label, t) in [
        ("1970-01-01 00:00:00", st(0, 0)),
        ("1969-12-31 23:59:59", st(-1, 0)),
        ("1904-01-01 00:00:00 (QuickTime epoch)", st(-2_082_844_800, 0)),
        ("1601-01-01 00:00:01", st(-11_644_473_599, 0)),
        ("1601-01-01 00:00:00 (FILETIME 0)", st(-11_644_473_600, 0)),
        ("2106-02-07 06:28:16 (u32 limit + 1)", st(4_294_967_296, 0)),
        ("3000-01-01 00:00:00", st(32_503_680_000, 0)),
    ] {
        match set_all(&p, t, t, t, false) {
            Ok(()) => {
                let r = read(&p).unwrap();
                println!("| {label}: set ok | {} | {} | {} |", fmt(r.c), fmt(r.m), fmt(r.a));
            }
            Err(e) => println!("| {label}: set failed | {e} | | |"),
        }
    }

    // ---- 3. read-only file ----
    header("3. read-only file");
    let p = root.join("readonly.jpg");
    File::create(&p).unwrap().write_all(b"x").unwrap();
    let mut perm = fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&p, perm).unwrap();
    match set_all(&p, c1, m1, a1, false) {
        Ok(()) => println!("| open with write access: ok | | | |"),
        Err(e) => println!("| open with write access: failed | {e} (code {:?}) | | |", e.raw_os_error()),
    }
    match set_all(&p, c1, m1, a1, true) {
        Ok(()) => {
            let r = read(&p).unwrap();
            show("open with FILE_WRITE_ATTRIBUTES only: ok", &r);
            println!("\nread-only attribute still set afterwards: {}", fs::metadata(&p).unwrap().permissions().readonly());
        }
        Err(e) => println!("| open with FILE_WRITE_ATTRIBUTES only: failed | {e} (code {:?}) | | |", e.raw_os_error()),
    }
    // plain write on a read-only file, for the metadata step
    println!("append write to read-only file: {}", match OpenOptions::new().append(true).open(&p) { Ok(_) => "ok".into(), Err(e) => format!("failed: {e}") });
    let mut perm = fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(false);
    fs::set_permissions(&p, perm).unwrap();

    // ---- 4. Vietnamese names ----
    header("4. Vietnamese file names (NFC and NFD forms)");
    let nfc = "Ảnh kỷ niệm Đà Lạt 20250105.jpg";
    let nfd = "A\u{0309}nh ky\u{0323}\u{0303} nie\u{0323}\u{0302}m D\u{0300}a La\u{0323}t 20250105 NFD.jpg";
    for name in [nfc, nfd] {
        let p = root.join(name);
        File::create(&p).unwrap().write_all(b"x").unwrap();
        match set_all(&p, c1, m1, a1, false) {
            Ok(()) => {
                let r = read(&p).unwrap();
                let listed = fs::read_dir(&root).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name() == std::ffi::OsStr::new(name));
                show(&format!("`{}` ({} UTF-16 units), listed by read_dir = {listed}", if name == nfc { "NFC name" } else { "NFD name" }, name.encode_utf16().count()), &r);
            }
            Err(e) => println!("| {name}: failed | {e} | | |"),
        }
    }

    // ---- 5. long paths ----
    header("5. path longer than 260 characters");
    let mut dir = root.clone();
    for i in 0..6 {
        dir = dir.join(format!("{:0>50}", i)); // 6 x 51 chars
    }
    let verbatim_dir = PathBuf::from(format!(r"\\?\{}", dir.display()));
    fs::create_dir_all(&verbatim_dir).unwrap();
    let long_file = dir.join("IMG_20250105_220723.jpg");
    let verb_file = PathBuf::from(format!(r"\\?\{}", long_file.display()));
    println!("| plain path length | {} chars | | |", long_file.as_os_str().len());
    println!("| create via plain path | {} | | |", match File::create(&long_file) { Ok(mut f) => { f.write_all(b"x").unwrap(); "ok".to_string() } Err(e) => format!("failed: {e}") });
    for (label, path) in [("plain path", &long_file), ("\\\\?\\ path", &verb_file)] {
        match set_all(path, c1, m1, a1, false) {
            Ok(()) => {
                let r = read(path).unwrap();
                show(&format!("set_times + read via {label}: ok"), &r);
            }
            Err(e) => println!("| set_times via {label}: failed | {e} (code {:?}) | | |", e.raw_os_error()),
        }
    }
    println!("| read_dir of long directory lists the file | {} | | |", fs::read_dir(&dir).map(|rd| rd.filter_map(|e| e.ok()).count()).unwrap_or(0));
    // a path built by a caller that does not canonicalise: exists() on plain path
    println!("| Path::exists on plain long path | {} | | |", long_file.exists());
    println!("| relative display | {} | | |", rel(&long_file).len());

    // ---- 6. order of operations ----
    header("6. does a later write reset the times?");
    let p = root.join("order.jpg");
    File::create(&p).unwrap().write_all(b"original").unwrap();
    set_all(&p, c1, m1, a1, false).unwrap();
    show("after set_times", &read(&p).unwrap());

    // (a) in-place append through a new handle
    OpenOptions::new().append(true).open(&p).unwrap().write_all(b"more").unwrap();
    show("(a) in-place append through another handle", &read(&p).unwrap());
    set_all(&p, c1, m1, a1, false).unwrap();

    // (b) write on the same handle after set_times
    {
        let mut f = OpenOptions::new().write(true).open(&p).unwrap();
        f.set_times(FileTimes::new().set_created(c1).set_modified(m1).set_accessed(a1)).unwrap();
        f.write_all(b"zz").unwrap();
    }
    show("(b) write on the same handle AFTER set_times, then close", &read(&p).unwrap());
    set_all(&p, c1, m1, a1, false).unwrap();

    // (c) write first, set_times last on the same handle
    {
        let mut f = OpenOptions::new().write(true).open(&p).unwrap();
        f.write_all(b"yy").unwrap();
        f.set_times(FileTimes::new().set_created(c1).set_modified(m1).set_accessed(a1)).unwrap();
    }
    show("(c) write then set_times on the same handle, then close", &read(&p).unwrap());

    // (d) read-only attribute toggle after set_times
    let mut perm = fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&p, perm.clone()).unwrap();
    perm.set_readonly(false);
    fs::set_permissions(&p, perm).unwrap();
    show("(d) read-only attribute set then cleared", &read(&p).unwrap());

    // (e) read the file contents after set_times (last access update)
    let _ = fs::read(&p).unwrap();
    show("(e) after reading the whole file", &read(&p).unwrap());

    // (f) rename temp over original
    let tmp = root.join("order.tmp");
    File::create(&tmp).unwrap().write_all(b"new content").unwrap();
    fs::rename(&tmp, &p).unwrap();
    show("(f) std::fs::rename(temp, original)", &read(&p).unwrap());

    // (g) ReplaceFileW
    set_all(&p, c1, m1, a1, false).unwrap();
    let tmp = root.join("order2.tmp");
    File::create(&tmp).unwrap().write_all(b"newer content").unwrap();
    show("(g) before ReplaceFileW (original with set times)", &read(&p).unwrap());
    show("(g) replacement file as created", &read(&tmp).unwrap());
    replace_file_w(&p, &tmp).unwrap();
    show("(g) after ReplaceFileW", &read(&p).unwrap());
    set_all(&p, c1, m1, a1, false).unwrap();
    show("(g) set_times after ReplaceFileW", &read(&p).unwrap());

    // (h) restore original times after a metadata write (WRT-7)
    let before = read(&p).unwrap();
    OpenOptions::new().append(true).open(&p).unwrap().write_all(b"patch").unwrap();
    let mid = read(&p).unwrap();
    set_all(&p, before.c, before.m, before.a, false).unwrap();
    let after = read(&p).unwrap();
    println!("\n(h) restore after write: modified moved by write = {}, restored exactly = {}", ns(mid.m) != ns(before.m), ns(after.c) == ns(before.c) && ns(after.m) == ns(before.m) && ns(after.a) == ns(before.a));


    // ---- 8. hidden and system files ----
    println!("\n### 8. hidden and system files (RTM-Q4)");
    let hdir = root.join("hid");
    fs::create_dir_all(&hdir).unwrap();
    let mk = |name: &str, attrs: u32| -> PathBuf {
        let p = hdir.join(name);
        File::create(&p).unwrap().write_all(b"x").unwrap();
        let w = wide(&p);
        if attrs != 0 {
            let ok = unsafe { windows_sys::Win32::Storage::FileSystem::SetFileAttributesW(w.as_ptr(), attrs) };
            assert!(ok != 0, "SetFileAttributesW: {}", std::io::Error::last_os_error());
        }
        p
    };
    use std::os::windows::fs::MetadataExt;
    let files = [
        mk("IMG_20250105_220723.jpg", 0),
        mk("hidden_IMG_20250105_220723.jpg", 0x2),
        mk("system_IMG_20250105_220723.jpg", 0x4),
        mk("hidden_system_IMG_20250105_220723.jpg", 0x2 | 0x4),
        mk("hidden_readonly_IMG_20250105_220723.jpg", 0x2 | 0x1),
        mk("._IMG_20250105_220723.jpg", 0),
        mk(".trashed-1736114843-IMG_20250105_220723.jpg", 0),
    ];
    println!("| file (first characters) | attributes | listed by read_dir | set_times ok | FILE_WRITE_ATTRIBUTES ok |");
    println!("|---|---|---|---|---|");
    let listed: Vec<_> = fs::read_dir(&hdir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
    for p in &files {
        let attrs = fs::metadata(p).unwrap().file_attributes();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let flags = format!(
            "0x{attrs:x} ({}{}{})",
            if attrs & 0x2 != 0 { "HIDDEN " } else { "" },
            if attrs & 0x4 != 0 { "SYSTEM " } else { "" },
            if attrs & 0x1 != 0 { "READONLY" } else { "" }
        );
        let in_list = listed.iter().any(|n| n == p.file_name().unwrap());
        let plain = set_all(p, c1, m1, a1, false).map(|_| "yes".to_string()).unwrap_or_else(|e| format!("no ({})", e.raw_os_error().unwrap_or(0)));
        let attr_only = set_all(p, c1, m1, a1, true).map(|_| "yes".to_string()).unwrap_or_else(|e| format!("no ({})", e.raw_os_error().unwrap_or(0)));
        println!("| `{name}` | {flags} | {in_list} | {plain} | {attr_only} |");
    }
    // access to a protected system folder at the volume root (SCN-6 case)
    let vol = root.ancestors().last().unwrap().to_path_buf();
    let svi = vol.join("System Volume Information");
    println!("\nenumerating `<volume>\\System Volume Information`: {}", match fs::read_dir(&svi) { Ok(_) => "ok".to_string(), Err(e) => format!("error {} (code {:?})", e, e.raw_os_error()) });
    // ---- 7. cost ----
    let n = 2000;
    let dir = root.join("many");
    fs::create_dir_all(&dir).unwrap();
    for i in 0..n {
        File::create(dir.join(format!("f{i}.jpg"))).unwrap();
    }
    let t0 = std::time::Instant::now();
    for i in 0..n {
        set_all(&dir.join(format!("f{i}.jpg")), c1, m1, a1, false).unwrap();
    }
    let el = t0.elapsed();
    println!("\nset_times cost: {n} files in {:.1} ms = {:.1} us per file (open + set_times + close)", el.as_secs_f64() * 1e3, el.as_secs_f64() * 1e6 / n as f64);

    let _ = fs::remove_dir_all(&root);
    let _ = rel;
}

