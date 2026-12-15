//! Focused experiments: Keys:CreationDate (Q5), XMP next to EXIF (Q7), ExifTool throughput,
//! large-file cost, damaged atom refusal, QuickTimeUTC against the process time zone.

use crate::cases::*;
use crate::etx;
use crate::fixtures;
use crate::payload::payload;
use crate::qt::{self, KeysOutcome};
use crate::readers;
use crate::util::*;
use anyhow::Result;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Instant;

fn keys_text(p: &Path) -> String {
    match qt::scan(p) {
        Ok(s) => s.keys.map(|k| format!("{:?} (len {})", k.text, k.len)).unwrap_or_else(|| "absent".into()),
        Err(e) => format!("scan error: {e}"),
    }
}

pub fn run(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    type F = fn(&mut Ctx, &mut Vec<Value>) -> Result<()>;
    let steps: [(&str, F); 11] = [("keys", keys), ("damaged", damaged), ("qt_timezone", qt_timezone), ("png_chunks_and_validate", validate), ("little_png_exif_chunk", little_png), ("lofty_sizes", lofty_sizes), ("large", large), ("large_audio", large_audio), ("cold_single", cold_single), ("throughput", throughput), ("q7", q7)];
    for (name, f) in steps {
        if let Err(e) = f(c, out) {
            log(out, json!({"exp": name, "error": e.to_string()}));
        }
    }
    Ok(())
}

fn copy(c: &Ctx, fx: &str, dir: &str) -> Result<std::path::PathBuf> {
    let d = c.work.join(dir);
    std::fs::create_dir_all(&d)?;
    let p = d.join(fx);
    std::fs::copy(fixtures::dir().join(fx), &p)?;
    std::fs::File::open(&p)?.sync_all().ok();
    Ok(p)
}

fn log(out: &mut Vec<Value>, v: Value) {
    println!("{v}");
    out.push(v);
}

fn keys(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    for fx in ["keys.mov", "keys.mp4", "keys-faststart.mp4", "clip.mov"] {
        let src = fixtures::dir().join(fx);
        let ext = fx.rsplit('.').next().unwrap();
        let base = payload(&src, ext);
        let s0 = qt::scan(&src)?;
        log(out, json!({"exp":"keys","file":fx,"step":"fixture","keys":keys_text(&src),"moov_at_end":s0.moov_at_end}));

        // native, same length (+0700 without colon, the string style the fixture holds)
        let p = copy(c, fx, "keys-native-same")?;
        let r = qt::patch_keys(&p, "2025-01-05T22:07:23+0700")?;
        let ok_same = matches!(r, KeysOutcome::Patched);
        log(out, json!({"exp":"keys","file":fx,"step":"native same length","outcome":format!("{r:?}"),"after":keys_text(&p),"size_delta":0,"changed_bytes":diff_bytes(&src,&p)?}));
        let _ = ok_same;

        // native, longer string (+07:00 with colon)
        let p = copy(c, fx, "keys-native-longer")?;
        let h0 = sha256_file(&p)?;
        let r = qt::patch_keys(&p, "2025-01-05T22:07:23+07:00")?;
        log(out, json!({"exp":"keys","file":fx,"step":"native longer string","outcome":format!("{r:?}"),"file_unchanged":sha256_file(&p)?==h0}));

        for (label, val) in [("same length", "2025:01:05 22:07:23+07:00"), ("fractional seconds", "2025:01:05 22:07:23.123+07:00"), ("UTC Z form", "2025:01:05 15:07:23Z")] {
        // ExifTool write
        let p = copy(c, fx, "keys-et")?;
        let before = std::fs::metadata(&p)?.len();
        let t = Instant::now();
        let a: Vec<String> = ["-charset", "filename=utf8", "-m", "-overwrite_original", &format!("-Keys:CreationDate={val}"), p.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let r = c.et.exec(&a)?;
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let after = std::fs::metadata(&p)?.len();
        let pl = payload(&p, ext);
        let (m, _) = readers::exiftool_dates(&mut c.et, &p)?;
        let kd = m.iter().find(|(k, _)| k.ends_with("CreationDate")).map(|(_, v)| v.clone()).unwrap_or_default();
        log(out, json!({"exp":"keys","file":fx,"step":format!("exiftool {label}: {val}"),"stdout":r.stdout.trim(),"stderr":r.stderr.trim(),
            "size_before":before,"size_after":after,"size_delta":after as i64-before as i64,"after_native_scan":keys_text(&p),"exiftool_read":kd,
            "payload_same":pl.hash==base.hash,"decoder_errors":pl.decoder_errors,"ms":ms,"moov_at_end":s0.moov_at_end}));
        // native in-place patch with a string of the same shape as what the file now holds
        if let Some(k) = qt::scan(&p).ok().and_then(|s| s.keys) {
            let want = shape_for(&k.text);
            let size0 = std::fs::metadata(&p)?.len();
            let r = match &want { Some(n) => format!("{:?}", qt::patch_keys(&p, n)?), None => "unrecognised shape".into() };
            let (m2, _) = readers::exiftool_dates(&mut c.et, &p)?;
            let kd2 = m2.iter().find(|(k, _)| k.ends_with("CreationDate")).map(|(_, v)| v.clone()).unwrap_or_default();
            log(out, json!({"exp":"keys-shape","file":fx,"existing":k.text,"new":want,"outcome":r,"size_unchanged":std::fs::metadata(&p)?.len()==size0,"exiftool_read":kd2,"payload_same":payload(&p,ext).hash==base.hash}));
        }
        }
    }
    Ok(())
}

fn shape_for(old: &str) -> Option<String> {
    qt::shape_matched_string(old, target_naive(), TARGET_OFFSET_MIN)
}

fn damaged(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    // trak size larger than moov
    let p = copy(c, "clip.mp4", "damaged")?;
    let mut b = std::fs::read(&p)?;
    let pos = b.windows(4).position(|w| w == b"trak").unwrap();
    b[pos - 4..pos].copy_from_slice(&0x00FF_FFFFu32.to_be_bytes());
    let d1 = c.work.join("damaged").join("bad-trak.mp4");
    std::fs::write(&d1, &b)?;
    // truncated in the middle of moov
    let full = std::fs::read(&p)?;
    let mpos = full.windows(4).position(|w| w == b"moov").unwrap();
    let d2 = c.work.join("damaged").join("truncated.mp4");
    std::fs::write(&d2, &full[..mpos + 40])?;
    // not an ISO file
    let d3 = c.work.join("damaged").join("not-iso.mp4");
    std::fs::write(&d3, b"this is not a media file at all, just text padding.............")?;
    for f in [&d1, &d2, &d3] {
        let h = sha256_file(f)?;
        let r = qt::patch(f, target_utc());
        log(out, json!({"exp":"damaged","file":f.file_name().unwrap().to_str(),"patch_result":match &r { Ok(_) => "patched".to_string(), Err(e) => format!("refused: {e}") },"file_unchanged":sha256_file(f)?==h}));
    }
    Ok(())
}

fn qt_timezone(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    // Same command, three process time zones. Does QuickTimeUTC=1 convert from the process zone?
    for tz in [None, Some("UTC0"), Some("EST5EDT")] {
        for (label, opt) in [("QuickTimeUTC=1", true), ("no option", false)] {
            let p = copy(c, "clip.mp4", &format!("tz-{}-{}", tz.unwrap_or("system"), opt))?;
            let mut a: Vec<String> = vec!["-m".into(), "-overwrite_original".into()];
            if opt {
                a.extend(["-api".into(), "QuickTimeUTC=1".into()]);
            }
            a.extend(qt_tags(T_LOCAL_STR));
            a.push(p.to_string_lossy().into_owned());
            let envs: Vec<(&str, &str)> = tz.map(|t| vec![("TZ", t)]).unwrap_or_default();
            let r = etx::cold(&c.exe, &a, &envs)?;
            let sc = qt::scan(&p)?;
            let first = sc.fields.first().map(|f| fmt_exif(f.creation as i64 - QT_EPOCH_DELTA)).unwrap_or_default();
            log(out, json!({"exp":"qt-timezone","process_tz":tz.unwrap_or("system (UTC+07:00)"),"option":label,"input":T_LOCAL_STR,"stored_utc_mvhd_creation":first,"all_fields":qt_raw(&p),"stdout":r.stdout.trim(),"stderr":r.stderr.trim()}));
        }
    }
    Ok(())
}

const T_LOCAL_STR: &str = "2025:01:05 22:07:23";

fn qt_raw(p: &Path) -> String {
    qt_raw_values(p)
}

fn large(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    let size = std::fs::metadata(fixtures::dir().join("large.mp4"))?.len();
    let (mut native_sync, mut native_nosync, mut et_stay, mut et_cold) = (vec![], vec![], vec![], vec![]);
    let tags = qt_tags(&fmt_exif(target_utc()));
    for i in 0..5 {
        for (sync, v) in [(true, &mut native_sync), (false, &mut native_nosync)] {
            let p = copy(c, "large.mp4", &format!("large-n{i}"))?;
            let t = Instant::now();
            qt::patch_opts(&p, target_utc(), sync)?;
            v.push(t.elapsed().as_secs_f64() * 1000.0);
            let _ = std::fs::remove_file(&p);
        }
        let p = copy(c, "large.mp4", &format!("large-s{i}"))?;
        let mut a: Vec<String> = vec!["-m".into(), "-overwrite_original".into()];
        a.extend(tags.clone());
        a.push(p.to_string_lossy().into_owned());
        let t = Instant::now();
        let r = c.et.exec(&a)?;
        et_stay.push(t.elapsed().as_secs_f64() * 1000.0);
        let after = std::fs::metadata(&p)?.len();
        let raw_after = qt_raw(&p);
        let _ = std::fs::remove_file(&p);
        if i == 0 {
            log(out, json!({"exp":"large","note":"exiftool result","stdout":r.stdout.trim(),"size_before":size,"size_after":after,"raw":raw_after}));
        }
        if i < 3 {
            let p = copy(c, "large.mp4", &format!("large-c{i}"))?;
            let mut a: Vec<String> = vec!["-m".into(), "-overwrite_original".into()];
            a.extend(tags.clone());
            a.push(p.to_string_lossy().into_owned());
            et_cold.push(etx::cold(&c.exe, &a, &[])?.ms);
            let _ = std::fs::remove_file(&p);
        }
    }
    let stats = |v: &Vec<f64>| { let mut s = v.clone(); let mn = s.iter().cloned().fold(f64::MAX, f64::min); json!({"min": mn, "median": median(&mut s), "all": v}) };
    log(out, json!({"exp":"large","file_bytes":size,"native_with_fsync_ms":stats(&native_sync),"native_no_fsync_ms":stats(&native_nosync),"exiftool_stay_open_ms":stats(&et_stay),"exiftool_cold_ms":stats(&et_cold)}));
    Ok(())
}

/// lofty rewrites the whole file for MP3; time it on 20 minutes of audio.
fn large_audio(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::prelude::*;
    use lofty::tag::ItemKey;
    let size = std::fs::metadata(fixtures::dir().join("long.mp3"))?.len();
    let mut ms = vec![];
    let mut after = 0;
    let mut same = true;
    let base = payload(&fixtures::dir().join("long.mp3"), "mp3");
    for i in 0..3 {
        let p = copy(c, "long.mp3", &format!("long-{i}"))?;
        let t = Instant::now();
        let mut tf = lofty::read_from_path(&p)?;
        tf.primary_tag_mut().unwrap().insert_text(ItemKey::RecordingDate, "2025-01-05T22:07:23".into());
        tf.save_to_path(&p, WriteOptions::default())?;
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
        after = std::fs::metadata(&p)?.len();
        if i == 0 {
            same = payload(&p, "mp3").hash == base.hash;
        }
        let _ = std::fs::remove_file(&p);
    }
    log(out, json!({"exp":"large-audio","file":"long.mp3","size_before":size,"size_after":after,"payload_same":same,"lofty_ms":ms}));
    Ok(())
}

fn throughput(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    let tags = exif_tags();
    // 200 jpgs: cold per file, stay_open per file, one command with 200 file arguments
    let mk = |c: &Ctx, tag: &str, n: usize| -> Result<Vec<String>> {
        let d = c.work.join(tag);
        std::fs::create_dir_all(&d)?;
        let mut v = vec![];
        for i in 0..n {
            let p = d.join(format!("f{i:04}.jpg"));
            std::fs::copy(fixtures::dir().join("image.jpg"), &p)?;
            v.push(p.to_string_lossy().into_owned());
        }
        Ok(v)
    };
    let base = |extra: &[String]| -> Vec<String> {
        let mut a: Vec<String> = vec!["-charset".into(), "filename=utf8".into(), "-m".into(), "-overwrite_original".into()];
        a.extend(tags.clone());
        a.extend(extra.iter().cloned());
        a
    };
    let files = mk(c, "tp-cold", 50)?;
    let t = Instant::now();
    for f in &files {
        etx::cold(&c.exe, &base(&[f.clone()]), &[])?;
    }
    let cold = t.elapsed().as_secs_f64() * 1000.0;
    let files = mk(c, "tp-stay", 200)?;
    let t = Instant::now();
    for f in &files {
        c.et.exec(&base(&[f.clone()]))?;
    }
    let stay = t.elapsed().as_secs_f64() * 1000.0;
    let files = mk(c, "tp-batch", 200)?;
    let t = Instant::now();
    c.et.exec(&base(&files))?;
    let batch = t.elapsed().as_secs_f64() * 1000.0;
    let files = mk(c, "tp-stay1000", 1000)?;
    let t = Instant::now();
    for f in &files {
        c.et.exec(&base(&[f.clone()]))?;
    }
    let stay1000 = t.elapsed().as_secs_f64() * 1000.0;
    // reading 200 files in one stay_open command versus cold
    let files = mk(c, "tp-read", 200)?;
    let t = Instant::now();
    let mut a: Vec<String> = vec!["-j".into(), "-DateTimeOriginal".into()];
    a.extend(files.iter().cloned());
    c.et.exec(&a)?;
    let read_batch = t.elapsed().as_secs_f64() * 1000.0;
    // start-up cost
    let t = Instant::now();
    let e = etx::cold(&c.exe, &["-ver".into()], &[])?;
    let ver_ms = t.elapsed().as_secs_f64() * 1000.0;
    log(out, json!({"exp":"throughput","jpeg_write_200":{"cold_process_50_files_total_ms":cold,"cold_process_ms_per_file":cold/50.0,"stay_open_one_command_per_file_total_ms":stay,"stay_open_one_command_200_args_total_ms":batch},
        "stay_open_1000_files_total_ms":stay1000,"stay_open_1000_files_per_s":1000.0/(stay1000/1000.0),"stay_open_200_files_per_s":200.0/(stay/1000.0),
        "read_200_one_command_ms":read_batch,"exiftool_ver_cold_ms":ver_ms,"ver_output":e.stdout.trim()}));
    Ok(())
}

fn q7(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    let exif = exif_tags();
    let xmp = xmp_tags();
    let both: Vec<String> = exif.iter().chain(xmp.iter()).cloned().collect();
    for fx in ["image.jpg", "image.png", "image.tiff", "image.webp", "image.heic", "image.avif", "image.gif"] {
        let mut variants: Vec<(&str, Vec<String>)> = vec![("none", Vec::new()), ("exif", exif.clone()), ("xmp", xmp.clone()), ("exif+xmp", both.clone())];
        if fx.ends_with(".png") {
            let ct = "-PNG:CreationTime=2025:01:05 22:07:23".to_string();
            variants.push(("pngtime", vec![ct.clone()]));
            variants.push(("exif+pngtime", exif.iter().cloned().chain([ct]).collect()));
        }
        let ext = fx.rsplit('.').next().unwrap();
        let stem = "image";
        for (variant, tags) in variants {
            let d = c.work.join("q7");
            std::fs::create_dir_all(&d)?;
            let p = d.join(format!("{stem}-{variant}.{ext}"));
            std::fs::copy(fixtures::dir().join(fx), &p)?;
            let before = std::fs::metadata(&p)?.len();
            let mut ms = 0.0;
            let mut msg = String::new();
            if !tags.is_empty() {
                let mut a: Vec<String> = vec!["-charset".into(), "filename=utf8".into(), "-m".into(), "-overwrite_original".into()];
                a.extend(tags.clone());
                a.push(p.to_string_lossy().into_owned());
                let r = c.et.exec(&a)?;
                ms = r.ms;
                msg = format!("{} {}", r.stdout.trim(), r.stderr.trim()).replace('\n', " | ");
            }
            let after = std::fs::metadata(&p)?.len();
            let (m, _) = readers::exiftool_dates(&mut c.et, &p)?;
            let nom = readers::nomexif(&p).map(|m| m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")).unwrap_or_else(|e| format!("err: {e}"));
            log(out, json!({"exp":"q7","format":ext,"variant":variant,"size_before":before,"size_after":after,"size_delta":after as i64-before as i64,"ms":ms,
                "exiftool_dates":m.iter().filter(|(k,_)| !k.starts_with("ExifTool")).map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join("; "),"nom_exif":nom,"msg":msg.trim()}));
        }
    }
    Ok(())
}

fn png_chunks(p: &Path) -> String {
    let b = std::fs::read(p).unwrap_or_default();
    let mut i = 8;
    let mut v = vec![];
    while i + 8 <= b.len() {
        let n = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        v.push(String::from_utf8_lossy(&b[i + 4..i + 8]).into_owned());
        i += 12 + n;
    }
    v.join(",")
}

/// PNG chunk layout and `exiftool -validate` messages for what each engine wrote.
fn validate(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    let w = c.work.clone();
    for (engine, dir, sub) in [("exiftool", "image-exiftool-exif", "one"), ("little_exif", "image-little_exif-exif", "one")] {
        for f in ["image.jpg", "image.png", "image.tiff", "image.webp", "lossy.webp", "image.heic", "image.avif"] {
            let p = w.join(dir).join(sub).join(f);
            if !p.exists() {
                continue;
            }
            let r = c.et.exec(&["-validate".into(), "-warning".into(), "-error".into(), "-a".into(), "-G1".into(), "-s".into(), p.to_string_lossy().into_owned()])?;
            let chunks = if f.ends_with(".png") { png_chunks(&p) } else { String::new() };
            log(out, json!({"exp":"validate","engine":engine,"file":f,"exiftool_validate":format!("{} {}", r.stdout.trim(), r.stderr.trim()).replace("\n"," | "),"png_chunks":chunks}));
        }
    }
    Ok(())
}

/// Does a repeated lofty write keep growing the file? Ogg page count before and after.
fn lofty_sizes(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::prelude::*;
    use lofty::tag::ItemKey;
    let count = |p: &Path| std::fs::read(p).map(|b| b.windows(4).filter(|w| *w == b"OggS").count()).unwrap_or(0);
    for fx in ["tone.mp3", "tone.flac", "tone.ogg", "tone.m4a", "tone.wav"] {
        let p = copy(c, fx, "lofty-sizes")?;
        let mut sizes = vec![std::fs::metadata(&p)?.len()];
        let pages0 = count(&p);
        for _ in 0..3 {
            let mut tf = lofty::read_from_path(&p)?;
            if tf.primary_tag_mut().is_none() {
                let tt = tf.primary_tag_type();
                tf.insert_tag(lofty::tag::Tag::new(tt));
            }
            tf.primary_tag_mut().unwrap().insert_text(ItemKey::RecordingDate, "2025-01-05T22:07:23".into());
            tf.save_to_path(&p, WriteOptions::default())?;
            sizes.push(std::fs::metadata(&p)?.len());
        }
        log(out, json!({"exp":"lofty-sizes","file":fx,"sizes_original_then_3_writes":sizes,"ogg_pages_before":pages0,"ogg_pages_after":count(&p)}));
    }
    Ok(())
}

/// One process per call, median of 5, against the warm stay_open session.
fn cold_single(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    let utc = fmt_exif(target_utc());
    let cases: Vec<(&str, Vec<String>)> = vec![("image.jpg", exif_tags()), ("image.heic", exif_tags()), ("clip.mp4", qt_tags(&utc))];
    for (fx, tags) in cases {
        let mut cold = vec![];
        let mut warm = vec![];
        for i in 0..5 {
            for (is_cold, v) in [(true, &mut cold), (false, &mut warm)] {
                let p = copy(c, fx, &format!("cold-{is_cold}-{i}"))?;
                let mut a: Vec<String> = vec!["-charset".into(), "filename=utf8".into(), "-m".into(), "-overwrite_original".into()];
                a.extend(tags.clone());
                a.push(p.to_string_lossy().into_owned());
                let ms = if is_cold { etx::cold(&c.exe, &a, &[])?.ms } else { c.et.exec(&a)?.ms };
                v.push(ms);
            }
        }
        log(out, json!({"exp":"cold-vs-stay-open","file":fx,"cold_median_ms":median(&mut cold),"cold_all_ms":cold,"stay_open_median_ms":median(&mut warm),"stay_open_all_ms":warm}));
    }
    Ok(())
}
/// little_exif writes PNG EXIF as a zTXt "Raw profile" by default; check the option that writes a real eXIf chunk.
fn little_png(c: &mut Ctx, out: &mut Vec<Value>) -> Result<()> {
    use little_exif::exif_tag::ExifTag;
    use little_exif::filetype::FileExtension;
    use little_exif::metadata::Metadata;
    for as_ztxt in [true, false] {
        let p = copy(c, "image.png", &format!("little-png-{as_ztxt}"))?;
        let mut buf = std::fs::read(&p)?;
        let mut m = Metadata::new();
        m.set_tag(ExifTag::DateTimeOriginal("2025:01:05 22:07:23".into()));
        m.set_tag(ExifTag::OffsetTimeOriginal("+07:00".into()));
        let r = m.write_to_vec(&mut buf, FileExtension::PNG { as_zTXt_chunk: as_ztxt });
        std::fs::write(&p, &buf)?;
        let v = c.et.exec(&["-validate".into(), "-warning".into(), "-a".into(), "-G1".into(), "-s".into(), "-DateTimeOriginal".into(), p.to_string_lossy().into_owned()])?;
        let nom = readers::nomexif(&p).map(|m| m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")).unwrap_or_else(|e| format!("err: {e}"));
        log(out, json!({"exp":"little-png","as_zTXt_chunk":as_ztxt,"write":format!("{r:?}"),"chunks":png_chunks(&p),"exiftool":format!("{} {}", v.stdout.trim(), v.stderr.trim()).replace("\n"," | "),"nom_exif":nom}));
    }
    Ok(())
}