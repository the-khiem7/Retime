//! "Is the coded data untouched" checks.
//! Images: hash of the decoded frames. Video/audio: hash of the copied packets of every stream
//! (container-independent). HEIC/AVIF: bytes of the image items addressed by iloc.
//! Also reports decoder complaints so a rewritten file that no longer plays is caught.

use crate::heif;
use crate::util::*;
use std::path::Path;

pub struct Payload {
    pub hash: String,
    pub decoder_errors: String,
}

pub fn payload(path: &Path, ext: &str) -> Payload {
    let p = path.to_string_lossy().into_owned();
    if matches!(ext, "heic" | "heif" | "avif") {
        let data = std::fs::read(path).unwrap_or_default();
        let h = heif::image_item_bytes(&data).map(|b| format!("items:{}", &sha256_bytes(&b)[..16])).unwrap_or_else(|| "n/a".into());
        // second opinion for AVIF: ffmpeg demux + copy
        let mut errs = String::new();
        if ext == "avif" {
            if let Ok(o) = ffmpeg(&["-v", "error", "-i", &p, "-f", "null", "-"]) {
                errs = String::from_utf8_lossy(&o.stderr).trim().to_string();
            }
        }
        return Payload { hash: h, decoder_errors: errs };
    }
    let image = matches!(ext, "jpg" | "jpeg" | "png" | "tif" | "tiff" | "webp" | "gif" | "bmp");
    let args: Vec<&str> = if image {
        vec!["-v", "error", "-i", &p, "-f", "md5", "-"]
    } else {
        vec!["-v", "error", "-i", &p, "-map", "0", "-c", "copy", "-f", "md5", "-"]
    };
    match ffmpeg(&args) {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let mut errs = String::from_utf8_lossy(&o.stderr).trim().to_string();
            if !o.status.success() && errs.is_empty() {
                errs = "ffmpeg failed".into();
            }
            Payload { hash: out, decoder_errors: errs }
        }
        Err(e) => Payload { hash: "n/a".into(), decoder_errors: e.to_string() },
    }
}

pub fn sha256_bytes(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(b))
}
