//! The last state of the user, reopened when the app starts again.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Everything the app puts back on startup; a missing field keeps its default,
/// so an old or partial file never stops the app from opening.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// The song that was open, by its path in the library.
    pub song: Option<PathBuf>,
    pub playhead: f64,
    pub speed: f32,
    pub zoom: f64,
    pub view0: f64,
    /// The A-B loop as it was left.
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub looping: bool,
    /// The multitrack view, with its stems.
    pub multi: bool,
    /// The click, and whether the user set each value by hand.
    pub bpm: f32,
    pub beat: u32,
    pub user_bpm: bool,
    pub user_beats: bool,
    /// The video panel: shown or not, and how it was laid out.
    pub video_on: bool,
    pub video_float: bool,
    pub video_pos: (f32, f32),
    pub video_h: f32,
    pub video_size: (f32, f32),
    pub video_max: bool,
    pub video_min: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            song: None,
            playhead: 0.0,
            speed: 1.0,
            zoom: 1.0,
            view0: 0.0,
            a: None,
            b: None,
            looping: false,
            multi: false,
            bpm: 120.0,
            beat: 4,
            user_bpm: false,
            user_beats: false,
            video_on: false,
            video_float: false,
            video_pos: (320.0, 96.0),
            video_h: 196.0,
            video_size: (448.0, 282.0),
            video_max: false,
            video_min: false,
        }
    }
}

fn store() -> Option<PathBuf> {
    crate::library::store_dir().map(|dir| dir.join("session.json"))
}

impl Session {
    pub fn load() -> Self {
        store().map_or_else(Self::default, |path| crate::library::load_json(&path))
    }

    pub fn save(&self) {
        if let Some(path) = store() {
            crate::library::save_json(&path, self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_file_keeps_the_defaults() {
        let s: Session = serde_json::from_str(r#"{"playhead": 12.5, "song": "a.wav"}"#).unwrap();
        assert_eq!(s.playhead, 12.5);
        assert_eq!(s.speed, 1.0);
        assert_eq!(s.zoom, 1.0);
        assert_eq!(s.bpm, 120.0);
        assert_eq!(s.beat, 4);
        assert_eq!(s.song, Some(PathBuf::from("a.wav")));
    }

    #[test]
    fn a_saved_session_reads_back_whole() {
        let saved = Session {
            song: Some(PathBuf::from("b.wav")),
            playhead: 9.0,
            speed: 0.75,
            zoom: 2.0,
            view0: 3.0,
            a: Some(8.0),
            b: Some(10.0),
            looping: true,
            multi: true,
            ..Session::default()
        };
        let json = serde_json::to_vec(&saved).unwrap();
        let back: Session = serde_json::from_slice(&json).unwrap();
        assert_eq!(back.song, saved.song);
        assert_eq!(back.playhead, 9.0);
        assert_eq!(back.speed, 0.75);
        assert_eq!(back.zoom, 2.0);
        assert_eq!(
            (back.a, back.b, back.looping),
            (Some(8.0), Some(10.0), true)
        );
        assert!(back.multi);
    }
}

