//! Audio and other container fixtures: MP3, FLAC, WAV, Ogg Vorbis, AAC (ADTS), AVI, MKV, MPEG.

use crate::util::{be32, le16, le32, ogg_crc};

fn synchsafe(v: u32) -> [u8; 4] {
    [
        (v >> 21) as u8 & 0x7F,
        (v >> 14) as u8 & 0x7F,
        (v >> 7) as u8 & 0x7F,
        v as u8 & 0x7F,
    ]
}

fn id3_text_frame(id: &[u8; 4], text: &str, v24: bool) -> Vec<u8> {
    let mut body = vec![3u8];
    body.extend(text.as_bytes());
    if !v24 {
        body[0] = 0;
    }
    let mut f = id.to_vec();
    if v24 {
        f.extend(synchsafe(body.len() as u32));
    } else {
        f.extend(be32(body.len() as u32));
    }
    f.extend([0, 0]);
    f.extend(body);
    f
}

/// ID3v2 tag fields. Version 2.4 writes `TDRC`; version 2.3 writes `TYER`, `TDAT`, `TIME` when given.
#[derive(Debug, Clone, Default)]
pub struct Mp3Tag {
    /// `TDRC` value such as `2025-01-05T22:07:23` (ID3v2.4 only).
    pub tdrc: Option<String>,
    /// `TYER` value such as `2025` (ID3v2.3 only).
    pub tyer: Option<String>,
    /// `TDAT` value `DDMM` (ID3v2.3 only).
    pub tdat: Option<String>,
    /// `TIME` value `HHMM` (ID3v2.3 only).
    pub time: Option<String>,
}

/// An MP3 file: an ID3v2 tag followed by silent MPEG-1 Layer III frames (128 kbit/s, 44.1 kHz).
pub fn mp3(tag: &Mp3Tag, v24: bool) -> Vec<u8> {
    let mut frames = Vec::new();
    if v24 {
        if let Some(v) = &tag.tdrc {
            frames.extend(id3_text_frame(b"TDRC", v, true));
        }
    } else {
        if let Some(v) = &tag.tyer {
            frames.extend(id3_text_frame(b"TYER", v, false));
        }
        if let Some(v) = &tag.tdat {
            frames.extend(id3_text_frame(b"TDAT", v, false));
        }
        if let Some(v) = &tag.time {
            frames.extend(id3_text_frame(b"TIME", v, false));
        }
    }
    let mut out = b"ID3".to_vec();
    out.extend([if v24 { 4 } else { 3 }, 0, 0]);
    out.extend(synchsafe(frames.len() as u32));
    out.extend(frames);
    for _ in 0..6 {
        let mut frame = vec![0xFF, 0xFB, 0x90, 0x00];
        frame.resize(417, 0);
        out.extend(frame);
    }
    out
}

fn vorbis_comment_body(vendor: &str, comments: &[(&str, &str)]) -> Vec<u8> {
    let mut b = le32(vendor.len() as u32).to_vec();
    b.extend(vendor.as_bytes());
    b.extend(le32(comments.len() as u32));
    for (k, v) in comments {
        let s = format!("{k}={v}");
        b.extend(le32(s.len() as u32));
        b.extend(s.as_bytes());
    }
    b
}

/// A FLAC file with STREAMINFO and a Vorbis comment block (no audio frames).
pub fn flac(comments: &[(&str, &str)]) -> Vec<u8> {
    let mut out = b"fLaC".to_vec();
    let mut si = vec![0x10, 0x00, 0x10, 0x00, 0, 0, 0, 0, 0, 0];
    // 44100 Hz, 1 channel (stored as 0), 16 bits (stored as 15), 44100 samples: 20 + 3 + 5 + 36 bits.
    let packed: u64 = (44_100u64 << 44) | (15u64 << 36) | 44_100u64;
    si.extend(packed.to_be_bytes());
    si.extend([0u8; 16]);
    out.extend([0x00, 0, 0, si.len() as u8]);
    out.extend(si);
    let vc = vorbis_comment_body("retime-fixtures", comments);
    out.extend([
        0x84,
        (vc.len() >> 16) as u8,
        (vc.len() >> 8) as u8,
        vc.len() as u8,
    ]);
    out.extend(vc);
    out
}

fn riff_chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend(le32(body.len() as u32));
    v.extend(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

/// A PCM WAV file (8 kHz, mono, 16 bit, 100 samples), with RIFF INFO `ICRD` when given.
pub fn wav(icrd: Option<&str>) -> Vec<u8> {
    let mut fmt = le16(1).to_vec();
    fmt.extend(le16(1));
    fmt.extend(le32(8000));
    fmt.extend(le32(16_000));
    fmt.extend(le16(2));
    fmt.extend(le16(16));
    let mut body = b"WAVE".to_vec();
    body.extend(riff_chunk(b"fmt ", &fmt));
    body.extend(riff_chunk(b"data", &[0u8; 200]));
    if let Some(d) = icrd {
        let mut text = d.as_bytes().to_vec();
        text.push(0);
        let mut list = b"INFO".to_vec();
        list.extend(riff_chunk(b"ICRD", &text));
        body.extend(riff_chunk(b"LIST", &list));
    }
    let mut out = b"RIFF".to_vec();
    out.extend(le32(body.len() as u32));
    out.extend(body);
    out
}

fn ogg_page(header_type: u8, serial: u32, seq: u32, packets: &[Vec<u8>], granule: u64) -> Vec<u8> {
    let mut segs: Vec<u8> = Vec::new();
    let mut payload: Vec<u8> = Vec::new();
    for p in packets {
        let mut left = p.len();
        while left >= 255 {
            segs.push(255);
            left -= 255;
        }
        segs.push(left as u8);
        payload.extend(p);
    }
    let mut page = b"OggS".to_vec();
    page.push(0);
    page.push(header_type);
    page.extend(granule.to_le_bytes());
    page.extend(le32(serial));
    page.extend(le32(seq));
    page.extend(le32(0));
    page.push(segs.len() as u8);
    page.extend(segs);
    page.extend(payload);
    let crc = ogg_crc(&page);
    page[22..26].copy_from_slice(&le32(crc));
    page
}

/// An Ogg Vorbis file with identification, comment and setup headers (no audio).
pub fn ogg(comments: &[(&str, &str)]) -> Vec<u8> {
    let mut id = vec![1u8];
    id.extend(b"vorbis");
    id.extend(le32(0));
    id.push(1);
    id.extend(le32(44_100));
    id.extend(le32(0));
    id.extend(le32(128_000));
    id.extend(le32(0));
    id.push(0xB8);
    id.push(1);
    let mut comment = vec![3u8];
    comment.extend(b"vorbis");
    comment.extend(vorbis_comment_body("retime-fixtures", comments));
    comment.push(1);
    let mut setup = vec![5u8];
    setup.extend(b"vorbis");
    setup.extend([0u8; 8]);
    let mut out = ogg_page(0x02, 1, 0, &[id], 0);
    out.extend(ogg_page(0x00, 1, 1, &[comment, setup], 0));
    out
}

/// An AAC stream of three ADTS frames (no tag container, so no date can be stored).
pub fn aac() -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..3 {
        let len = 7 + 16;
        let mut h = vec![0xFF, 0xF1, 0x50, 0x80, 0, 0x1F, 0xFC];
        h[3] = 0x80 | ((len >> 11) as u8 & 0x03);
        h[4] = (len >> 3) as u8;
        h[5] = (((len & 0x07) as u8) << 5) | 0x1F;
        out.extend(h);
        out.extend([0u8; 16]);
    }
    out
}

/// An AVI file whose header list is followed by an `IDIT` chunk holding `idit` (for example
/// `Sun Jan 05 22:07:23 2025`).
pub fn avi(idit: Option<&str>) -> Vec<u8> {
    let avih = vec![0u8; 56];
    let mut hdrl = b"hdrl".to_vec();
    hdrl.extend(riff_chunk(b"avih", &avih));
    let mut body = b"AVI ".to_vec();
    body.extend(riff_chunk(b"LIST", &hdrl));
    if let Some(t) = idit {
        let mut text = t.as_bytes().to_vec();
        text.extend([b'\n', 0]);
        body.extend(riff_chunk(b"IDIT", &text));
    }
    body.extend(riff_chunk(b"LIST", b"movi"));
    let mut out = b"RIFF".to_vec();
    out.extend(le32(body.len() as u32));
    out.extend(body);
    out
}

fn ebml_size(len: usize) -> Vec<u8> {
    // 8-byte length: marker 0x01 then seven bytes.
    let mut v = vec![0x01];
    v.extend(&(len as u64).to_be_bytes()[1..]);
    v
}

fn ebml_element(id: &[u8], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend(ebml_size(body.len()));
    v.extend(body);
    v
}

/// A Matroska or WebM file with a segment info element; `date_utc_ns` is nanoseconds since
/// 2001-01-01 00:00:00 UTC for the `DateUTC` element.
pub fn mkv(doc_type: &str, date_utc_ns: Option<i64>) -> Vec<u8> {
    let mut head = ebml_element(&[0x42, 0x82], doc_type.as_bytes());
    head.extend(ebml_element(&[0x42, 0x87], &[4]));
    head.extend(ebml_element(&[0x42, 0x85], &[2]));
    let mut out = ebml_element(&[0x1A, 0x45, 0xDF, 0xA3], &head);
    let mut info = ebml_element(&[0x2A, 0xD7, 0xB1], &1_000_000u32.to_be_bytes());
    if let Some(ns) = date_utc_ns {
        info.extend(ebml_element(&[0x44, 0x61], &ns.to_be_bytes()));
    }
    let seg = ebml_element(&[0x15, 0x49, 0xA9, 0x66], &info);
    out.extend(ebml_element(&[0x18, 0x53, 0x80, 0x67], &seg));
    out
}

/// A minimal MPEG program stream pack header followed by padding (no metadata).
pub fn mpeg() -> Vec<u8> {
    let mut out = vec![
        0x00, 0x00, 0x01, 0xBA, 0x44, 0x00, 0x04, 0x00, 0x04, 0x01, 0x01, 0x89, 0xC3, 0xF8,
    ];
    out.extend([0x00, 0x00, 0x01, 0xB9]);
    out
}

/// Nanoseconds since 2001-01-01 00:00:00 UTC (the Matroska `DateUTC` epoch) for Unix seconds.
pub fn mkv_date_ns(unix_utc: i64) -> i64 {
    (unix_utc - crate::util::unix_utc(2001, 1, 1, 0, 0, 0)) * 1_000_000_000
}
