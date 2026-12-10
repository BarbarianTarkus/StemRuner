//! Songs and their named fragments, persisted as JSON in the user's app data.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Library {
    #[serde(default)]
    pub songs: Vec<Song>,
    /// Where to save; `None` keeps a library in memory only (headless tests).
    #[serde(skip)]
    pub(crate) path: Option<PathBuf>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Song {
    pub path: PathBuf,
    #[serde(default)]
    pub fragments: Vec<Fragment>,
    /// Length in seconds, filled in the first time the song is decoded.
    #[serde(default)]
    pub secs: Option<f64>,
    /// When it was added, in unix seconds.
    #[serde(default)]
    pub added: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Fragment {
    pub name: String,
    pub a: f64,
    pub b: f64,
    pub speed: f32,
    /// Free labels ("intro", "solo"), typed separated by commas.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Splits "intro, solo , " into ["intro", "solo"], dropping blanks and repeats.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in text.split(',') {
        let tag = tag.trim();
        if !tag.is_empty() && !out.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
            out.push(tag.to_string());
        }
    }
    out
}

impl Song {
    /// The album or artist folder the file came from, shown under the title.
    pub fn folder(&self) -> Option<String> {
        self.path
            .parent()
            .and_then(|dir| dir.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    }

    pub fn name(&self) -> String {
        self.path.file_stem().map_or_else(
            || self.path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Whether the file carries pictures too, so the video panel has something to show.
    pub fn has_video(&self) -> bool {
        has_video(&self.path)
    }
}

/// The containers whose audio is decoded and whose pictures Rune plays on Windows.
pub const VIDEO_EXTENSIONS: [&str; 3] = ["mp4", "m4v", "mov"];

pub fn has_video(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| VIDEO_EXTENSIONS.iter().any(|v| ext.eq_ignore_ascii_case(v)))
}

/// The app's data folder, shared with `settings.json`.
pub fn store_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())?;
    Some(base.join("StemRuner"))
}

fn store() -> Option<PathBuf> {
    store_dir().map(|dir| dir.join("library.json"))
}

/// Reads JSON; a corrupt file is moved aside instead of being overwritten by the next save.
pub(crate) fn load_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = std::fs::read(path) else {
        return T::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("corrupt"));
        T::default()
    })
}

/// Writes JSON beside the target and renames it, so a crash cannot leave half a file.
pub(crate) fn save_json<T: Serialize>(path: &Path, value: &T) {
    let Some(dir) = path.parent() else { return };
    let _ = std::fs::create_dir_all(dir);
    let Ok(json) = serde_json::to_vec_pretty(value) else {
        return;
    };
    let tmp = path.with_extension("tmp");
    // Keep the previous good copy so a bad save never costs a whole library.
    let _ = std::fs::copy(path, path.with_extension("bak"));
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

impl Library {
    pub fn load() -> Self {
        let Some(path) = store() else {
            return Self::default();
        };
        let mut lib: Self = load_json(&path);
        lib.path = Some(path);
        lib
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        save_json(path, self);
    }

    /// Index of the song at `path`, adding it when new.
    pub fn add(&mut self, path: PathBuf) -> usize {
        if let Some(i) = self.songs.iter().position(|s| s.path == path) {
            return i;
        }
        self.songs.push(Song {
            path,
            fragments: Vec::new(),
            secs: None,
            added: now(),
        });
        self.save();
        self.songs.len() - 1
    }
}

/// Seconds since the unix epoch.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "Hoy", "Ayer" or "12 mar" for a unix timestamp.
pub fn date_label(at: u64) -> String {
    const MONTHS: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let day = |secs: u64| secs / 86_400;
    let today = day(now());
    let when = day(at);
    if at == 0 || when > today {
        return String::new();
    }
    match today - when {
        0 => t!("Hoy").to_string(),
        1 => t!("Ayer").to_string(),
        _ => {
            let (_, month, day_of_month) = civil(at / 86_400);
            format!("{} {}", day_of_month, t!(MONTHS[(month - 1) as usize]))
        }
    }
}

/// Days since 1970-01-01 to (year, month, day); Howard Hinnant's civil_from_days.
fn civil(days: u64) -> (i64, u32, u32) {
    // u64 days are never before 1970, so the era is always non-negative
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era as i64 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    // January and February belong to the previous year in this algorithm
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_as_today_yesterday_or_a_day() {
        rust_i18n::set_locale("es");
        assert_eq!(date_label(0), "");
        assert_eq!(date_label(now()), "Hoy");
        assert_eq!(date_label(now() - 86_400), "Ayer");
        // 2007-09-02
        assert_eq!(date_label(1_188_691_200), "2 sep");
    }

    #[test]
    fn only_video_containers_offer_pictures() {
        for name in ["clip.mp4", "CLIP.MOV", "take.m4v"] {
            assert!(has_video(Path::new(name)), "{name}");
        }
        for name in ["song.mp3", "song.flac", "song.wav", "noext"] {
            assert!(!has_video(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn civil_dates_match_the_calendar() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_723), (2024, 1, 1));
        assert_eq!(civil(18_321), (2020, 2, 29));
    }

    #[test]
    fn a_corrupt_file_is_kept_aside_and_saved_atomically() {
        let dir = std::env::temp_dir().join(format!("stemruner-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("library.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"{ not json").unwrap();
        let lib: Library = load_json(&path);
        assert!(
            lib.songs.is_empty(),
            "a broken file loads as an empty library"
        );
        assert!(!path.exists(), "and is moved aside, never overwritten");
        assert!(path.with_extension("corrupt").exists());
        save_json(&path, &lib);
        assert!(path.exists(), "the next save writes a fresh file");
        assert!(load_json::<Library>(&path).songs.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_save_keeps_the_previous_library_beside_it() {
        let dir = std::env::temp_dir().join(format!("stemruner-bak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("library.json");
        let mut lib = Library::default();
        lib.songs.push(Song {
            path: PathBuf::from("a.wav"),
            fragments: Vec::new(),
            secs: Some(1.0),
            added: 1,
        });
        save_json(&path, &lib);
        lib.songs.push(Song {
            path: PathBuf::from("b.wav"),
            fragments: Vec::new(),
            secs: Some(2.0),
            added: 2,
        });
        save_json(&path, &lib);
        let bak: Library = load_json(&path.with_extension("bak"));
        assert_eq!(bak.songs.len(), 1, "the backup holds the previous save");
        assert_eq!(load_json::<Library>(&path).songs.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
