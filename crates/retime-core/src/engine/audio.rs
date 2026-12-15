//! Audio tag date writer built on `lofty` (WRT-5).
//!
//! `lofty` rewrites the file, so the caller always works on a temporary copy of the original
//! (temp, verify, replace). The date goes into the recording date item: ID3v2 `TDRC` for MP3
//! (`TYER`, `TDAT` and `TIME` when the file holds an ID3v2.3 tag, written with `use_id3v23(true)`),
//! Vorbis comment `DATE` for FLAC and OGG, the `(c)day` atom for M4A, and the RIFF INFO `ICRD`
//! item for WAV through an explicit RIFF INFO tag (the default tag of a WAV is ID3v2, which adds a
//! 1 072 byte chunk). The text is the wall clock of the chosen zone, `yyyy-MM-ddTHH:mm:ss`.

use crate::error::{Error, Result};
use crate::time::Wall;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::tag::{ItemKey, Tag, TagType};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

/// What one audio write changed: enough to put the tag back (journal, undo).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioChange {
    /// The tag the date lives in, as `lofty` names it (`Id3v2`, `VorbisComments`, `Mp4Ilst`, `RiffInfo`).
    pub tag_type: String,
    /// False when the file had no such tag and the write created it (undo removes the tag).
    pub tag_existed: bool,
    /// The recording date item before the write.
    pub old: Option<String>,
    /// The year item before the write (an ID3v2.3 date write can replace it).
    pub old_year: Option<String>,
    /// The text written.
    pub new: String,
    /// The file holds an ID3v2.3 tag and is written back as v2.3.
    pub id3v23: bool,
}

/// The date text of a wall clock: `yyyy-MM-ddTHH:mm:ss`.
pub fn date_text(w: Wall) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        w.year(),
        w.month(),
        w.day(),
        w.hour(),
        w.minute(),
        w.second()
    )
}

fn tag_type_name(t: TagType) -> String {
    format!("{t:?}")
}

fn tag_type_of(name: &str) -> Option<TagType> {
    [
        TagType::Id3v2,
        TagType::VorbisComments,
        TagType::Mp4Ilst,
        TagType::RiffInfo,
        TagType::Id3v1,
        TagType::Ape,
        TagType::AiffText,
    ]
    .into_iter()
    .find(|t| tag_type_name(*t) == name)
}

fn open(path: &Path) -> Result<TaggedFile> {
    lofty::read_from_path(path).map_err(|e| Error::Damaged {
        path: path.to_path_buf(),
        reason: e.to_string(),
    })
}

fn id3v2_major(path: &Path) -> Option<u8> {
    let mut head = [0u8; 4];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    (&head[..3] == b"ID3").then_some(head[3])
}

fn wants_riff_info(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("wav")
}

fn target_tag_type(file: &TaggedFile, ext: &str) -> TagType {
    if wants_riff_info(ext) {
        TagType::RiffInfo
    } else {
        file.primary_tag_type()
    }
}

/// Reads the original and decides the change without writing anything.
pub fn plan(path: &Path, ext: &str, new: &str) -> Result<AudioChange> {
    let file = open(path)?;
    let tt = target_tag_type(&file, ext);
    let existing = file.tag(tt);
    let item = |k: ItemKey| existing.and_then(|t| t.get_string(k)).map(str::to_string);
    Ok(AudioChange {
        tag_type: tag_type_name(tt),
        tag_existed: existing.is_some(),
        old: item(ItemKey::RecordingDate),
        old_year: item(ItemKey::Year),
        new: new.to_string(),
        id3v23: ext.eq_ignore_ascii_case("mp3") && id3v2_major(path) == Some(3),
    })
}

fn write_options(id3v23: bool) -> WriteOptions {
    let mut o = WriteOptions::default();
    if id3v23 {
        o = o.use_id3v23(true);
    }
    o
}

fn save(path: &Path, file: &TaggedFile, id3v23: bool) -> Result<()> {
    file.save_to_path(path, write_options(id3v23))
        .map_err(|e| Error::WriteFailed {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })
}

/// Writes the new date into `copy`, a temporary copy of the original. Only the copy is touched.
pub fn write_to_copy(copy: &Path, change: &AudioChange) -> Result<()> {
    let mut file = open(copy)?;
    let Some(tt) = tag_type_of(&change.tag_type) else {
        return Err(Error::WriteFailed {
            path: copy.to_path_buf(),
            reason: format!("unknown tag type '{}'", change.tag_type),
        });
    };
    if file.tag(tt).is_none() {
        file.insert_tag(Tag::new(tt));
    }
    let Some(tag) = file.tag_mut(tt) else {
        return Err(Error::WriteFailed {
            path: copy.to_path_buf(),
            reason: "the file cannot hold the tag".to_string(),
        });
    };
    tag.insert_text(ItemKey::RecordingDate, change.new.clone());
    save(copy, &file, change.id3v23)
}

/// The recording date item of the tag named in `change`, read from `path`.
pub fn read_date(path: &Path, change: &AudioChange) -> Result<Option<String>> {
    let file = open(path)?;
    let Some(tt) = tag_type_of(&change.tag_type) else {
        return Ok(None);
    };
    Ok(file
        .tag(tt)
        .and_then(|t| t.get_string(ItemKey::RecordingDate))
        .map(str::to_string))
}

/// Puts the original tag state back into `copy` (undo, recovery): the old date text, or no date
/// item when there was none, or no tag at all when the write created it.
pub fn restore_in_copy(copy: &Path, change: &AudioChange) -> Result<()> {
    let mut file = open(copy)?;
    let Some(tt) = tag_type_of(&change.tag_type) else {
        return Err(Error::WriteFailed {
            path: copy.to_path_buf(),
            reason: format!("unknown tag type '{}'", change.tag_type),
        });
    };
    if !change.tag_existed {
        file.remove(tt);
    } else if let Some(tag) = file.tag_mut(tt) {
        match &change.old {
            Some(old) => {
                tag.insert_text(ItemKey::RecordingDate, old.clone());
            }
            None => tag.remove_key(ItemKey::RecordingDate),
        }
        if let Some(y) = &change.old_year {
            tag.insert_text(ItemKey::Year, y.clone());
        }
    }
    save(copy, &file, change.id3v23)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_text_has_no_zone_and_whole_seconds() {
        let w = crate::time::wall(2025, 1, 5, 22, 7, 23).expect("wall");
        assert_eq!(date_text(w), "2025-01-05T22:07:23");
    }

    #[test]
    fn tag_type_names_round_trip() {
        for t in [
            TagType::Id3v2,
            TagType::VorbisComments,
            TagType::Mp4Ilst,
            TagType::RiffInfo,
        ] {
            assert_eq!(tag_type_of(&tag_type_name(t)), Some(t));
        }
    }
}
