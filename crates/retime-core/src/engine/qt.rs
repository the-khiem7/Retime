//! Native QuickTime / ISO base media atom walker (read side).
//!
//! Reads the raw creation and modification seconds of `mvhd`, every `tkhd` and every `mdhd`
//! (version 0 holds 32-bit values, version 1 holds 64-bit values), the `moov` position, and the
//! `com.apple.quicktime.creationdate` string when it exists. It never trusts a size that leaves
//! its parent: a damaged tree is an error (WRT-3). Phase 3 adds the in-place patch on top of
//! the offsets this scan returns.

use crate::error::{Error, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Seconds between 1904-01-01 00:00:00 UTC and 1970-01-01 00:00:00 UTC.
pub const QT_EPOCH_DELTA: i64 = 2_082_844_800;

/// Which header atom a field belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
