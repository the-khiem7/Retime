//! Where the application keeps its files, and the persisted settings (JOB-5, JOB-6).
//!
//! The data folder is `%LOCALAPPDATA%\Retime` (logs and the undo journal); the settings file is
//! `%APPDATA%\Retime\settings.json`. The variable `RETIME_DATA_DIR` moves all of it into one folder,
//! which the smoke script and the tests use so they never touch a real profile.

use retime_core::kinds::Kind;
use retime_core::patterns::CustomPattern;
use retime_core::scan::ScanOptions;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Environment variable that redirects the data folder.
pub const DATA_DIR_VAR: &str = "RETIME_DATA_DIR";

/// The folders and files of the application.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub journal_dir: PathBuf,
    pub settings_file: PathBuf,
}

impl AppPaths {
    /// Resolves the folders from the environment.
    pub fn discover() -> AppPaths {
        if let Some(dir) = std::env::var_os(DATA_DIR_VAR).filter(|v| !v.is_empty()) {
            return AppPaths::under(&PathBuf::from(dir), None);
        }
        let local = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
        AppPaths::under(
            &local.join("Retime"),
            roaming.map(|r| r.join("Retime")).as_deref(),
        )
    }

    /// The folders below `data_dir`; the settings file sits in `settings_dir` when given.
    pub fn under(data_dir: &Path, settings_dir: Option<&Path>) -> AppPaths {
        AppPaths {
            data_dir: data_dir.to_path_buf(),
            logs_dir: data_dir.join("logs"),
            journal_dir: data_dir.join("journal"),
            settings_file: settings_dir.unwrap_or(data_dir).join("settings.json"),
        }
    }
}

/// A custom pattern as stored in the settings file (DET-9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredPattern {
    pub id: String,
    pub label: String,
    pub body: String,
}

impl StoredPattern {
    pub fn to_custom(&self) -> CustomPattern {
        CustomPattern::new(self.id.clone(), self.label.clone(), self.body.clone())
    }
}

/// Everything JOB-6 persists, plus the type filter and the hidden-file switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub last_folder: String,
    pub recursive: bool,
    /// An IANA name; empty means the system zone.
    pub zone: String,
    pub set_file_times: bool,
    pub backup_original: bool,
    pub include_hidden: bool,
    pub kind_image: bool,
    pub kind_video: bool,
    pub kind_audio: bool,
    /// Extra extensions, separated by commas or spaces (SCN-4).
    pub extensions: String,
    pub custom_patterns: Vec<StoredPattern>,
    pub verbose_log: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            last_folder: String::new(),
            recursive: true,
            zone: String::new(),
            set_file_times: true,
            backup_original: false,
            include_hidden: true,
            kind_image: true,
            kind_video: true,
            kind_audio: true,
            extensions: String::new(),
            custom_patterns: Vec::new(),
            verbose_log: false,
        }
    }
}

impl Settings {
    /// Reads the file; a missing or damaged file gives the defaults.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }

    /// Writes the file, creating its folder.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }

    /// The scan options of the type filter (SCN-2, SCN-4, SCN-7). With all three kinds on and no
    /// extension the filter is off, which lists everything supported.
    pub fn scan_options(&self) -> ScanOptions {
        let mut kinds = Vec::new();
        if self.kind_image {
            kinds.push(Kind::Image);
        }
        if self.kind_video {
            kinds.push(Kind::Video);
        }
        if self.kind_audio {
            kinds.push(Kind::Audio);
        }
        let extensions = parse_extensions(&self.extensions);
        let all_kinds = kinds.len() == 3;
        ScanOptions {
            recursive: self.recursive,
            kinds: if all_kinds && extensions.is_empty() {
                None
            } else {
                Some(kinds)
            },
            extensions: if extensions.is_empty() {
                None
            } else {
                Some(extensions)
            },
            include_hidden: self.include_hidden,
        }
    }

    pub fn customs(&self) -> Vec<CustomPattern> {
        self.custom_patterns
            .iter()
            .map(StoredPattern::to_custom)
            .collect()
    }
}

/// Splits `jpg, .MP4 mov` into lower-case extensions without dots.
pub fn parse_extensions(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|s| {
            s.trim()
                .trim_start_matches('*')
                .trim_start_matches('.')
                .to_ascii_lowercase()
        })
        .filter(|s| !s.is_empty())
        .collect();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_requirements() {
        let s = Settings::default();
        assert!(s.recursive, "SCN-2: recurse is on by default");
        assert!(s.set_file_times, "WRT-6: file times are on by default");
        assert!(!s.backup_original, "SAF-5: the _original copy is off by default");
        assert!(s.include_hidden, "SCN-7: hidden files are included by default");
        assert!(s.zone.is_empty(), "TZ-1: the default zone is the system zone");
        assert!(!s.verbose_log);
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let dir = std::env::temp_dir().join(format!("retime-settings-{}", std::process::id()));
        let file = dir.join("sub").join("settings.json");
        let s = Settings {
            last_folder: "C:\\Photos\\Ảnh".to_string(),
            zone: "Asia/Ho_Chi_Minh".to_string(),
            recursive: false,
            backup_original: true,
            custom_patterns: vec![StoredPattern {
                id: "mine".into(),
                label: "Mine".into(),
                body: "x".into(),
            }],
            verbose_log: true,
            ..Settings::default()
        };
        s.save(&file).expect("save");
        assert_eq!(Settings::load(&file), s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_or_damaged_file_gives_the_defaults_and_unknown_keys_are_ignored() {
        let dir = std::env::temp_dir().join(format!("retime-settings-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        assert_eq!(Settings::load(&dir.join("none.json")), Settings::default());
        let bad = dir.join("bad.json");
        std::fs::write(&bad, "{ not json").expect("write");
        assert_eq!(Settings::load(&bad), Settings::default());
        std::fs::write(&bad, "{\"recursive\": false, \"future\": 1}").expect("write");
        let s = Settings::load(&bad);
        assert!(!s.recursive);
        assert!(s.set_file_times);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extensions_are_split_lowered_and_stripped() {
        assert_eq!(
            parse_extensions("JPG, .mp4 *.mov;heic"),
            ["jpg", "mp4", "mov", "heic"]
        );
        assert!(parse_extensions("  ").is_empty());
    }

    #[test]
    fn the_type_filter_becomes_scan_options() {
        let mut s = Settings::default();
        let all = s.scan_options();
        assert!(all.kinds.is_none() && all.extensions.is_none() && all.recursive);
        s.kind_video = false;
        s.kind_audio = false;
        s.extensions = "mp3".into();
        let o = s.scan_options();
        assert_eq!(o.kinds, Some(vec![Kind::Image]));
        assert_eq!(o.extensions, Some(vec!["mp3".to_string()]));
    }

    #[test]
    fn the_data_dir_variable_moves_every_folder() {
        let p = AppPaths::under(Path::new("D:\\x"), None);
        assert_eq!(p.logs_dir, Path::new("D:\\x").join("logs"));
        assert_eq!(p.journal_dir, Path::new("D:\\x").join("journal"));
        assert_eq!(p.settings_file, Path::new("D:\\x").join("settings.json"));
        let q = AppPaths::under(Path::new("D:\\x"), Some(Path::new("D:\\y")));
        assert_eq!(q.settings_file, Path::new("D:\\y").join("settings.json"));
    }
}
