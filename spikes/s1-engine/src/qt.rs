//! Native in-place QuickTime/ISOBMFF date patch: mvhd, tkhd, mdhd creation and modification
//! (version 0 = u32, version 1 = u64, seconds since 1904-01-01 UTC) plus the optional
//! `com.apple.quicktime.creationdate` string when it already exists with the same length.

use crate::util::QT_EPOCH_DELTA;
use anyhow::{bail, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Field {
    pub kind: &'static str,
    /// Offset of the creation time; the modification time follows at `offset + width`.
    pub offset: u64,
    pub width: u8,
    pub creation: u64,
    pub modification: u64,
}

#[derive(Debug, Clone)]
pub struct KeysItem {
    pub data_offset: u64,
    pub len: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Scan {
    pub fields: Vec<Field>,
    pub keys: Option<KeysItem>,
    pub moov_at_end: bool,
    pub moov_large_size: bool,
}

#[derive(Debug, Clone, Copy)]
struct Atom {
    typ: [u8; 4],
    start: u64,
    body: u64,
    end: u64,
    large: bool,
}

fn children(f: &mut File, start: u64, end: u64) -> Result<Vec<Atom>> {
    let mut v = vec![];
    let mut pos = start;
    while pos + 8 <= end {
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h)?;
        let size = u32::from_be_bytes(h[0..4].try_into().unwrap()) as u64;
        let typ: [u8; 4] = h[4..8].try_into().unwrap();
        let (hdr, total, large) = match size {
            1 => {
                let mut l = [0u8; 8];
                f.read_exact(&mut l)?;
                (16, u64::from_be_bytes(l), true)
            }
            0 => (8, end - pos, false),
            s => (8, s, false),
        };
        if total < hdr || pos + total > end {
            bail!(
                "damaged atom '{}' at {pos}: size {total} exceeds parent end {end}",
                String::from_utf8_lossy(&typ)
            );
        }
        v.push(Atom { typ, start: pos, body: pos + hdr, end: pos + total, large });
        pos += total;
    }
    Ok(v)
}

fn read_field(f: &mut File, a: &Atom, kind: &'static str) -> Result<Field> {
    f.seek(SeekFrom::Start(a.body))?;
    let mut ver = [0u8; 4];
    f.read_exact(&mut ver)?;
    let (width, need) = match ver[0] {
        0 => (4u8, 8),
        1 => (8u8, 16),
        v => bail!("{kind}: unsupported version {v}"),
    };
    if a.body + 4 + need > a.end {
        bail!("{kind}: atom too short for version {}", ver[0]);
    }
    let mut buf = [0u8; 16];
    f.read_exact(&mut buf[..need as usize])?;
    let rd = |s: &[u8]| s.iter().fold(0u64, |acc, b| (acc << 8) | *b as u64);
    let w = width as usize;
    Ok(Field { kind, offset: a.body + 4, width, creation: rd(&buf[..w]), modification: rd(&buf[w..2 * w]) })
}

fn find_keys(f: &mut File, meta: &Atom) -> Result<Option<KeysItem>> {
    // QuickTime `meta` is a full box in ISO files and a plain container in older movies.
    let mut start = meta.body;
    f.seek(SeekFrom::Start(start))?;
    let mut b = [0u8; 8];
    f.read_exact(&mut b)?;
    if &b[4..8] != b"hdlr" {
        start += 4;
    }
    let kids = children(f, start, meta.end)?;
    let Some(keys) = kids.iter().find(|a| &a.typ == b"keys") else { return Ok(None) };
    let Some(ilst) = kids.iter().find(|a| &a.typ == b"ilst") else { return Ok(None) };
    // keys: version/flags(4), count(4), then entries: size(4) namespace(4) name
    f.seek(SeekFrom::Start(keys.body + 4))?;
    let mut c = [0u8; 4];
    f.read_exact(&mut c)?;
    let count = u32::from_be_bytes(c);
    let mut pos = keys.body + 8;
    let mut idx = None;
    for i in 1..=count {
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h)?;
        let sz = u32::from_be_bytes(h[0..4].try_into().unwrap()) as u64;
        if sz < 8 || pos + sz > keys.end {
            bail!("damaged keys entry");
        }
        let mut name = vec![0u8; (sz - 8) as usize];
        f.read_exact(&mut name)?;
        if name == b"com.apple.quicktime.creationdate" {
            idx = Some(i);
        }
        pos += sz;
    }
    let Some(idx) = idx else { return Ok(None) };
    for item in children(f, ilst.body, ilst.end)? {
        if u32::from_be_bytes(item.typ) != idx {
            continue;
        }
        for d in children(f, item.body, item.end)? {
            if &d.typ == b"data" {
                // data: type(4) locale(4) payload
                let len = (d.end - d.body - 8) as usize;
                f.seek(SeekFrom::Start(d.body + 8))?;
                let mut s = vec![0u8; len];
                f.read_exact(&mut s)?;
                return Ok(Some(KeysItem { data_offset: d.body + 8, len, text: String::from_utf8_lossy(&s).into_owned() }));
            }
        }
    }
    Ok(None)
}

/// Walks the atom tree. Any atom whose size leaves its parent is a refusal (damaged tree).
pub fn scan(path: &Path) -> Result<Scan> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let top = children(&mut f, 0, len)?;
    let Some(moov) = top.iter().find(|a| &a.typ == b"moov").copied() else { bail!("no moov atom") };
    let moov_at_end = top.iter().rev().find(|a| &a.typ != b"free" && &a.typ != b"skip").map(|a| &a.typ == b"moov").unwrap_or(false);
    let mut fields = vec![];
    let mut keys = None;
    let mut saw_mvhd = false;
    for a in children(&mut f, moov.body, moov.end)? {
        match &a.typ {
            b"mvhd" => {
                fields.push(read_field(&mut f, &a, "mvhd")?);
                saw_mvhd = true;
            }
            b"trak" => {
                for t in children(&mut f, a.body, a.end)? {
                    match &t.typ {
                        b"tkhd" => fields.push(read_field(&mut f, &t, "tkhd")?),
                        b"mdia" => {
                            for m in children(&mut f, t.body, t.end)? {
                                if &m.typ == b"mdhd" {
                                    fields.push(read_field(&mut f, &m, "mdhd")?);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            b"meta" => {
                if keys.is_none() {
                    keys = find_keys(&mut f, &a)?;
                }
            }
            _ => {}
        }
    }
    if !saw_mvhd {
        bail!("no mvhd atom");
    }
    Ok(Scan { fields, keys, moov_at_end, moov_large_size: moov.large })
}

#[derive(Debug)]
pub struct PatchReport {
    /// (offset, original bytes) for every changed region, to write to a journal before patching.
    pub original: Vec<(u64, Vec<u8>)>,
    pub fields: usize,
}

fn enc(v: u64, width: u8) -> Vec<u8> {
    v.to_be_bytes()[8 - width as usize..].to_vec()
}

/// Patches every mvhd/tkhd/mdhd creation and modification time to `unix_utc`. File length never changes.
pub fn patch(path: &Path, unix_utc: i64) -> Result<PatchReport> {
    patch_opts(path, unix_utc, true)
}

/// `sync` asks the OS to flush the patched bytes before returning.
pub fn patch_opts(path: &Path, unix_utc: i64, sync: bool) -> Result<PatchReport> {
    let s = scan(path)?;
    let qt = unix_utc + QT_EPOCH_DELTA;
    if qt < 0 {
        bail!("date before 1904");
    }
    let qt = qt as u64;
    if s.fields.iter().any(|f| f.width == 4) && qt > u32::MAX as u64 {
        bail!("date does not fit a version 0 (32-bit) atom");
    }
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let mut original = vec![];
    for fl in &s.fields {
        let mut b = vec![0u8; 2 * fl.width as usize];
        f.seek(SeekFrom::Start(fl.offset))?;
        f.read_exact(&mut b)?;
        original.push((fl.offset, b));
    }
    for fl in &s.fields {
        f.seek(SeekFrom::Start(fl.offset))?;
        let mut b = enc(qt, fl.width);
        b.extend(enc(qt, fl.width));
        f.write_all(&b)?;
    }
    if sync {
        f.sync_data()?;
    }
    drop(f);
    let after = scan(path)?;
    for fl in &after.fields {
        if fl.creation != qt || fl.modification != qt {
            // restore
            let mut f = OpenOptions::new().write(true).open(path)?;
            for (o, b) in &original {
                f.seek(SeekFrom::Start(*o))?;
                f.write_all(b)?;
            }
            bail!("read-back mismatch at {}: restored", fl.kind);
        }
    }
    Ok(PatchReport { fields: s.fields.len(), original })
}

#[derive(Debug)]
pub enum KeysOutcome {
    Patched,
    Absent,
    LengthMismatch { old: usize, new: usize },
}

/// Patches `com.apple.quicktime.creationdate` only when the string length is identical.
pub fn patch_keys(path: &Path, new: &str) -> Result<KeysOutcome> {
    let s = scan(path)?;
    let Some(k) = s.keys else { return Ok(KeysOutcome::Absent) };
    if k.len != new.len() {
        return Ok(KeysOutcome::LengthMismatch { old: k.len, new: new.len() });
    }
    let mut f = OpenOptions::new().write(true).open(path)?;
    f.seek(SeekFrom::Start(k.data_offset))?;
    f.write_all(new.as_bytes())?;
    f.sync_data()?;
    Ok(KeysOutcome::Patched)
}

/// Builds a replacement for an existing `com.apple.quicktime.creationdate` string that has exactly the same
/// length and layout (fraction digits, `Z`, `+HHMM`, `+HH:MM`, `+HH` or no zone), so an in-place patch is possible.
/// `local` is the wall clock in the chosen zone, `offset_min` the zone offset at that instant.
pub fn shape_matched_string(old: &str, local: i64, offset_min: i64) -> Option<String> {
    use crate::util::{civil_of, fmt_iso};
    if old.len() < 19 || !old.is_char_boundary(19) {
        return None;
    }
    let rest = &old[19..];
    let (frac, tail) = if let Some(r) = rest.strip_prefix('.') {
        let n = r.chars().take_while(|c| c.is_ascii_digit()).count();
        (format!(".{}", "0".repeat(n)), &r[n..])
    } else {
        (String::new(), rest)
    };
    let sign = if offset_min < 0 { '-' } else { '+' };
    let (hh, mm) = (offset_min.abs() / 60, offset_min.abs() % 60);
    let (instant, zone) = match tail {
        "" => (local, String::new()),
        "Z" => (local - offset_min * 60, "Z".to_string()),
        t if t.len() == 5 && (t.starts_with('+') || t.starts_with('-')) => (local, format!("{sign}{hh:02}{mm:02}")),
        t if t.len() == 6 && (t.starts_with('+') || t.starts_with('-')) && t.as_bytes()[3] == b':' => (local, format!("{sign}{hh:02}:{mm:02}")),
        t if t.len() == 3 && (t.starts_with('+') || t.starts_with('-')) && mm == 0 => (local, format!("{sign}{hh:02}")),
        _ => return None,
    };
    let _ = civil_of;
    let s = format!("{}{frac}{zone}", fmt_iso(instant));
    (s.len() == old.len()).then_some(s)
}

// ---- synthetic fixture: hand-built version 1 file with 64-bit atom sizes, moov at the end ----

fn atom(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend(t);
    v.extend(body);
    v
}

fn atom_large(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = 1u32.to_be_bytes().to_vec();
    v.extend(t);
    v.extend(((body.len() + 16) as u64).to_be_bytes());
    v.extend(body);
    v
}

pub fn build_v1_file(old_utc: i64) -> Vec<u8> {
    let t = (old_utc + QT_EPOCH_DELTA) as u64;
    let ver1 = |len: usize| {
        let mut b = vec![1u8, 0, 0, 0];
        b.extend(t.to_be_bytes());
        b.extend(t.to_be_bytes());
        b.resize(len, 0);
        b
    };
    let mvhd = atom(b"mvhd", &ver1(112));
    let tkhd = atom(b"tkhd", &ver1(96));
    let mdhd = atom(b"mdhd", &ver1(36));
    let mdia = atom(b"mdia", &mdhd);
    let trak = atom(b"trak", &[tkhd, mdia].concat());
    let moov = atom_large(b"moov", &[mvhd, trak].concat());
    let mut out = atom(b"ftyp", &[b"isom".to_vec(), 0u32.to_be_bytes().to_vec(), b"isom".to_vec()].concat());
    out.extend(atom_large(b"mdat", &[0x5a; 64]));
    out.extend(moov);
    out
}
