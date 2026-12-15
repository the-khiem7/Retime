//! Synthetic fixture generator. Images by pure-Rust encoders, HEIC by ffmpeg/x265 plus a hand-written
//! container, video and audio by ffmpeg. Everything lands in `fixtures/` (git-ignored).

use crate::{heif, qt, util::*};
use anyhow::{bail, Context, Result};
use image::{ImageBuffer, Rgb};
use std::path::{Path, PathBuf};

pub fn dir() -> PathBuf {
    spike_dir().join("fixtures")
}

fn gradient() -> ImageBuffer<Rgb<u8>, Vec<u8>> {
    ImageBuffer::from_fn(64, 48, |x, y| Rgb([(x * 4) as u8, (y * 5) as u8, ((x + y) * 2) as u8]))
}

const V: &[&str] = &["-f", "lavfi", "-i", "testsrc=size=64x48:rate=10:duration=1"];
const A: &[&str] = &["-f", "lavfi", "-i", "sine=frequency=440:duration=1"];
const OLD: &str = "2001-02-03T04:05:06Z";

fn ff(parts: &[&[&str]], out: &Path) -> Result<()> {
    let mut a: Vec<&str> = vec![];
    for p in parts {
        a.extend(*p);
    }
    let o = out.to_string_lossy().into_owned();
    a.push(&o);
    ffmpeg_ok(&a).with_context(|| format!("fixture {}", out.display()))
}

pub fn generate() -> Result<Vec<String>> {
    let d = dir();
    std::fs::create_dir_all(&d)?;
    let mut names = vec![];
    let mut add = |n: &str| names.push(n.to_string());
    let img = gradient();
    img.save(d.join("image.jpg"))?;
    add("image.jpg");
    img.save(d.join("image.png"))?;
    add("image.png");
    img.save(d.join("image.tiff"))?;
    add("image.tiff");
    img.save(d.join("image.webp"))?;
    add("image.webp");
    img.save(d.join("image.gif"))?;
    add("image.gif");
    img.save(d.join("image.bmp"))?;
    add("image.bmp");

    // lossy WebP (VP8 + VP8X-less simple file) from ffmpeg
    ff(&[V, &["-frames:v", "1", "-c:v", "libwebp", "-lossless", "0"]], &d.join("lossy.webp"))?;
    add("lossy.webp");

    // HEIC / HEIF from an x265 still and a hand-built container
    let hevc = d.join("still.hevc");
    ff(&[V, &["-frames:v", "1", "-pix_fmt", "yuv420p", "-c:v", "libx265", "-x265-params", "log-level=error", "-f", "hevc"]], &hevc)?;
    let heic = heif::build_heic(&std::fs::read(&hevc)?, 64, 48)?;
    std::fs::write(d.join("image.heic"), &heic)?;
    std::fs::write(d.join("image.heif"), &heic)?;
    std::fs::remove_file(&hevc)?;
    add("image.heic");
    add("image.heif");

    // AVIF still from libaom
    ff(&[V, &["-frames:v", "1", "-pix_fmt", "yuv420p", "-c:v", "libaom-av1", "-still-picture", "1", "-cpu-used", "8", "-f", "avif"]], &d.join("image.avif"))?;
    add("image.avif");

    // QuickTime family
    let h264 = ["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-metadata", &format!("creation_time={OLD}"), "-t", "1"];
    let h264: Vec<&str> = h264.iter().map(|s| *s).collect();
    for n in ["clip.mp4", "clip.mov", "clip.m4v", "clip.mkv"] {
        ff(&[V, A, &h264], &d.join(n))?;
        add(n);
    }
    ff(&[V, A, &h264, &["-movflags", "+faststart"]], &d.join("clip-faststart.mp4"))?;
    add("clip-faststart.mp4");
    ff(&[V, A, &h264, &["-f", "3gp"]], &d.join("clip.3gp"))?;
    add("clip.3gp");
    ff(&[V, A, &["-c:v", "mpeg4", "-c:a", "libmp3lame", "-metadata", &format!("creation_time={OLD}"), "-t", "1"]], &d.join("clip.avi"))?;
    add("clip.avi");
    // Keys:CreationDate present (Apple style string "2001-02-03T04:05:06+0700", 24 bytes). ffmpeg does not write
    // this key, so ExifTool adds it to copies of the plain clips (the reference QuickTime writer).
    let exe = exiftool_exe();
    for (src, dst) in [("clip.mov", "keys.mov"), ("clip.mp4", "keys.mp4"), ("clip-faststart.mp4", "keys-faststart.mp4")] {
        std::fs::copy(d.join(src), d.join(dst))?;
        let o = run(exe.to_str().unwrap(), &["-overwrite_original".into(), "-Keys:CreationDate=2001:02:03 04:05:06+07:00".into(), d.join(dst).to_string_lossy().into_owned()])
            .context("run exiftool (fetch it with scripts/fetch-exiftool.ps1)")?;
        if !o.status.success() {
            bail!("exiftool failed: {}", String::from_utf8_lossy(&o.stderr));
        }
        add(dst);
    }    // hand-built version 1 atoms, 64-bit atom sizes, moov last
    std::fs::write(d.join("v1.mp4"), qt::build_v1_file(unix_of(OLD_UTC)))?;
    add("v1.mp4");

    // audio
    let m = ["-metadata", "date=2001-02-03"];
    ff(&[A, &["-c:a", "libmp3lame"], &m, &["-id3v2_version", "4"]], &d.join("tone.mp3"))?;
    add("tone.mp3");
    ff(&[A, &["-c:a", "libmp3lame"], &m, &["-id3v2_version", "3"]], &d.join("tone-v23.mp3"))?;
    add("tone-v23.mp3");
    ff(&[A, &["-c:a", "flac"], &m], &d.join("tone.flac"))?;
    add("tone.flac");
    ff(&[A, &["-c:a", "libvorbis"], &m], &d.join("tone.ogg"))?;
    add("tone.ogg");
    ff(&[A, &["-c:a", "aac"], &m], &d.join("tone.m4a"))?;
    add("tone.m4a");
    ff(&[A, &["-c:a", "pcm_s16le"]], &d.join("tone.wav"))?;
    add("tone.wav");
    ff(&[A, &["-c:a", "aac", "-f", "adts"]], &d.join("tone.aac"))?;
    add("tone.aac");

    // 20 minutes of audio for the cost of a tag rewrite on a longer file (skipped when present)
    let long = d.join("long.mp3");
    if !long.exists() {
        ff(&[&["-f", "lavfi", "-i", "sine=frequency=440:duration=1200"], &["-c:a", "libmp3lame", "-b:a", "128k", "-metadata", "date=2001-02-03"]], &long)?;
    }
    add("long.mp3");
    // a large video for in-place versus rewrite timing (skipped when present)
    let large = d.join("large.mp4");
    if !large.exists() {
        ff(
            &[
                &["-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30:duration=30"],
                &["-c:v", "libx264", "-preset", "ultrafast", "-crf", "6", "-pix_fmt", "yuv420p", "-metadata", &format!("creation_time={OLD}")],
            ],
            &large,
        )?;
    }
    add("large.mp4");
    for n in &names {
        if !d.join(n).exists() {
            bail!("missing fixture {n}");
        }
    }
    Ok(names)
}
