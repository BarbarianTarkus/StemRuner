//! Keyboard shortcuts: the key each action answers to, saved beside the library.

use rune::Key;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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

/// The interface zoom levels the settings offer.
pub const UI_SCALES: [f32; 5] = [0.9, 1.0, 1.1, 1.25, 1.5];

/// The text sizes the settings offer, besides following the system.
pub const TEXT_SCALES: [f32; 4] = [1.0, 1.12, 1.25, 1.5];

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

/// Which palette to draw; the system's own appearance unless forced.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Follow the OS light or dark appearance.
    #[default]
    System,
    /// Always the light palette.
    Light,
    /// Always the dark palette.
    Dark,
}

impl Theme {
    /// Whether the palette is dark, given the OS appearance.
    pub fn dark(self, system: bool) -> bool {
        match self {
            Theme::System => system,
            Theme::Light => false,
            Theme::Dark => true,
        }
    }
}

/// A palette family the interface can be drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    /// StemRuner's own blue-on-near-black palette.
    #[default]
    Default,
    /// Dracula, deep purple.
    Dracula,
    /// One Dark, from Atom.
    OneDark,
    /// Nord, arctic blue.
    Nord,
    /// Solarized, the classic low-contrast pair.
    Solarized,
    /// Gruvbox, warm earth tones.
    Gruvbox,
    /// Catppuccin, pastel.
    Catppuccin,
    /// Tokyo Night, neon on indigo.
    TokyoNight,
}

impl Preset {
    /// Every preset, in the order the settings show them.
    pub const ALL: [Self; 8] = [
        Self::Default,
        Self::Dracula,
        Self::OneDark,
        Self::Nord,
        Self::Solarized,
        Self::Gruvbox,
        Self::Catppuccin,
        Self::TokyoNight,
    ];

    /// The palette's own name; brand names are not translated.
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "StemRuner",
            Self::Dracula => "Dracula",
            Self::OneDark => "One Dark",
            Self::Nord => "Nord",
            Self::Solarized => "Solarized",
            Self::Gruvbox => "Gruvbox",
            Self::Catppuccin => "Catppuccin",
            Self::TokyoNight => "Tokyo Night",
        }
    }

    /// The key the settings row and its tests use.
    pub fn key(self) -> &'static str {
        match self {
            Self::Default => "preset-default",
            Self::Dracula => "preset-dracula",
            Self::OneDark => "preset-one-dark",
            Self::Nord => "preset-nord",
            Self::Solarized => "preset-solarized",
            Self::Gruvbox => "preset-gruvbox",
            Self::Catppuccin => "preset-catppuccin",
            Self::TokyoNight => "preset-tokyo-night",
        }
    }
}

/// One colour of the palette, as the colour editor names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Bg,
    Panel,
    Card,
    Group,
    Deep,
    Line,
    Text,
    Muted,
    Subtle,
    Accent,
    Teal,
    Link,
}

impl Role {
    /// Every role, in the order the colour editor shows them.
    pub const ALL: [Self; 12] = [
        Self::Bg,
        Self::Panel,
        Self::Card,
        Self::Group,
        Self::Deep,
        Self::Line,
        Self::Text,
        Self::Muted,
        Self::Subtle,
        Self::Accent,
        Self::Teal,
        Self::Link,
    ];

    /// The key the override map and the editor field use.
    pub fn key(self) -> &'static str {
        match self {
            Self::Bg => "bg",
            Self::Panel => "panel",
            Self::Card => "card",
            Self::Group => "group",
            Self::Deep => "deep",
            Self::Line => "line",
            Self::Text => "text",
            Self::Muted => "muted",
            Self::Subtle => "subtle",
            Self::Accent => "accent",
            Self::Teal => "teal",
            Self::Link => "link",
        }
    }

    /// The label the colour editor shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Bg => "Fondo",
            Self::Panel => "Panel",
            Self::Card => "Tarjeta",
            Self::Group => "Grupo",
            Self::Deep => "Profundo",
            Self::Line => "Línea",
            Self::Text => "Texto",
            Self::Muted => "Atenuado",
            Self::Subtle => "Sutil",
            Self::Accent => "Acento",
            Self::Teal => "Turquesa",
            Self::Link => "Enlace",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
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
    /// Where yt-dlp saves songs; `None` uses the default folder.
    #[serde(default)]
    pub downloads: Option<PathBuf>,
    /// Download the video too (MP4) instead of audio only.
    #[serde(default)]
    pub download_video: bool,
    /// How large the whole interface is drawn, as a multiplier.
    #[serde(default = "one")]
    pub ui_scale: f32,
    /// The text size; `None` follows the system's own text size.
    #[serde(default)]
    pub text_scale: Option<f32>,
    /// Which palette to draw; the system's unless forced.
    #[serde(default)]
    pub theme: Theme,
    /// Pure black surfaces on the dark palette, for OLED screens.
    #[serde(default)]
    pub oled: bool,
    /// The palette family to draw; the rest of the colours follow it unless overridden.
    #[serde(default)]
    pub preset: Preset,
    /// Colours the user changed, as role key → `#rrggbb` or `#rrggbbaa`.
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
    /// The installed family the interface is drawn in; `None` keeps the bundled Inter.
    #[serde(default)]
    pub font: Option<String>,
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

/// The key an action has before the user rebinds it.
fn default_binding(action: &str) -> String {
    ACTIONS
        .iter()
        .find(|(id, _, _)| *id == action)
        .map_or_else(String::new, |(_, _, key)| (*key).to_string())
}

fn one() -> f32 {
    1.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            gap: 0.0,
            wave_mode: WaveMode::default(),
            stem_dir: None,
            stem_env: None,
            stem_models: None,
            lang: None,
            downloads: None,
            download_video: false,
            ui_scale: 1.0,
            text_scale: None,
            theme: Theme::default(),
            oled: false,
            preset: Preset::default(),
            colors: BTreeMap::new(),
            font: None,
            path: None,
        }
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
            .map_or_else(|| default_binding(action), |(_, key)| key.clone())
    }

    /// Whether the user changed `action` away from its default key.
    pub fn is_custom(&self, action: &str) -> bool {
        self.binding(action) != default_binding(action)
    }

    /// Drops the change to one action, leaving the rest as they are.
    pub fn reset_one(&mut self, action: &str) {
        self.keys.retain(|(id, _)| id != action);
        self.save();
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

    /// Steps the interface zoom to the next preset and saves it.
    pub fn zoom_step(&mut self, up: bool) {
        let i = UI_SCALES
            .iter()
            .position(|k| (k - self.ui_scale).abs() < 0.01)
            .unwrap_or(1);
        let i = if up {
            (i + 1).min(UI_SCALES.len() - 1)
        } else {
            i.saturating_sub(1)
        };
        self.ui_scale = UI_SCALES[i];
        self.save();
    }

    /// Puts the interface zoom back at 100 %.
    pub fn zoom_reset(&mut self) {
        self.ui_scale = 1.0;
        self.save();
    }

    /// The text multiplier: the chosen size, or the system's when automatic.
    pub fn font_scale(&self, system: f32) -> f32 {
        self.text_scale.unwrap_or(system).clamp(0.8, 2.0)
    }

    /// The family the interface is drawn in: the chosen one, or the bundled Inter.
    pub fn sans(&self) -> &str {
        self.font.as_deref().unwrap_or("Inter")
    }

    /// The monospaced family: the platform's own, so times and codes stay tabular.
    pub fn mono(&self) -> &'static str {
        "ui-monospace"
    }

    /// Sets or clears `role`'s colour and saves.
    pub fn set_color(&mut self, role: Role, color: Option<String>) {
        match color {
            Some(hex) => {
                self.colors.insert(role.key().to_string(), hex);
            }
            None => {
                self.colors.remove(role.key());
            }
        }
        self.save();
    }

    /// Drops every colour override, back to the preset alone.
    pub fn clear_colors(&mut self) {
        self.colors.clear();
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
    fn the_theme_follows_the_system_unless_forced() {
        assert!(Theme::System.dark(true));
        assert!(!Theme::System.dark(false));
        assert!(!Theme::Light.dark(true));
        assert!(Theme::Dark.dark(false));
    }

    #[test]
    fn old_settings_without_theme_or_oled_load_as_system() {
        let s: Settings = serde_json::from_str(r#"{"gap":0.0}"#).unwrap();
        assert_eq!(s.theme, Theme::System);
        assert!(!s.oled);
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

    #[test]
    fn a_settings_file_without_colours_or_font_keeps_the_defaults() {
        let s: Settings = serde_json::from_str(r#"{"gap":0.0}"#).unwrap();
        assert_eq!(s.preset, Preset::Default);
        assert!(s.colors.is_empty());
        assert_eq!(s.font, None);
        assert_eq!(s.sans(), "Inter");
    }

    #[test]
    fn the_palette_and_the_colours_round_trip() {
        let mut s = Settings::default();
        s.preset = Preset::OneDark;
        s.set_color(Role::Accent, Some("#bd93f9".into()));
        s.font = Some("Cascadia Code".into());
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.preset, Preset::OneDark);
        assert_eq!(back.colors.get("accent").map(String::as_str), Some("#bd93f9"));
        assert_eq!(back.font.as_deref(), Some("Cascadia Code"));
        assert_eq!(back.sans(), "Cascadia Code");
        assert_eq!(back.mono(), "ui-monospace");
    }

    #[test]
    fn a_preset_is_saved_by_its_name() {
        let json = serde_json::to_string(&Preset::TokyoNight).unwrap();
        assert_eq!(json, "\"tokyo-night\"");
        assert_eq!(Preset::ALL.len(), 8);
        assert_ne!(Preset::OneDark.key(), Preset::TokyoNight.key());
    }

    #[test]
    fn clearing_a_role_override_leaves_the_others() {
        let mut s = Settings::default();
        s.set_color(Role::Bg, Some("#000000".into()));
        s.set_color(Role::Accent, Some("#ff0000".into()));
        s.set_color(Role::Bg, None);
        assert_eq!(s.colors.len(), 1);
        assert!(s.colors.contains_key("accent"));
        s.clear_colors();
        assert!(s.colors.is_empty());
    }

    #[test]
    fn one_shortcut_can_reset_without_touching_the_others() {
        let mut s = Settings::default();
        s.set("play", "P");
        s.set("metro", "N");
        assert!(s.is_custom("play"));
        assert!(!s.is_custom("back"));
        s.reset_one("play");
        assert_eq!(s.binding("play"), "Espacio");
        assert!(!s.is_custom("play"));
        assert_eq!(s.binding("metro"), "N", "the other binding stays");
    }
}
