//! Tiny synthetic MP4 / MOV generator and raw QuickTime date reader.
//!   mkmp4 make <out> <mp4|mov>   writes a ~1 KB file whose date fields are all zero
//!   mkmp4 read <file>            prints mvhd / tkhd / mdhd creation and modification as UTC
use s3_patterns_time::civil_from_epoch;

fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + body.len());
    v.extend_from_slice(&be32(8 + body.len() as u32));
    v.extend_from_slice(kind);
    v.extend_from_slice(body);
    v
}

fn make(brand: &str) -> Vec<u8> {
    let major: &[u8; 4] = if brand == "mov" { b"qt  " } else { b"isom" };
    let mut ftyp = Vec::new();
    ftyp.extend_from_slice(major);
    ftyp.extend_from_slice(&be32(0x200));
    ftyp.extend_from_slice(major);
    if brand != "mov" {
        ftyp.extend_from_slice(b"mp42");
    }
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&be32(1000)); // timescale
    mvhd[16..20].copy_from_slice(&be32(1000)); // duration
    mvhd[20..24].copy_from_slice(&be32(0x0001_0000)); // rate
    mvhd[24..26].copy_from_slice(&[1, 0]); // volume
    mvhd[36..40].copy_from_slice(&be32(0x0001_0000)); // matrix a
    mvhd[52..56].copy_from_slice(&be32(0x0001_0000)); // matrix e
    mvhd[68..72].copy_from_slice(&be32(0x4000_0000)); // matrix w
    mvhd[96..100].copy_from_slice(&be32(2)); // next track id
    let mut tkhd = vec![0u8; 84];
    tkhd[0..4].copy_from_slice(&be32(3)); // version 0, flags enabled|in movie
    tkhd[12..16].copy_from_slice(&be32(1)); // track id
    tkhd[20..24].copy_from_slice(&be32(1000)); // duration
    tkhd[40..44].copy_from_slice(&be32(0x0001_0000));
    tkhd[56..60].copy_from_slice(&be32(0x0001_0000));
    tkhd[72..76].copy_from_slice(&be32(0x4000_0000));
    tkhd[76..80].copy_from_slice(&be32(16 << 16)); // width
    tkhd[80..84].copy_from_slice(&be32(16 << 16)); // height
    let mut mdhd = vec![0u8; 24];
    mdhd[12..16].copy_from_slice(&be32(1000));
    mdhd[16..20].copy_from_slice(&be32(1000));
    mdhd[20..22].copy_from_slice(&[0x55, 0xC4]); // language und
    let mut hdlr = vec![0u8; 25];
    hdlr[8..12].copy_from_slice(b"vide");
    let mdia = [atom(b"mdhd", &mdhd), atom(b"hdlr", &hdlr)].concat();
    let trak = [atom(b"tkhd", &tkhd), atom(b"mdia", &mdia)].concat();
    let moov = [atom(b"mvhd", &mvhd), atom(b"trak", &trak)].concat();
    [atom(b"ftyp", &ftyp), atom(b"moov", &moov), atom(b"mdat", &[0u8; 16])].concat()
}

fn utc(secs_1904: u32) -> String {
    if secs_1904 == 0 {
        return "0 (zero)".into();
    }
    let t = secs_1904 as i64 - 2_082_844_800;
    let (y, mo, d, h, mi, s) = civil_from_epoch(t);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

fn walk(data: &[u8], out: &mut Vec<String>) {
    let mut i = 0;
    while i + 8 <= data.len() {
        let size = u32::from_be_bytes(data[i..i + 4].try_into().unwrap()) as usize;
        let kind = &data[i + 4..i + 8];
        if size < 8 || i + size > data.len() {
            break;
        }
        let body = &data[i + 8..i + size];
        match kind {
            b"moov" | b"trak" | b"mdia" => walk(body, out),
            b"mvhd" | b"tkhd" | b"mdhd" => {
                let c = u32::from_be_bytes(body[4..8].try_into().unwrap());
                let m = u32::from_be_bytes(body[8..12].try_into().unwrap());
                out.push(format!("{} create {} modify {}", String::from_utf8_lossy(kind), utc(c), utc(m)));
            }
            _ => {}
        }
        i += size;
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("make") => std::fs::write(&a[2], make(&a[3])).unwrap(),
        Some("read") => {
            let data = std::fs::read(&a[2]).unwrap();
            let mut out = Vec::new();
            walk(&data, &mut out);
            println!("{}", out.join(" | "));
        }
        _ => eprintln!("usage: mkmp4 make <out> <mp4|mov> | mkmp4 read <file>"),
    }
}
