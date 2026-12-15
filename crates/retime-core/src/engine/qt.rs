//! Native QuickTime / ISO base media atom walker (read side).
//!
//! Reads the raw creation and modification seconds of `mvhd`, every `tkhd` and every `mdhd`
//! (version 0 holds 32-bit values, version 1 holds 64-bit values), the `moov` position, and the
//! `com.apple.quicktime.creationdate` string when it exists. It never trusts a size that leaves
//! its parent: a damaged tree is an error (WRT-3).
//!
//! The write side (`plan_patch`, `write_patch`, `revert_patch`) patches those fields in place with
//! fixed-width writes: the file never changes length, the seconds are UTC computed by Retime from the
//! chosen zone (RTM-D29), and `Keys:CreationDate` is rewritten in the shape of the string already
//! there (RTM-D24). The caller journals the `Patch` before `write_patch` (SAF-2).
use crate::error::{Error, Result};
use crate::time::Wall;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Seconds between 1904-01-01 00:00:00 UTC and 1970-01-01 00:00:00 UTC.
pub const QT_EPOCH_DELTA: i64 = 2_082_844_800;

/// Which header atom a field belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    Mvhd,
    Tkhd,
    Mdhd,
}

/// The creation and modification seconds of one header atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    pub kind: FieldKind,
    /// File offset of the creation time; the modification time follows at `offset + width`.
    pub offset: u64,
    /// 4 for a version 0 atom, 8 for a version 1 atom.
    pub width: u8,
    /// Seconds since 1904-01-01 00:00:00 UTC.
    pub creation: u64,
    pub modification: u64,
}

/// A `com.apple.quicktime.creationdate` string and where it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeysItem {
    pub data_offset: u64,
    pub len: usize,
    pub text: String,
}

/// The result of walking one file.
#[derive(Debug, Clone)]
pub struct Scan {
    pub fields: Vec<Field>,
    pub keys: Option<KeysItem>,
    pub moov_at_end: bool,
    pub moov_large_size: bool,
}

impl Scan {
    /// The movie header (`mvhd`) field, the date shown for a movie file.
    pub fn movie_header(&self) -> Option<&Field> {
        self.fields.iter().find(|f| f.kind == FieldKind::Mvhd)
    }
}

/// QuickTime seconds as Unix seconds (zero maps to 1904-01-01).
pub fn to_unix(qt_seconds: u64) -> i64 {
    i64::try_from(qt_seconds).unwrap_or(i64::MAX) - QT_EPOCH_DELTA
}

#[derive(Debug, Clone, Copy)]
struct Atom {
    typ: [u8; 4],
    body: u64,
    end: u64,
    large: bool,
}

struct Walker<'a> {
    file: File,
    path: &'a Path,
}

impl Walker<'_> {
    fn damaged(&self, reason: String) -> Error {
        Error::Damaged {
            path: self.path.to_path_buf(),
            reason,
        }
    }

    fn read_at(&mut self, pos: u64, buf: &mut [u8]) -> Result<()> {
        self.file
            .seek(SeekFrom::Start(pos))
            .and_then(|_| self.file.read_exact(buf))
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::UnexpectedEof {
                    self.damaged(format!("file ends inside an atom at offset {pos}"))
                } else {
                    Error::io(self.path, e)
                }
            })
    }

    fn children(&mut self, start: u64, end: u64) -> Result<Vec<Atom>> {
        let mut atoms = Vec::new();
        let mut pos = start;
        while pos + 8 <= end {
            let mut h = [0u8; 8];
            self.read_at(pos, &mut h)?;
            let size = u64::from(u32::from_be_bytes([h[0], h[1], h[2], h[3]]));
            let typ = [h[4], h[5], h[6], h[7]];
            let (header, total, large) = match size {
                1 => {
                    let mut l = [0u8; 8];
                    self.read_at(pos + 8, &mut l)?;
                    (16, u64::from_be_bytes(l), true)
                }
                0 => (8, end - pos, false),
                s => (8, s, false),
            };
            if total < header || pos + total > end {
                return Err(self.damaged(format!(
                    "atom '{}' at {pos} has size {total} and leaves its parent (ends at {end})",
                    String::from_utf8_lossy(&typ)
                )));
            }
            atoms.push(Atom {
                typ,
                body: pos + header,
                end: pos + total,
                large,
            });
            pos += total;
        }
        Ok(atoms)
    }

    fn field(&mut self, a: &Atom, kind: FieldKind) -> Result<Field> {
        let mut ver = [0u8; 4];
        self.read_at(a.body, &mut ver)?;
        let (width, need) = match ver[0] {
            0 => (4u8, 8u64),
            1 => (8u8, 16u64),
            v => return Err(self.damaged(format!("{kind:?} has unsupported version {v}"))),
        };
        if a.body + 4 + need > a.end {
            return Err(self.damaged(format!("{kind:?} is too short for version {}", ver[0])));
        }
        let mut buf = [0u8; 16];
        let n = usize::from(width) * 2;
        self.read_at(a.body + 4, &mut buf[..n])?;
        let rd = |s: &[u8]| s.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
        let w = usize::from(width);
        Ok(Field {
            kind,
            offset: a.body + 4,
            width,
            creation: rd(&buf[..w]),
            modification: rd(&buf[w..2 * w]),
        })
    }

    fn keys(&mut self, meta: &Atom) -> Result<Option<KeysItem>> {
        // `meta` is a full box in ISO files and a plain container in older QuickTime movies.
        let mut start = meta.body;
        let mut probe = [0u8; 8];
        if meta.body + 8 > meta.end {
            return Ok(None);
        }
        self.read_at(start, &mut probe)?;
        if &probe[4..8] != b"hdlr" {
            start += 4;
        }
        let kids = self.children(start, meta.end)?;
        let (Some(keys), Some(ilst)) = (
            kids.iter().find(|a| &a.typ == b"keys").copied(),
            kids.iter().find(|a| &a.typ == b"ilst").copied(),
        ) else {
            return Ok(None);
        };
        let mut c = [0u8; 4];
        self.read_at(keys.body + 4, &mut c)?;
        let count = u32::from_be_bytes(c);
        let mut pos = keys.body + 8;
        let mut index = None;
        for i in 1..=count {
            let mut h = [0u8; 8];
            self.read_at(pos, &mut h)?;
            let sz = u64::from(u32::from_be_bytes([h[0], h[1], h[2], h[3]]));
            if sz < 8 || pos + sz > keys.end {
                return Err(self.damaged("damaged keys entry".to_string()));
            }
            let mut name = vec![0u8; usize::try_from(sz - 8).unwrap_or(0)];
            self.read_at(pos + 8, &mut name)?;
            if name == b"com.apple.quicktime.creationdate" {
                index = Some(i);
            }
            pos += sz;
        }
        let Some(index) = index else { return Ok(None) };
        for item in self.children(ilst.body, ilst.end)? {
            if u32::from_be_bytes(item.typ) != index {
                continue;
            }
            for d in self.children(item.body, item.end)? {
                if &d.typ == b"data" && d.end >= d.body + 8 {
                    let len = usize::try_from(d.end - d.body - 8).unwrap_or(0);
                    let mut s = vec![0u8; len];
                    self.read_at(d.body + 8, &mut s)?;
                    return Ok(Some(KeysItem {
                        data_offset: d.body + 8,
                        len,
                        text: String::from_utf8_lossy(&s).into_owned(),
                    }));
                }
            }
        }
        Ok(None)
    }
}

/// Walks the atom tree of `path`. A size that leaves its parent, a truncated file or a file with
/// no `moov` or `mvhd` atom is a `Damaged` error.
pub fn scan(path: &Path) -> Result<Scan> {
    let file = File::open(path).map_err(|e| Error::io(path, e))?;
    let len = file.metadata().map_err(|e| Error::io(path, e))?.len();
    let mut w = Walker { file, path };
    let top = w.children(0, len)?;
    let Some(moov) = top.iter().find(|a| &a.typ == b"moov").copied() else {
        return Err(w.damaged("no moov atom".to_string()));
    };
    let moov_at_end = top
        .iter()
        .rev()
        .find(|a| &a.typ != b"free" && &a.typ != b"skip")
        .is_some_and(|a| &a.typ == b"moov");
    let mut fields = Vec::new();
    let mut keys = None;
    let mut saw_mvhd = false;
    for a in w.children(moov.body, moov.end)? {
        match &a.typ {
            b"mvhd" => {
                fields.push(w.field(&a, FieldKind::Mvhd)?);
                saw_mvhd = true;
            }
            b"trak" => {
                for t in w.children(a.body, a.end)? {
                    match &t.typ {
                        b"tkhd" => fields.push(w.field(&t, FieldKind::Tkhd)?),
                        b"mdia" => {
                            for m in w.children(t.body, t.end)? {
                                if &m.typ == b"mdhd" {
                                    fields.push(w.field(&m, FieldKind::Mdhd)?);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            b"meta" if keys.is_none() => {
                keys = w.keys(&a)?;
            }
            _ => {}
        }
    }
    if !saw_mvhd {
        return Err(w.damaged("no mvhd atom".to_string()));
    }
    Ok(Scan {
        fields,
        keys,
        moov_at_end,
        moov_large_size: moov.large,
    })
}

// ---------------------------------------------------------------------------------------------
// Write side: in-place patch

/// The instant and wall clock a file is to be stamped with.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    /// The instant, Unix seconds (the UTC the atoms get).
    pub unix: i64,
    /// The wall clock in the chosen zone (for the `Keys` string).
    pub wall: Wall,
    /// The zone offset at that instant, seconds east of UTC.
    pub offset_seconds: i32,
}

/// The values one header atom held before the patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub kind: FieldKind,
    pub width: u8,
    pub old_creation: u64,
    pub old_modification: u64,
}

/// The `Keys:CreationDate` string before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeysChange {
    pub old: String,
    pub new: String,
}

/// Everything a patch changes, with the original values: this is what the journal stores before
/// the first byte is written (SAF-2). The file length never changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    /// The new creation and modification seconds since 1904, for every header atom.
    pub new_seconds: u64,
    pub fields: Vec<FieldChange>,
    pub keys: Option<KeysChange>,
    /// Row warnings, for example a `Keys` string of unknown shape (RTM-D24).
    pub warnings: Vec<String>,
}

/// QuickTime seconds of a Unix instant; `None` before 1904.
pub fn to_qt_seconds(unix: i64) -> Option<u64> {
    u64::try_from(unix.checked_add(QT_EPOCH_DELTA)?).ok()
}

fn enc(v: u64, width: u8) -> Vec<u8> {
    v.to_be_bytes()[8 - usize::from(width)..].to_vec()
}

fn digits(s: &[u8]) -> bool {
    s.iter().all(u8::is_ascii_digit)
}

/// Builds a replacement for an existing `com.apple.quicktime.creationdate` string with the same
/// length and layout: the same fraction digits and the same zone style (`Z`, `+HHMM`, `+HH:MM`,
/// `+HH` or none). `Z` carries the UTC wall clock; every other style the local wall clock with the
/// offset. `None` when the old string has no recognised shape or the new one would differ in length.
pub fn shape_matched_string(old: &str, target: &Target) -> Option<String> {
    let b = old.as_bytes();
    let shape_ok = b.len() >= 19
        && digits(&b[0..4])
        && b[4] == b'-'
        && digits(&b[5..7])
        && b[7] == b'-'
        && digits(&b[8..10])
        && b[10] == b'T'
        && digits(&b[11..13])
        && b[13] == b':'
        && digits(&b[14..16])
        && b[16] == b':'
        && digits(&b[17..19]);
    if !shape_ok {
        return None;
    }
    let rest = &old[19..];
    let (frac, tail) = match rest.strip_prefix('.') {
        Some(r) => {
            let n = r.bytes().take_while(u8::is_ascii_digit).count();
            if n == 0 {
                return None;
            }
            (format!(".{}", "0".repeat(n)), &r[n..])
        }
        None => (String::new(), rest),
    };
    let off = target.offset_seconds;
    let sign = if off < 0 { '-' } else { '+' };
    let (hh, mm) = (off.unsigned_abs() / 3600, off.unsigned_abs() % 3600 / 60);
    let tb = tail.as_bytes();
    let signed = |n: usize| tb.len() == n && (tb[0] == b'+' || tb[0] == b'-');
    let (wall, zone) = match tail {
        "" => (target.wall, String::new()),
        "Z" => (crate::time::utc_wall(target.unix).ok()?, "Z".to_string()),
        _ if signed(5) && digits(&tb[1..5]) => (target.wall, format!("{sign}{hh:02}{mm:02}")),
        _ if signed(6) && digits(&tb[1..3]) && tb[3] == b':' && digits(&tb[4..6]) => {
            (target.wall, format!("{sign}{hh:02}:{mm:02}"))
        }
        _ if signed(3) && digits(&tb[1..3]) && mm == 0 => (target.wall, format!("{sign}{hh:02}")),
        _ => return None,
    };
    let s = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{frac}{zone}",
        wall.year(),
        wall.month(),
        wall.day(),
        wall.hour(),
        wall.minute(),
        wall.second()
    );
    (s.len() == old.len()).then_some(s)
}

/// Scans `path` and decides the patch without writing anything. A damaged atom tree is refused
/// (`Damaged`) and a date a version 0 atom cannot hold is an error; a `Keys` string of unknown
/// shape stays and adds a warning.
pub fn plan_patch(path: &Path, target: &Target) -> Result<Patch> {
    let s = scan(path)?;
    let Some(secs) = to_qt_seconds(target.unix) else {
        return Err(Error::Time(format!("{} is before 1904", target.unix)));
    };
    if s.fields.iter().any(|f| f.width == 4) && secs > u64::from(u32::MAX) {
        return Err(Error::Time(
            "the date does not fit a version 0 (32-bit) QuickTime atom".to_string(),
        ));
    }
    let mut warnings = Vec::new();
    let keys = match &s.keys {
        None => None,
        Some(k) => match shape_matched_string(&k.text, target) {
            Some(new) => Some(KeysChange {
                old: k.text.clone(),
                new,
            }),
            None => {
                warnings.push(format!(
                    "Keys:CreationDate '{}' has an unknown shape and was left unchanged",
                    k.text
                ));
                None
            }
        },
    };
    Ok(Patch {
        new_seconds: secs,
        fields: s
            .fields
            .iter()
            .map(|f| FieldChange {
                kind: f.kind,
                width: f.width,
                old_creation: f.creation,
                old_modification: f.modification,
            })
            .collect(),
        keys,
        warnings,
    })
}

fn same_layout(scan: &Scan, fields: &[FieldChange]) -> bool {
    scan.fields.len() == fields.len()
        && scan
            .fields
            .iter()
            .zip(fields)
            .all(|(a, b)| a.kind == b.kind && a.width == b.width)
}

fn write_at(file: &mut File, path: &Path, offset: u64, bytes: &[u8]) -> Result<()> {
    file.seek(SeekFrom::Start(offset))
        .and_then(|_| file.write_all(bytes))
        .map_err(|e| Error::io(path, e))
}

/// Writes the values of `values` (creation, modification per field, in scan order) and the Keys
/// text into the file in place.
fn write_values(path: &Path, scan: &Scan, values: &[(u64, u64)], keys: Option<&str>) -> Result<()> {
    // A read-only file is made writable for the patch and read-only again afterwards (SAF-1).
    let perm = std::fs::metadata(path)
        .map_err(|e| Error::io(path, e))?
        .permissions();
    if !perm.readonly() {
        return write_values_open(path, scan, values, keys);
    }
    let mut writable = perm.clone();
    #[allow(clippy::permissions_set_readonly_false)]
    writable.set_readonly(false);
    std::fs::set_permissions(path, writable).map_err(|e| Error::io(path, e))?;
    let r = write_values_open(path, scan, values, keys);
    let back = std::fs::set_permissions(path, perm).map_err(|e| Error::io(path, e));
    r.and(back)
}

fn write_values_open(path: &Path, scan: &Scan, values: &[(u64, u64)], keys: Option<&str>) -> Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| Error::io(path, e))?;
    for (fl, (c, m)) in scan.fields.iter().zip(values) {
        let mut b = enc(*c, fl.width);
        b.extend(enc(*m, fl.width));
        write_at(&mut f, path, fl.offset, &b)?;
    }
    if let (Some(k), Some(text)) = (&scan.keys, keys) {
        if text.len() == k.len {
            write_at(&mut f, path, k.data_offset, text.as_bytes())?;
        }
    }
    f.flush().map_err(|e| Error::io(path, e))
}

/// Applies `patch` in place, re-scans the file and compares every field. On any mismatch or write
/// error the original values are written back and the error is returned, so a failed patch leaves
/// the bytes as they were. The patch is not flushed to disk (SAF-2); the journal entry is.
pub fn write_patch(path: &Path, patch: &Patch) -> Result<()> {
    let before = scan(path)?;
    if !same_layout(&before, &patch.fields)
        || before
            .fields
            .iter()
            .zip(&patch.fields)
            .any(|(a, b)| a.creation != b.old_creation || a.modification != b.old_modification)
    {
        return Err(Error::Changed {
            path: path.to_path_buf(),
            reason: "the atoms differ from the planned patch".to_string(),
        });
    }
    let olds: Vec<(u64, u64)> = patch
        .fields
        .iter()
        .map(|f| (f.old_creation, f.old_modification))
        .collect();
    let old_keys = patch.keys.as_ref().map(|k| k.old.as_str());
    let news = vec![(patch.new_seconds, patch.new_seconds); patch.fields.len()];
    let new_keys = patch.keys.as_ref().map(|k| k.new.as_str());
    let attempt = write_values(path, &before, &news, new_keys).and_then(|()| {
        let after = scan(path)?;
        let fields_ok = same_layout(&after, &patch.fields)
            && after
                .fields
                .iter()
                .all(|f| f.creation == patch.new_seconds && f.modification == patch.new_seconds);
        let keys_ok = match (&patch.keys, &after.keys) {
            (None, _) => true,
            (Some(k), Some(a)) => a.text == k.new,
            (Some(_), None) => false,
        };
        if fields_ok && keys_ok {
            Ok(())
        } else {
            Err(Error::VerifyFailed {
                path: path.to_path_buf(),
                reason: "the atoms read back differ from the patch".to_string(),
            })
        }
    });
    if let Err(e) = attempt {
        // Put the original values back; the first error is the one worth reporting.
        if let Err(restore_error) = write_values(path, &before, &olds, old_keys) {
            tracing::error!(target: "retime::qt", path = %path.display(), error = %restore_error, "restore after a failed patch failed");
        }
        return Err(e);
    }
    Ok(())
}

/// Writes the original values back (undo and crash recovery). Idempotent: a field that already
/// holds the old value stays; a field that holds neither the old nor the new value means the file
/// changed since the run and is refused (`Changed`) with the file untouched.
pub fn revert_patch(path: &Path, patch: &Patch) -> Result<()> {
    let s = scan(path)?;
    if !same_layout(&s, &patch.fields) {
        return Err(Error::Changed {
            path: path.to_path_buf(),
            reason: "the atom layout differs from the journal".to_string(),
        });
    }
    let mut values = Vec::with_capacity(patch.fields.len());
    for (cur, want) in s.fields.iter().zip(&patch.fields) {
        let is_new = cur.creation == patch.new_seconds && cur.modification == patch.new_seconds;
        let is_old = cur.creation == want.old_creation && cur.modification == want.old_modification;
        if !is_new && !is_old {
            return Err(Error::Changed {
                path: path.to_path_buf(),
                reason: format!("a {:?} atom holds neither the old nor the new date", want.kind),
            });
        }
        values.push((want.old_creation, want.old_modification));
    }
    let mut keys_text = None;
    if let Some(k) = &patch.keys {
        match &s.keys {
            Some(cur) if cur.text == k.new || cur.text == k.old => keys_text = Some(k.old.as_str()),
            _ => {
                return Err(Error::Changed {
                    path: path.to_path_buf(),
                    reason: "the Keys creation date holds neither the old nor the new text".to_string(),
                })
            }
        }
    }
    write_values(path, &s, &values, keys_text)?;
    let after = scan(path)?;
    let ok = after
        .fields
        .iter()
        .zip(&patch.fields)
        .all(|(a, b)| a.creation == b.old_creation && a.modification == b.old_modification);
    if ok {
        Ok(())
    } else {
        Err(Error::VerifyFailed {
            path: path.to_path_buf(),
            reason: "the atoms read back differ from the original values".to_string(),
        })
    }
}
