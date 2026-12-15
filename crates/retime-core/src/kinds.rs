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
    fn stem_is_the_name_without_the_last_extension_only() {
        assert_eq!(stem_of("a.b.mp4"), "a.b");
        assert_eq!(stem_of("20250105_220723"), "20250105_220723");
        assert_eq!(stem_of(".hidden"), ".hidden");
        assert_eq!(extension_of("a.b.mp4"), Some("mp4"));
        assert_eq!(extension_of("noext"), None);
        assert_eq!(extension_of("trailing."), None);
    }
}
