//! Hand-built ISO base media files (MP4, MOV, 3GP, M4V, M4A) with known atom layouts.

use crate::util::be32;

/// Seconds between 1904-01-01 and 1970-01-01.
pub const QT_EPOCH_DELTA: i64 = 2_082_844_800;

/// Layout and content switches of a generated movie file.
#[derive(Debug, Clone)]
pub struct Mp4Opts {
    /// Major brand in `ftyp`, for example `isom`, `qt  `, `M4A `, `3gp4`.
    pub brand: [u8; 4],
    /// 0 for 32-bit date fields, 1 for 64-bit date fields.
    pub version: u8,
    /// Creation time of every header atom, Unix seconds in UTC.
    pub created: i64,
    /// Modification time of every header atom, Unix seconds in UTC.
    pub modified: i64,
    /// `moov` after `mdat` (true) or before it (false).
    pub moov_last: bool,
    /// Write `moov` with a 64-bit extended size.
    pub large_moov: bool,
    /// Number of `trak` atoms.
    pub tracks: usize,
    /// A `com.apple.quicktime.creationdate` string to store in `moov/meta`.
    pub keys_creation_date: Option<String>,
    /// An iTunes `(c)day` string to store in `moov/udta/meta/ilst`.
    pub itunes_day: Option<String>,
    /// Payload bytes of `mdat`.
    pub mdat_len: usize,
    /// Mark the tracks as sound tracks (`hdlr` of type `soun`), as an audio reader expects.
    pub audio: bool,
}

impl Default for Mp4Opts {
    fn default() -> Self {
        Self {
            brand: *b"isom",
            version: 0,
            created: 0,
            modified: 0,
            moov_last: false,
            large_moov: false,
            tracks: 1,
            keys_creation_date: None,
            itunes_day: None,
            mdat_len: 64,
            audio: false,
        }
    }
}

impl Mp4Opts {
    pub fn with_time(mut self, unix_utc: i64) -> Self {
        self.created = unix_utc;
        self.modified = unix_utc;
        self
    }
}

pub fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = be32((body.len() + 8) as u32).to_vec();
    v.extend(kind);
    v.extend(body);
    v
}

pub fn atom_large(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = be32(1).to_vec();
    v.extend(kind);
    v.extend(((body.len() + 16) as u64).to_be_bytes());
    v.extend(body);
    v
}

fn qt_seconds(unix: i64) -> u64 {
    (unix + QT_EPOCH_DELTA).max(0) as u64
}

/// Version/flags, creation, modification, then `rest` zero-padded to `total` body bytes.
fn header_body(version: u8, created: i64, modified: i64, total: usize) -> Vec<u8> {
    let mut b = vec![version, 0, 0, 0];
    if version == 1 {
        b.extend(qt_seconds(created).to_be_bytes());
        b.extend(qt_seconds(modified).to_be_bytes());
    } else {
        b.extend((qt_seconds(created) as u32).to_be_bytes());
        b.extend((qt_seconds(modified) as u32).to_be_bytes());
    }
    b.resize(total, 0);
    b
}

fn data_atom(text: &str) -> Vec<u8> {
    let mut body = be32(1).to_vec();
    body.extend(be32(0));
    body.extend(text.as_bytes());
    atom(b"data", &body)
}

fn keys_meta(date: &str) -> Vec<u8> {
    let name = b"com.apple.quicktime.creationdate";
    let mut entry = be32((name.len() + 8) as u32).to_vec();
    entry.extend(b"mdta");
    entry.extend(name);
    let mut keys_body = vec![0, 0, 0, 0];
    keys_body.extend(be32(1));
    keys_body.extend(entry);
    let mut hdlr_body = vec![0u8; 8];
    hdlr_body.extend(b"mdta");
    hdlr_body.extend([0u8; 13]);
    let item = atom(&[0, 0, 0, 1], &data_atom(date));
    let ilst = atom(b"ilst", &item);
    atom(
        b"meta",
        &[atom(b"hdlr", &hdlr_body), atom(b"keys", &keys_body), ilst].concat(),
    )
}

fn udta_day(day: &str) -> Vec<u8> {
    let mut hdlr_body = vec![0u8; 8];
    hdlr_body.extend(b"mdir");
    hdlr_body.extend([0u8; 13]);
    let item = atom(&[0xA9, b'd', b'a', b'y'], &data_atom(day));
    let ilst = atom(b"ilst", &item);
    let mut meta_body = vec![0, 0, 0, 0];
    meta_body.extend(atom(b"hdlr", &hdlr_body));
    meta_body.extend(ilst);
    atom(b"udta", &atom(b"meta", &meta_body))
}

fn trak(o: &Mp4Opts, id: u32) -> Vec<u8> {
    let tkhd_len = if o.version == 1 { 92 } else { 80 };
    let mut tkhd = header_body(o.version, o.created, o.modified, tkhd_len);
    let id_at = if o.version == 1 { 20 } else { 12 };
    tkhd[id_at..id_at + 4].copy_from_slice(&be32(id));
    let mdhd_len = if o.version == 1 { 32 } else { 20 };
    let mut mdhd = header_body(o.version, o.created, o.modified, mdhd_len);
    let ts_at = if o.version == 1 { 20 } else { 12 };
    mdhd[ts_at..ts_at + 4].copy_from_slice(&be32(1000));
    let mut mdia_body = atom(b"mdhd", &mdhd);
    if o.audio {
        let mut hdlr = vec![0u8; 8];
        hdlr.extend(b"soun");
        hdlr.extend([0u8; 13]);
        mdia_body.extend(atom(b"hdlr", &hdlr));
    }
    let mdia = atom(b"mdia", &mdia_body);
    atom(b"trak", &[atom(b"tkhd", &tkhd), mdia].concat())
}

fn moov(o: &Mp4Opts) -> Vec<u8> {
    let mvhd_len = if o.version == 1 { 108 } else { 96 };
    let mut mvhd = header_body(o.version, o.created, o.modified, mvhd_len);
    let ts_at = if o.version == 1 { 20 } else { 12 };
    mvhd[ts_at..ts_at + 4].copy_from_slice(&be32(1000));
    let mut body = atom(b"mvhd", &mvhd);
    for i in 0..o.tracks {
        body.extend(trak(o, i as u32 + 1));
    }
    if let Some(d) = &o.keys_creation_date {
        body.extend(keys_meta(d));
    }
    if let Some(d) = &o.itunes_day {
        body.extend(udta_day(d));
    }
    if o.large_moov {
        atom_large(b"moov", &body)
    } else {
        atom(b"moov", &body)
    }
}

/// Builds a movie file from the options.
pub fn mp4(o: &Mp4Opts) -> Vec<u8> {
    let mut ftyp = o.brand.to_vec();
    ftyp.extend(be32(0));
    ftyp.extend(o.brand);
    let mut out = atom(b"ftyp", &ftyp);
    let mdat = atom(b"mdat", &vec![0x5Au8; o.mdat_len]);
    if o.moov_last {
        out.extend(mdat);
        out.extend(moov(o));
    } else {
        out.extend(moov(o));
        out.extend(mdat);
    }
    out
}

/// Cuts the file inside the `moov` atom so a child leaves its parent (a damaged tree).
pub fn truncated(mut bytes: Vec<u8>, keep: usize) -> Vec<u8> {
    bytes.truncate(keep);
    bytes
}
