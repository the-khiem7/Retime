//! Extension table: file kind, write engine and written fields (the capability matrix as data).

/// Broad media class used by the type filter (SCN-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Image,
    Video,
    Audio,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Image => "Image",
            Kind::Video => "Video",
            Kind::Audio => "Audio",
        }
    }
}

/// Which engine writes the metadata date of a format (WRT-1). Exactly one per file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Engine {
    /// Bundled ExifTool, images only.
    ExifTool,
    /// Native in-place QuickTime atom patch (MP4, MOV, 3GP, M4V).
    QuickTime,
    /// `lofty` audio tag writer (MP3, FLAC, OGG, WAV).
    Audio,
    /// M4A: `lofty` writes `(c)day`, the native patch writes the atom dates.
    AudioAndQuickTime,
    /// No metadata writer exists; only file times can be written (WRT-8).
    FileTimesOnly,
}

impl Engine {
    pub fn as_str(self) -> &'static str {
        match self {
            Engine::ExifTool => "exiftool",
            Engine::QuickTime => "quicktime",
            Engine::Audio => "audio",
            Engine::AudioAndQuickTime => "audio+quicktime",
            Engine::FileTimesOnly => "file-times",
        }
    }

    /// True when the engine writes metadata (everything but `FileTimesOnly`).
    pub fn writes_metadata(self) -> bool {
        self != Engine::FileTimesOnly
    }
}

/// One row of the capability matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capability {
    pub ext: &'static str,
    pub kind: Kind,
    pub engine: Engine,
    /// The fields written, as the matrix of the requirements words them.
    pub fields: &'static str,
}

const EXIF: &str = "EXIF dates, OffsetTime*";

/// Every supported extension, in the order of SCN-5.
pub const CAPABILITIES: &[Capability] = &[
    Capability {
        ext: "jpg",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "jpeg",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "png",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: "EXIF dates (eXIf chunk), OffsetTime*, PNG:CreationTime",
    },
    Capability {
        ext: "heic",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "heif",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "avif",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "gif",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: "XMP CreateDate and ModifyDate",
    },
    Capability {
        ext: "bmp",
        kind: Kind::Image,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "tiff",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "tif",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "webp",
        kind: Kind::Image,
        engine: Engine::ExifTool,
        fields: EXIF,
    },
    Capability {
        ext: "mp4",
        kind: Kind::Video,
        engine: Engine::QuickTime,
        fields: "mvhd, tkhd, mdhd create and modify; Keys date if present",
    },
    Capability {
        ext: "m4v",
        kind: Kind::Video,
        engine: Engine::QuickTime,
        fields: "mvhd, tkhd, mdhd create and modify; Keys date if present",
    },
    Capability {
        ext: "mov",
        kind: Kind::Video,
        engine: Engine::QuickTime,
        fields: "mvhd, tkhd, mdhd create and modify; Keys date if present",
    },
    Capability {
        ext: "avi",
        kind: Kind::Video,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "mkv",
        kind: Kind::Video,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "webm",
        kind: Kind::Video,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "3gp",
        kind: Kind::Video,
        engine: Engine::QuickTime,
        fields: "mvhd, tkhd, mdhd create and modify; Keys date if present",
    },
    Capability {
        ext: "mpg",
        kind: Kind::Video,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "mpeg",
        kind: Kind::Video,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "wav",
        kind: Kind::Audio,
        engine: Engine::Audio,
        fields: "RIFF INFO ICRD (explicit tag)",
    },
    Capability {
        ext: "mp3",
        kind: Kind::Audio,
        engine: Engine::Audio,
        fields: "TDRC (TYER, TDAT, TIME on a v2.3 tag)",
    },
    Capability {
        ext: "aac",
        kind: Kind::Audio,
        engine: Engine::FileTimesOnly,
        fields: "none",
    },
    Capability {
        ext: "flac",
        kind: Kind::Audio,
        engine: Engine::Audio,
        fields: "Vorbis DATE",
    },
    Capability {
        ext: "ogg",
        kind: Kind::Audio,
        engine: Engine::Audio,
        fields: "Vorbis DATE",
    },
    Capability {
        ext: "m4a",
        kind: Kind::Audio,
        engine: Engine::AudioAndQuickTime,
        fields: "(c)day atom; mvhd, tkhd, mdhd create and modify",
    },
];

/// Looks up an extension, case-insensitively and without the leading dot (SCN-3).
pub fn lookup(ext: &str) -> Option<&'static Capability> {
    let ext = ext.trim_start_matches('.');
    CAPABILITIES.iter().find(|c| c.ext.eq_ignore_ascii_case(ext))
}

/// The extension of a file name: the text after the last dot, when the dot is not the first
/// character (SCN-9 keeps `a.b.mp4` as stem `a.b`).
pub fn extension_of(name: &str) -> Option<&str> {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => Some(&name[i + 1..]),
        _ => None,
    }
}

/// The stem of a file name: the name without the last extension only (SCN-9).
pub fn stem_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// Capability of a file name by its extension.
pub fn capability_of(name: &str) -> Option<&'static Capability> {
    extension_of(name).and_then(lookup)
}

/// The group of extensions that name one container format, so a file whose content belongs to
/// the same group as its extension is not a mismatch (`jpeg` for a JPEG, `mov` for an MP4 box
/// tree). Extensions outside the table are their own group.
pub fn family(ext: &str) -> &str {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "jpeg",
        "tif" | "tiff" => "tiff",
        "heic" | "heif" => "heif",
        "mp4" | "m4v" | "mov" | "3gp" => "isobmff-video",
        "mkv" | "webm" => "matroska",
        "mpg" | "mpeg" => "mpeg",
        other => match lookup(other) {
            Some(c) => c.ext,
            None => "other",
        },
    }
}

/// The format of a file from its first bytes, as the table extension that names it. Returns
/// `None` when the bytes are not one of the formats recognised with certainty; MP3 and AAC are
/// left out on purpose, since their frame headers are too short to tell apart safely.
pub fn sniff(head: &[u8]) -> Option<&'static str> {
    let at = |i: usize, s: &[u8]| head.len() >= i + s.len() && &head[i..i + s.len()] == s;
    if at(0, &[0xFF, 0xD8, 0xFF]) {
        return Some("jpg");
    }
    if at(0, b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if at(0, b"GIF87a") || at(0, b"GIF89a") {
        return Some("gif");
    }
    if at(0, b"II*\0") || at(0, b"MM\0*") {
        return Some("tiff");
    }
    if at(0, b"BM") && head.len() >= 14 {
        return Some("bmp");
    }
    if at(0, b"RIFF") {
        if at(8, b"WEBP") {
            return Some("webp");
        }
        if at(8, b"WAVE") {
            return Some("wav");
        }
        if at(8, b"AVI ") {
            return Some("avi");
        }
        return None;
    }
    if at(0, b"fLaC") {
        return Some("flac");
    }
    if at(0, b"OggS") {
        return Some("ogg");
    }
    if at(0, &[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some("mkv");
    }
    if at(4, b"ftyp") {
        let size = head
            .get(0..4)
            .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .clamp(16, head.len().max(16));
        let brands: Vec<&[u8]> = std::iter::once(head.get(8..12))
            .chain((16..size).step_by(4).map(|i| head.get(i..i + 4)))
            .flatten()
            .collect();
        let has = |b: &[u8]| brands.contains(&b);
        let major = brands.first().copied().unwrap_or_default();
        if has(b"avif") || has(b"avis") {
            return Some("avif");
        }
        if [
            &b"heic"[..],
            b"heix",
            b"heim",
            b"heis",
            b"hevc",
            b"hevx",
            b"mif1",
            b"msf1",
        ]
        .contains(&major)
        {
            return Some("heic");
        }
        if major == b"M4A " {
            return Some("m4a");
        }
        if major == b"qt  " {
            return Some("mov");
        }
        return Some("mp4");
    }
    None
}

/// Reads the first bytes of `path` and returns its format as [`sniff`] does; `None` when the file
/// cannot be read or the format is not recognised.
pub fn sniff_file(path: &std::path::Path) -> Option<&'static str> {
    use std::io::Read;
    let mut head = [0u8; 64];
    let mut f = std::fs::File::open(path).ok()?;
    let mut n = 0;
    while n < head.len() {
        match f.read(&mut head[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return None,
        }
    }
    sniff(&head[..n])
}

/// The format of `path` by content when it differs from what its extension `ext` names, for
/// example `Some("jpg")` for a JPEG file named `.HEIC`. `None` when they agree or the content is
/// not recognised.
pub fn content_mismatch(path: &std::path::Path, ext: &str) -> Option<&'static str> {
    let content = sniff_file(path)?;
    (family(content) != family(ext)).then_some(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_the_26_extensions_of_scn_5() {
        assert_eq!(CAPABILITIES.len(), 26);
        let images = CAPABILITIES.iter().filter(|c| c.kind == Kind::Image).count();
        let videos = CAPABILITIES.iter().filter(|c| c.kind == Kind::Video).count();
        let audio = CAPABILITIES.iter().filter(|c| c.kind == Kind::Audio).count();
        assert_eq!((images, videos, audio), (11, 9, 6));
    }

    #[test]
    fn extensions_are_unique_and_lowercase() {
        for (i, a) in CAPABILITIES.iter().enumerate() {
            assert_eq!(a.ext, a.ext.to_ascii_lowercase());
            assert!(
                CAPABILITIES[i + 1..].iter().all(|b| b.ext != a.ext),
                "duplicate {}",
                a.ext
            );
        }
    }

    #[test]
    fn lookup_ignores_case_and_dot() {
        assert_eq!(lookup("JPG").map(|c| c.engine), Some(Engine::ExifTool));
        assert_eq!(lookup(".Mp4").map(|c| c.engine), Some(Engine::QuickTime));
        assert!(lookup("xmp").is_none());
        assert!(lookup("json").is_none());
        assert!(lookup("txt").is_none());
    }

    #[test]
    fn engines_follow_the_capability_matrix() {
        let engine = |e: &str| lookup(e).map(|c| c.engine);
        for e in [
            "jpg", "jpeg", "tiff", "tif", "png", "webp", "heic", "heif", "avif", "gif",
        ] {
            assert_eq!(engine(e), Some(Engine::ExifTool), "{e}");
        }
        for e in ["mp4", "m4v", "mov", "3gp"] {
            assert_eq!(engine(e), Some(Engine::QuickTime), "{e}");
        }
        assert_eq!(engine("m4a"), Some(Engine::AudioAndQuickTime));
        for e in ["mp3", "flac", "ogg", "wav"] {
            assert_eq!(engine(e), Some(Engine::Audio), "{e}");
        }
        for e in ["bmp", "mkv", "avi", "aac", "webm", "mpg", "mpeg"] {
            assert_eq!(engine(e), Some(Engine::FileTimesOnly), "{e}");
        }
    }

    #[test]
    fn sniff_reads_the_format_from_the_first_bytes() {
        let ftyp = |major: &[u8], compat: &[&[u8]]| {
            let size = 16 + 4 * compat.len();
            let mut v = (size as u32).to_be_bytes().to_vec();
            v.extend_from_slice(b"ftyp");
            v.extend_from_slice(major);
            v.extend_from_slice(&[0, 0, 0, 0]);
            for c in compat {
                v.extend_from_slice(c);
            }
            v
        };
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]), Some("jpg"));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some("png"));
        assert_eq!(sniff(b"GIF89a......"), Some("gif"));
        assert_eq!(sniff(b"II*\0........"), Some("tiff"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WAVEfmt "), Some("wav"));
        assert_eq!(sniff(b"RIFF\0\0\0\0AVI LIST"), Some("avi"));
        assert_eq!(sniff(b"fLaC\0\0\0\x22"), Some("flac"));
        assert_eq!(sniff(b"OggS\0\x02"), Some("ogg"));
        assert_eq!(sniff(&ftyp(b"heic", &[b"mif1", b"heic"])), Some("heic"));
        assert_eq!(sniff(&ftyp(b"mif1", &[b"mif1", b"avif"])), Some("avif"));
        assert_eq!(sniff(&ftyp(b"isom", &[b"isom", b"mp42"])), Some("mp4"));
        assert_eq!(sniff(&ftyp(b"qt  ", &[b"qt  "])), Some("mov"));
        assert_eq!(sniff(&ftyp(b"M4A ", &[b"M4A ", b"mp42"])), Some("m4a"));
        // MP3, AAC, MPEG and unknown bytes are not guessed.
        assert_eq!(sniff(b"ID3\x03\0\0\0\0\0\0"), None);
        assert_eq!(sniff(&[0xFF, 0xFB, 0x90, 0x64]), None);
        assert_eq!(sniff(&[0xFF, 0xF1, 0x50, 0x80]), None);
        assert_eq!(sniff(&[0, 0, 1, 0xBA]), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn family_groups_extensions_of_one_format() {
        assert_eq!(family("JPG"), family("jpeg"));
        assert_eq!(family("mov"), family("mp4"));
        assert_eq!(family("3gp"), family("m4v"));
        assert_eq!(family("heif"), family("heic"));
        assert_ne!(family("heic"), family("jpg"));
        assert_ne!(family("avif"), family("heic"));
        assert_ne!(family("m4a"), family("mp4"));
        assert_eq!(family("png"), "png");
    }

    #[test]
    fn a_jpeg_named_heic_is_a_mismatch_and_a_true_heic_is_not() {
        let dir = std::env::temp_dir().join(format!("retime-kinds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let jpeg_as_heic = dir.join("IMG_20240101_120000.HEIC");
        std::fs::write(
            &jpeg_as_heic,
            [0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F', b'I', b'F'],
        )
        .unwrap();
        let jpeg = dir.join("IMG_20240101_120000.jpeg");
        std::fs::write(&jpeg, [0xFF, 0xD8, 0xFF, 0xE1, 0, 0x10]).unwrap();
        assert_eq!(content_mismatch(&jpeg_as_heic, "heic"), Some("jpg"));
        assert_eq!(content_mismatch(&jpeg, "jpeg"), None);
        assert_eq!(content_mismatch(&dir.join("missing.heic"), "heic"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stem_is_the_name_without_the_last_extension_only() {
        assert_eq!(stem_of("a.b.mp4"), "a.b");
        assert_eq!(stem_of("20250105_220723"), "20250105_220723");
        assert_eq!(stem_of(".hidden"), ".hidden");
        assert_eq!(extension_of("a.b.mp4"), Some("mp4"));
        assert_eq!(extension_of("noext"), None);
        assert_eq!(extension_of("trailing."), None);
    }
}
