//! Minimal HEIC builder (one HEVC still image item, no Exif item) and an ISOBMFF item extractor.
//! The HEVC bitstream comes from ffmpeg/x265; only the container is written here.

use anyhow::{bail, Result};

fn bx(t: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(payload.len() + 8);
    v.extend(((payload.len() + 8) as u32).to_be_bytes());
    v.extend(t);
    v.extend(payload);
    v
}

fn fullbox(t: &[u8; 4], version: u8, flags: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = vec![version, (flags >> 16) as u8, (flags >> 8) as u8, flags as u8];
    p.extend(payload);
    bx(t, &p)
}

fn split_annexb(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = vec![];
    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut out = vec![];
    for (k, &s) in starts.iter().enumerate() {
        let mut e = if k + 1 < starts.len() { starts[k + 1] - 3 } else { data.len() };
        while e > s && data[e - 1] == 0 {
            e -= 1;
        }
        out.push(&data[s..e]);
    }
    out
}

pub fn build_heic(annexb: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    let nals = split_annexb(annexb);
    let (mut vps, mut sps, mut pps) = (None, None, None);
    let mut sample = vec![];
    for n in &nals {
        let t = (n[0] >> 1) & 0x3f;
        match t {
            32 => vps = Some(*n),
            33 => sps = Some(*n),
            34 => pps = Some(*n),
            0..=21 => {
                sample.extend((n.len() as u32).to_be_bytes());
                sample.extend(*n);
            }
            _ => {}
        }
    }
    let (Some(vps), Some(sps), Some(pps)) = (vps, sps, pps) else { bail!("missing parameter sets") };
    if sample.is_empty() {
        bail!("no slice NAL");
    }
    // hvcC
    let mut hv = vec![1, 0x01, 0x60, 0, 0, 0, 0x90, 0, 0, 0, 0, 0, 93, 0xF0, 0, 0xFC, 0xFD, 0xF8, 0xF8, 0, 0, 0x0F, 3];
    for (ty, n) in [(32u8, vps), (33, sps), (34, pps)] {
        hv.push(0x80 | ty);
        hv.extend(1u16.to_be_bytes());
        hv.extend((n.len() as u16).to_be_bytes());
        hv.extend(n);
    }
    let ispe = fullbox(b"ispe", 0, 0, &[w.to_be_bytes(), h.to_be_bytes()].concat());
    let ipco = bx(b"ipco", &[ispe, bx(b"hvcC", &hv)].concat());
    let mut ipma_p = vec![];
    ipma_p.extend(1u32.to_be_bytes());
    ipma_p.extend(1u16.to_be_bytes());
    ipma_p.extend([2, 0x01, 0x82]);
    let iprp = bx(b"iprp", &[ipco, fullbox(b"ipma", 0, 0, &ipma_p)].concat());
    let hdlr = {
        let mut p = vec![0u8; 4];
        p.extend(b"pict");
        p.extend([0u8; 12]);
        p.push(0);
        fullbox(b"hdlr", 0, 0, &p)
    };
    let pitm = fullbox(b"pitm", 0, 0, &1u16.to_be_bytes());
    let infe = {
        let mut p = vec![];
        p.extend(1u16.to_be_bytes());
        p.extend(0u16.to_be_bytes());
        p.extend(b"hvc1");
        p.push(0);
        fullbox(b"infe", 2, 0, &p)
    };
    let iinf = fullbox(b"iinf", 0, 0, &[1u16.to_be_bytes().to_vec(), infe].concat());
    let ftyp = bx(b"ftyp", &[b"heic".to_vec(), 0u32.to_be_bytes().to_vec(), b"mif1heic".to_vec()].concat());
    let make_meta = |offset: u32| {
        let mut p = vec![0x44, 0x00];
        p.extend(1u16.to_be_bytes());
        p.extend(1u16.to_be_bytes());
        p.extend(0u16.to_be_bytes());
        p.extend(1u16.to_be_bytes());
        p.extend(offset.to_be_bytes());
        p.extend((sample.len() as u32).to_be_bytes());
        let iloc = fullbox(b"iloc", 0, 0, &p);
        fullbox(b"meta", 0, 0, &[hdlr.clone(), pitm.clone(), iloc, iinf.clone(), iprp.clone()].concat())
    };
    let meta_len = make_meta(0).len();
    let offset = (ftyp.len() + meta_len + 8) as u32;
    let meta = make_meta(offset);
    let mut out = ftyp;
    out.extend(meta);
    out.extend(bx(b"mdat", &sample));
    Ok(out)
}

fn be32(b: &[u8], o: usize) -> usize {
    u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) as usize
}

fn find_box<'a>(data: &'a [u8], t: &[u8; 4]) -> Option<&'a [u8]> {
    let mut p = 0;
    while p + 8 <= data.len() {
        let sz = be32(data, p);
        if sz < 8 || p + sz > data.len() {
            return None;
        }
        if &data[p + 4..p + 8] == t {
            return Some(&data[p + 8..p + sz]);
        }
        p += sz;
    }
    None
}

/// Bytes of every image item (types hvc1, hev1, av01, grid, jpeg) addressed through `iloc`, concatenated in item order.
/// Used to prove that a metadata write left the coded image data alone even when offsets moved.
pub fn image_item_bytes(file: &[u8]) -> Option<Vec<u8>> {
    let meta = find_box(file, b"meta")?;
    let meta = &meta[4..];
    let iinf = &find_box(meta, b"iinf")?[4..];
    let iloc = find_box(meta, b"iloc")?;
    // iinf: entry_count u16 then infe boxes
    let count = u16::from_be_bytes([iinf[0], iinf[1]]) as usize;
    let mut p = 2;
    let mut image_ids = vec![];
    for _ in 0..count {
        let sz = be32(iinf, p);
        let body = &iinf[p + 8..p + sz];
        let ver = body[0];
        if ver >= 2 {
            let (id, ty_at) = if ver == 2 { (u16::from_be_bytes([body[4], body[5]]) as u32, 8) } else { (u32::from_be_bytes(body[4..8].try_into().ok()?), 10) };
            let ty = &body[ty_at..ty_at + 4];
            if matches!(ty, b"hvc1" | b"hev1" | b"av01" | b"grid" | b"jpeg") {
                image_ids.push(id);
            }
        }
        p += sz;
    }
    let ver = iloc[0];
    let sizes = iloc[4];
    let (off_sz, len_sz) = ((sizes >> 4) as usize, (sizes & 15) as usize);
    let base_sz = (iloc[5] >> 4) as usize;
    let idx_sz = (iloc[5] & 15) as usize;
    let mut q = 6;
    let item_count = if ver < 2 {
        q += 2;
        u16::from_be_bytes([iloc[6], iloc[7]]) as usize
    } else {
        q += 4;
        be32(iloc, 6)
    };
    let rd = |b: &[u8], at: usize, n: usize| -> u64 { b[at..at + n].iter().fold(0u64, |a, x| (a << 8) | *x as u64) };
    let mut out = vec![];
    for _ in 0..item_count {
        let id = if ver < 2 {
            let v = u16::from_be_bytes([iloc[q], iloc[q + 1]]) as u32;
            q += 2;
            v
        } else {
            let v = be32(iloc, q) as u32;
            q += 4;
            v
        };
        let construction = if ver == 1 || ver == 2 {
            let v = u16::from_be_bytes([iloc[q], iloc[q + 1]]) & 15;
            q += 2;
            v
        } else {
            0
        };
        q += 2; // data_reference_index
        let base = rd(iloc, q, base_sz);
        q += base_sz;
        let ext = u16::from_be_bytes([iloc[q], iloc[q + 1]]) as usize;
        q += 2;
        for _ in 0..ext {
            if (ver == 1 || ver == 2) && idx_sz > 0 {
                q += idx_sz;
            }
            let o = rd(iloc, q, off_sz);
            q += off_sz;
            let l = rd(iloc, q, len_sz);
            q += len_sz;
            if image_ids.contains(&id) && construction == 0 {
                let s = (base + o) as usize;
                out.extend(file.get(s..s + l as usize)?);
            }
        }
    }
    Some(out)
}
