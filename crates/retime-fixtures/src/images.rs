//! Tiny image files with known metadata: JPEG, PNG, TIFF, WebP (EXIF only), GIF, BMP.

use crate::util::{adler32, be32, crc32, le16, le32};

/// EXIF date fields to embed. Values use the EXIF text layout `yyyy:MM:dd HH:mm:ss`.
#[derive(Debug, Clone, Default)]
pub struct ExifDates {
    pub date_time_original: Option<String>,
    pub create_date: Option<String>,
    pub modify_date: Option<String>,
    pub offset_time: Option<String>,
    pub offset_time_original: Option<String>,
    pub offset_time_digitized: Option<String>,
    pub sub_sec_time_original: Option<String>,
}

impl ExifDates {
    /// `DateTimeOriginal`, `CreateDate` and `ModifyDate` all set to `text`.
    pub fn all(text: &str) -> Self {
        Self {
            date_time_original: Some(text.to_string()),
            create_date: Some(text.to_string()),
            modify_date: Some(text.to_string()),
            ..Self::default()
        }
    }

    /// Only `DateTimeOriginal`.
    pub fn original_only(text: &str) -> Self {
        Self {
            date_time_original: Some(text.to_string()),
            ..Self::default()
        }
    }

    /// Only `CreateDate` (no `DateTimeOriginal`).
    pub fn create_only(text: &str) -> Self {
        Self {
            create_date: Some(text.to_string()),
            ..Self::default()
        }
    }
}

struct Entry {
    tag: u16,
    typ: u16,
    count: u32,
    data: Vec<u8>,
}

fn ascii(tag: u16, text: &str) -> Entry {
    let mut data = text.as_bytes().to_vec();
    data.push(0);
    Entry {
        tag,
        typ: 2,
        count: data.len() as u32,
        data,
    }
}

/// Size in bytes of one IFD (count, entries, next pointer) plus its out-of-line data.
fn ifd_size(entries: &[Entry]) -> usize {
    let data: usize = entries
        .iter()
        .filter(|e| e.data.len() > 4)
        .map(|e| e.data.len() + e.data.len() % 2)
        .sum();
    2 + 12 * entries.len() + 4 + data
}

fn write_ifd(entries: &[Entry], at: usize) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(le16(entries.len() as u16));
    let mut data_off = at + 2 + 12 * entries.len() + 4;
    let mut tail: Vec<u8> = Vec::new();
    for e in entries {
        out.extend(le16(e.tag));
        out.extend(le16(e.typ));
        out.extend(le32(e.count));
        if e.data.len() <= 4 {
            let mut v = e.data.clone();
            v.resize(4, 0);
            out.extend(v);
        } else {
            out.extend(le32(data_off as u32));
            tail.extend(&e.data);
            if e.data.len() % 2 == 1 {
                tail.push(0);
            }
            data_off += e.data.len() + e.data.len() % 2;
        }
    }
    out.extend(le32(0));
    out.extend(tail);
    out
}

/// A little-endian TIFF structure holding the date tags (IFD0 and the Exif IFD).
pub fn exif_tiff(d: &ExifDates) -> Vec<u8> {
    let mut exif_entries: Vec<Entry> = Vec::new();
    if let Some(v) = &d.date_time_original {
        exif_entries.push(ascii(0x9003, v));
    }
    if let Some(v) = &d.create_date {
        exif_entries.push(ascii(0x9004, v));
    }
    if let Some(v) = &d.offset_time {
        exif_entries.push(ascii(0x9010, v));
    }
    if let Some(v) = &d.offset_time_original {
        exif_entries.push(ascii(0x9011, v));
    }
    if let Some(v) = &d.offset_time_digitized {
        exif_entries.push(ascii(0x9012, v));
    }
    if let Some(v) = &d.sub_sec_time_original {
        exif_entries.push(ascii(0x9291, v));
    }
    let mut ifd0: Vec<Entry> = Vec::new();
    if let Some(v) = &d.modify_date {
        ifd0.push(ascii(0x0132, v));
    }
    let has_exif_ifd = !exif_entries.is_empty();
    if has_exif_ifd {
        ifd0.push(Entry {
            tag: 0x8769,
            typ: 4,
            count: 1,
            data: vec![0; 4],
        });
    }
    let ifd0_len = ifd_size(&ifd0);
    let exif_at = 8 + ifd0_len;
    if has_exif_ifd {
        if let Some(last) = ifd0.last_mut() {
            last.data = le32(exif_at as u32).to_vec();
        }
    }
    let mut out = vec![b'I', b'I', 42, 0];
    out.extend(le32(8));
    out.extend(write_ifd(&ifd0, 8));
    if has_exif_ifd {
        out.extend(write_ifd(&exif_entries, exif_at));
    }
    out
}

/// An XMP packet with `xmp:CreateDate` (and `xmp:ModifyDate` when given) as ISO text.
pub fn xmp_packet(create: &str, modify: Option<&str>) -> Vec<u8> {
    let modify_attr = modify
        .map(|m| format!(" xmp:ModifyDate=\"{m}\""))
        .unwrap_or_default();
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmp:CreateDate=\"{create}\"{modify_attr}/>\
</rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>"
    )
    .into_bytes()
}

fn jpeg_segment(marker: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![0xFF, marker];
    v.extend(((body.len() + 2) as u16).to_be_bytes());
    v.extend(body);
    v
}

/// A decodable 8x8 grey baseline JPEG, optionally with an EXIF block and an XMP packet.
pub fn jpeg(exif: Option<&ExifDates>, xmp: Option<&[u8]>) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend(jpeg_segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
    if let Some(d) = exif {
        let mut body = b"Exif\0\0".to_vec();
        body.extend(exif_tiff(d));
        out.extend(jpeg_segment(0xE1, &body));
    }
    if let Some(x) = xmp {
        let mut body = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        body.extend(x);
        out.extend(jpeg_segment(0xE1, &body));
    }
    let mut dqt = vec![0u8];
    dqt.extend([1u8; 64]);
    out.extend(jpeg_segment(0xDB, &dqt));
    out.extend(jpeg_segment(0xC0, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0]));
    // DC and AC tables with one symbol each (category 0 and end of block), code length 1.
    for class_id in [0x00u8, 0x10] {
        let mut dht = vec![class_id];
        dht.push(1);
        dht.extend([0u8; 15]);
        dht.push(0);
        out.extend(jpeg_segment(0xC4, &dht));
    }
    out.extend(jpeg_segment(0xDA, &[1, 1, 0x00, 0, 63, 0]));
    out.push(0x3F);
    out.extend([0xFF, 0xD9]);
    out
}

fn png_chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = be32(body.len() as u32).to_vec();
    let mut crc_in = kind.to_vec();
    crc_in.extend(body);
    v.extend(kind);
    v.extend(body);
    v.extend(be32(crc32(&crc_in)));
    v
}

/// A 1x1 grey PNG, optionally with an `eXIf` chunk and a `tEXt` `Creation Time` chunk.
pub fn png(exif: Option<&ExifDates>, creation_time: Option<&str>) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = be32(1).to_vec();
    ihdr.extend(be32(1));
    ihdr.extend([8, 0, 0, 0, 0]);
    out.extend(png_chunk(b"IHDR", &ihdr));
    if let Some(d) = exif {
        out.extend(png_chunk(b"eXIf", &exif_tiff(d)));
    }
    if let Some(t) = creation_time {
        let mut body = b"Creation Time\0".to_vec();
        body.extend(t.as_bytes());
        out.extend(png_chunk(b"tEXt", &body));
    }
    let raw = [0u8, 0x80];
    let mut z = vec![0x78, 0x01, 0x01, 0x02, 0x00, 0xFD, 0xFF];
    z.extend(raw);
    z.extend(be32(adler32(&raw)));
    out.extend(png_chunk(b"IDAT", &z));
    out.extend(png_chunk(b"IEND", &[]));
    out
}

/// A TIFF file that holds only the date tags (no image strip).
pub fn tiff(exif: &ExifDates) -> Vec<u8> {
    exif_tiff(exif)
}

/// A WebP container with a `VP8X` header and an `EXIF` chunk (no image chunk).
pub fn webp(exif: &ExifDates) -> Vec<u8> {
    let tiff = exif_tiff(exif);
    let mut vp8x = vec![0x08, 0, 0, 0];
    vp8x.extend([0, 0, 0, 0, 0, 0]);
    let mut body = b"WEBP".to_vec();
    body.extend(b"VP8X");
    body.extend(le32(vp8x.len() as u32));
    body.extend(&vp8x);
    body.extend(b"EXIF");
    body.extend(le32(tiff.len() as u32));
    body.extend(&tiff);
    if tiff.len() % 2 == 1 {
        body.push(0);
    }
    let mut out = b"RIFF".to_vec();
    out.extend(le32(body.len() as u32));
    out.extend(body);
    out
}

/// A 1x1 GIF, optionally with an XMP application extension holding `CreateDate`.
pub fn gif(xmp_create: Option<&str>) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend([1, 0, 1, 0, 0x80, 0, 0]);
    out.extend([0, 0, 0, 0xFF, 0xFF, 0xFF]);
    if let Some(c) = xmp_create {
        out.extend([0x21, 0xFF, 0x0B]);
        out.extend(b"XMP DataXMP");
        out.extend(xmp_packet(c, None));
        out.push(0x01);
        for b in (0..=255u8).rev() {
            out.push(b);
        }
        out.push(0x00);
    }
    out.extend([0x21, 0xF9, 0x04, 0x01, 0, 0, 0, 0]);
    out.extend([0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
    out.extend([0x02, 0x02, 0x44, 0x01, 0x00]);
    out.push(0x3B);
    out
}

/// A 1x1 24-bit BMP (no metadata of any kind).
pub fn bmp() -> Vec<u8> {
    let mut out = b"BM".to_vec();
    out.extend(le32(58));
    out.extend(le32(0));
    out.extend(le32(54));
    out.extend(le32(40));
    out.extend(le32(1));
    out.extend(le32(1));
    out.extend(le16(1));
    out.extend(le16(24));
    out.extend(le32(0));
    out.extend(le32(4));
    out.extend(le32(2835));
    out.extend(le32(2835));
    out.extend(le32(0));
    out.extend(le32(0));
    out.extend([0x80, 0x80, 0x80, 0]);
    out
}
