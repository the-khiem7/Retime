//! HEIF item payload reader (HEIC, HEIF, AVIF), used to check an ExifTool write (RTM-D40).
//!
//! Reads `meta/iloc` and returns the bytes of every item, keyed by item id, so a write can be
//! checked to have moved the image data without changing a byte of it. Construction method 0
//! (file offsets) and 1 (offsets into `meta/idat`) are read; method 2 (item references) is
//! reported as an empty payload.

use crate::error::{Error, Result};
use std::collections::BTreeMap;
use std::path::Path;

fn damaged(path: &Path, reason: impl Into<String>) -> Error {
    Error::Damaged {
        path: path.to_path_buf(),
        reason: reason.into(),
    }
}

struct Cursor<'a> {
    b: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn uint(&mut self, n: usize) -> Option<u64> {
        let s = self.b.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(s.iter().fold(0u64, |a, x| (a << 8) | u64::from(*x)))
    }
}

/// `(type, body start, end)` of the boxes in `b[start..end]`.
fn boxes(b: &[u8], start: usize, end: usize) -> Option<Vec<([u8; 4], usize, usize)>> {
    let mut out = Vec::new();
    let mut p = start;
    while p + 8 <= end {
        let size = usize::try_from(u32::from_be_bytes(b.get(p..p + 4)?.try_into().ok()?)).ok()?;
        let typ: [u8; 4] = b.get(p + 4..p + 8)?.try_into().ok()?;
        let (hdr, total) = match size {
            1 => {
                let l = u64::from_be_bytes(b.get(p + 8..p + 16)?.try_into().ok()?);
                (16, usize::try_from(l).ok()?)
            }
            0 => (8, end - p),
            s => (8, s),
        };
        if total < hdr || p + total > end {
            return None;
        }
        out.push((typ, p + hdr, p + total));
        p += total;
    }
    Some(out)
}

/// The payload of every item of a HEIF file, by item id.
pub fn item_payloads(path: &Path) -> Result<BTreeMap<u32, Vec<u8>>> {
    let b = std::fs::read(path).map_err(|e| Error::io(path, e))?;
    let top = boxes(&b, 0, b.len()).ok_or_else(|| damaged(path, "damaged box tree"))?;
    let Some(&(_, ms, me)) = top.iter().find(|(t, _, _)| t == b"meta") else {
        return Err(damaged(path, "no meta box"));
    };
    let kids = boxes(&b, ms + 4, me).ok_or_else(|| damaged(path, "damaged meta box"))?;
    let Some(&(_, ls, le)) = kids.iter().find(|(t, _, _)| t == b"iloc") else {
        return Err(damaged(path, "no iloc box"));
    };
    let idat = kids
        .iter()
        .find(|(t, _, _)| t == b"idat")
        .map(|&(_, s, e)| (s, e));
    let bad = || damaged(path, "damaged iloc box");
    let mut c = Cursor { b: &b[..le], pos: ls };
    let version = c.uint(1).ok_or_else(bad)?;
    c.uint(3).ok_or_else(bad)?;
    let sizes = c.uint(2).ok_or_else(bad)?;
    let off_size = usize::try_from(sizes >> 12).map_err(|_| bad())?;
    let len_size = usize::try_from((sizes >> 8) & 0xf).map_err(|_| bad())?;
    let base_size = usize::try_from((sizes >> 4) & 0xf).map_err(|_| bad())?;
    let idx_size = if version >= 1 {
        usize::try_from(sizes & 0xf).map_err(|_| bad())?
    } else {
        0
    };
    let count = if version < 2 { c.uint(2) } else { c.uint(4) }.ok_or_else(bad)?;
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let id = if version < 2 { c.uint(2) } else { c.uint(4) }.ok_or_else(bad)?;
        let method = if version >= 1 {
            c.uint(2).ok_or_else(bad)? & 0xf
        } else {
            0
        };
        c.uint(2).ok_or_else(bad)?;
        let base = c.uint(base_size).ok_or_else(bad)?;
        let extents = c.uint(2).ok_or_else(bad)?;
        let mut data = Vec::new();
        for _ in 0..extents {
            if idx_size > 0 {
                c.uint(idx_size).ok_or_else(bad)?;
            }
            let off = c.uint(off_size).ok_or_else(bad)?;
            let len = c.uint(len_size).ok_or_else(bad)?;
            let origin = match (method, idat) {
                (0, _) => 0,
                (1, Some((s, _))) => s as u64,
                _ => continue,
            };
            let start = usize::try_from(origin + base + off).map_err(|_| bad())?;
            let end = if len == 0 {
                b.len()
            } else {
                start + usize::try_from(len).map_err(|_| bad())?
            };
            data.extend_from_slice(
                b.get(start..end)
                    .ok_or_else(|| damaged(path, "an item extent leaves the file"))?,
            );
        }
        out.insert(u32::try_from(id).map_err(|_| bad())?, data);
    }
    Ok(out)
}

/// True when every item of `original` has the same payload bytes in `written` (new items, such as
/// an added EXIF item, are allowed).
pub fn same_image_items(original: &Path, written: &Path) -> Result<bool> {
    let a = item_payloads(original)?;
    let b = item_payloads(written)?;
    Ok(!a.is_empty()
        && a.iter().all(|(id, bytes)| {
            // The EXIF item itself is rewritten by the write; image items must be unchanged.
            b.get(id).is_some_and(|x| x == bytes) || is_exif_payload(bytes)
        }))
}

fn is_exif_payload(bytes: &[u8]) -> bool {
    // An EXIF item starts with a 4-byte header offset, then `Exif\0\0` or a TIFF header.
    let body = bytes.get(4..).unwrap_or_default();
    body.starts_with(b"Exif\0\0") || body.starts_with(b"MM\0*") || body.starts_with(b"II*\0")
}
