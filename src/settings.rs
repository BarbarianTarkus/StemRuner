//! Keyboard shortcuts: the key each action answers to, saved beside the library.

use rune::Key;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Every rebindable action: (id, label, default key).
pub const ACTIONS: [(&str, &str, &str); 6] = [
    ("play", "Reproducir / pausa", "Espacio"),
    ("back", "Retroceder 2 s", "←"),
    ("forward", "Avanzar 2 s", "→"),
    ("clear", "Quitar A-B", "Esc"),
    ("metro", "Metrónomo", "M"),
    ("settings", "Abrir los ajustes", "K"),
];

/// How the waveform is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaveMode {
    /// One solid column per pixel, the classic mirrored silhouette.
    Peaks,
    /// Peak halo with a solid RMS core.
    Rms,
    /// The true min and max of every column, asymmetric when the signal is.
    #[default]
    Detail,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    /// Only the bindings the user changed, as (action, key).
    #[serde(default)]
    keys: Vec<(String, String)>,
    /// Seconds of silence before the A-B loop starts again.
    #[serde(default)]
    pub gap: f32,
    /// How the waveform is drawn.
    #[serde(default)]
    pub wave_mode: WaveMode,
    /// Folder holding the separation environment; `None` uses the default.
    #[serde(default)]
    pub stem_dir: Option<PathBuf>,
    /// A venv with audio-separator already installed, used instead of the managed one.
    #[serde(default)]
    pub stem_env: Option<PathBuf>,
    /// Folder with models the user already downloaded, instead of the managed one.
    #[serde(default)]
    pub stem_models: Option<PathBuf>,
    /// The interface language; `None` follows the system.
    #[serde(default)]
    pub lang: Option<String>,
    /// Where to save; `None` keeps the settings in memory only (headless tests).
    #[serde(skip)]
    path: Option<PathBuf>,
}

/// The name a key is saved and shown as; `None` for keys that can't be a shortcut.
pub fn key_name(key: &Key) -> Option<String> {
    Some(match key {
        Key::Text(t) if t == " " => "Espacio".into(),
        Key::Text(t) if !t.trim().is_empty() => t.to_uppercase(),
        Key::Text(_) => return None,
        Key::Enter => "Enter".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "Retroceso".into(),
        Key::Delete => "Supr".into(),
        Key::Left => "←".into(),
        Key::Right => "→".into(),
        Key::Up => "↑".into(),
        Key::Down => "↓".into(),
        Key::Home => "Inicio".into(),
        Key::End => "Fin".into(),
        Key::PageUp => "RePág".into(),
        Key::PageDown => "AvPág".into(),
        Key::Insert => "Insert".into(),
        Key::Escape => "Esc".into(),
        _ => return None,
    })
}

/// The display name of a saved key name, translated; unknown names pass through.
pub fn key_label(name: &str) -> String {
    match name {
        "Espacio" | "Retroceso" | "Supr" | "Inicio" | "Fin" | "RePág" | "AvPág" => {
            t!(name).to_string()
        }
        _ => name.to_string(),
    }
}

fn store() -> Option<PathBuf> {
    crate::library::store_dir().map(|dir| dir.join("settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        let Some(path) = store() else {
            return Self::default();
        };
        let mut s: Self = crate::library::load_json(&path);
        s.path = Some(path);
        s
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        crate::library::save_json(path, self);
    }

    /// The key `action` answers to, or its default.
    pub fn binding(&self, action: &str) -> String {
        self.keys
            .iter()
            .find(|(id, _)| id == action)
            .map(|(_, key)| key.clone())
            .unwrap_or_else(|| {
                ACTIONS
                    .iter()
                    .find(|(id, _, _)| *id == action)
                    .map_or_else(String::new, |(_, _, key)| (*key).to_string())
            })
    }

    pub fn set(&mut self, action: &str, key: &str) {
        self.keys.retain(|(id, _)| id != action);
        self.keys.push((action.to_string(), key.to_string()));
    }

    /// A shortcut every action can't share: the other action bound to `key`, if any.
    pub fn holder(&self, action: &str, key: &str) -> Option<&'static str> {
        ACTIONS
            .iter()
            .map(|(id, _, _)| *id)
            .find(|id| *id != action && self.binding(id).eq_ignore_ascii_case(key))
    }

    pub fn reset(&mut self) {
        self.keys.clear();
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_named_and_defaults_hold() {
        assert_eq!(key_name(&Key::Text(" ".into())).unwrap(), "Espacio");
        assert_eq!(key_name(&Key::Text("a".into())).unwrap(), "A");
        assert_eq!(key_name(&Key::Left).unwrap(), "←");
        let s = Settings::default();
        assert_eq!(s.binding("play"), "Espacio");
        assert_eq!(s.binding("metro"), "M");
        assert_eq!(s.binding("settings"), "K");
    }

    #[test]
    fn a_rebinding_replaces_the_old_key() {
        let mut s = Settings::default();
        s.set("play", "P");
        assert_eq!(s.binding("play"), "P");
        assert_eq!(s.holder("forward", "p"), Some("play"));
        s.reset();
        assert_eq!(s.binding("play"), "Espacio");
    }
}
