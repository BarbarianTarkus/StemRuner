//! The interface palette: the preset ramps, the user's colour overrides and OLED.

use std::collections::BTreeMap;

use rune::{Color, TextStyle};

use crate::settings::{Preset, Role};

/// The colours the interface is drawn with, one role each.
#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub(crate) bg: Color,
    pub(crate) panel: Color,
    pub(crate) card: Color,
    pub(crate) line: Color,
    pub(crate) text: Color,
    pub(crate) muted: Color,
    pub(crate) accent: Color,
    pub(crate) subtle: Color,
    pub(crate) teal: Color,
    /// Accent-coloured text, readable on the background.
    pub(crate) link: Color,
    pub(crate) group: Color,
    pub(crate) deep: Color,
    /// What reads on top of an accent fill: white or black, whichever contrasts more.
    pub(crate) on_accent: Color,
    /// The text multiplier applied by Pal::t.
    font: f32,
}

impl Pal {
    /// A type token scaled by the text size setting.
    pub(crate) fn t(&self, style: TextStyle) -> TextStyle {
        if (self.font - 1.0).abs() < 0.001 {
            style
        } else {
            TextStyle {
                size: style.size * self.font,
                ..style
            }
        }
    }

    /// The colour a role names.
    pub(crate) fn get(&self, role: Role) -> Color {
        match role {
            Role::Bg => self.bg,
            Role::Panel => self.panel,
            Role::Card => self.card,
            Role::Group => self.group,
            Role::Deep => self.deep,
            Role::Line => self.line,
            Role::Text => self.text,
            Role::Muted => self.muted,
            Role::Subtle => self.subtle,
            Role::Accent => self.accent,
            Role::Teal => self.teal,
            Role::Link => self.link,
        }
    }

    /// Replaces the colour a role names.
    fn set(&mut self, role: Role, color: Color) {
        match role {
            Role::Bg => self.bg = color,
            Role::Panel => self.panel = color,
            Role::Card => self.card = color,
            Role::Group => self.group = color,
            Role::Deep => self.deep = color,
            Role::Line => self.line = color,
            Role::Text => self.text = color,
            Role::Muted => self.muted = color,
            Role::Subtle => self.subtle = color,
            Role::Accent => self.accent = color,
            Role::Teal => self.teal = color,
            Role::Link => self.link = color,
        }
    }

    /// The colour the editor shows for a role: #rrggbb, or #rrggbbaa when it has alpha.
    pub(crate) fn hex_of(&self, role: Role) -> String {
        let hex = self.get(role).hex();
        if hex.ends_with("ff") {
            hex[..7].to_string()
        } else {
            hex
        }
    }
}

pub(crate) fn c(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::WHITE)
}

/// A preset's colours before the overrides; the hairline carries its own alpha.
fn ramp(preset: Preset, dark: bool) -> Pal {
    let (bg, panel, card, group, deep, line, text, muted, subtle, accent, teal, link) =
        match (preset, dark) {
            (Preset::Default, true) => (
                c("#10131A"), c("#141519"), c("#191B23"), c("#0F1116"), c("#0C0D0E"),
                Color::WHITE.alpha(0.08), c("#E1E2EC"), c("#8E929B"), c("#8B8F99"),
                c("#2563EB"), c("#34D399"), c("#93C5FD"),
            ),
            (Preset::Default, false) => (
                c("#F4F5F7"), c("#FFFFFF"), c("#FFFFFF"), c("#EEF1F5"), c("#EDEFF3"),
                c("#DDE1E7"), c("#191B23"), c("#5F6673"), c("#6A707C"),
                c("#2563EB"), c("#059669"), c("#1D4ED8"),
            ),
            (Preset::Dracula, true) => (
                c("#282A36"), c("#21222C"), c("#343746"), c("#21222C"), c("#191A21"),
                Color::WHITE.alpha(0.10), c("#F8F8F2"), c("#A9B1D6"), c("#9AA2C4"),
                c("#BD93F9"), c("#50FA7B"), c("#8BE9FD"),
            ),
            (Preset::Dracula, false) => (
                c("#FFF9E8"), c("#FBF3DF"), c("#F3ECD8"), c("#F3ECD8"), c("#EDE4CE"),
                c("#E4DCC6"), c("#1F1F1F"), c("#5F5A48"), c("#6B6653"),
                c("#644AC9"), c("#14710A"), c("#036A96"),
            ),
            (Preset::OneDark, true) => (
                c("#282C34"), c("#21252B"), c("#2C313A"), c("#21252B"), c("#1B1E24"),
                Color::WHITE.alpha(0.10), c("#ABB2BF"), c("#A2AAB8"), c("#9AA2B1"),
                c("#61AFEF"), c("#98C379"), c("#56B6C2"),
            ),
            (Preset::OneDark, false) => (
                c("#FAFAFA"), c("#FFFFFF"), c("#F0F0F1"), c("#F0F0F1"), c("#E8E8EA"),
                c("#E2E2E4"), c("#383A42"), c("#696C77"), c("#5F626D"),
                c("#4078F2"), c("#50A14F"), c("#037BB0"),
            ),
            (Preset::Nord, true) => (
                c("#2E3440"), c("#272C36"), c("#3B4252"), c("#2B303B"), c("#232831"),
                Color::WHITE.alpha(0.10), c("#ECEFF4"), c("#AAB6CB"), c("#A4AFC1"),
                c("#88C0D0"), c("#A3BE8C"), c("#8FBCBB"),
            ),
            (Preset::Nord, false) => (
                c("#ECEFF4"), c("#FFFFFF"), c("#FFFFFF"), c("#E5E9F0"), c("#DCE1E9"),
                c("#D8DEE9"), c("#2E3440"), c("#4F5C72"), c("#5B687E"),
                c("#4C6E96"), c("#4A7A52"), c("#2B6A8F"),
            ),
            (Preset::Solarized, true) => (
                c("#002B36"), c("#073642"), c("#073642"), c("#073642"), c("#00252E"),
                Color::WHITE.alpha(0.10), c("#93A1A1"), c("#9FB0B0"), c("#93A6A6"),
                c("#268BD2"), c("#2AA198"), c("#6FC3DF"),
            ),
            (Preset::Solarized, false) => (
                c("#FDF6E3"), c("#FFFCF0"), c("#EEE8D5"), c("#EEE8D5"), c("#E4DCC5"),
                c("#DDD6C1"), c("#455B61"), c("#52666D"), c("#586C73"),
                c("#1F6FA8"), c("#20766E"), c("#1C6F9E"),
            ),
            (Preset::Gruvbox, true) => (
                c("#282828"), c("#1D2021"), c("#3C3836"), c("#32302F"), c("#1D2021"),
                Color::WHITE.alpha(0.10), c("#EBDBB2"), c("#C2B59B"), c("#B9AC92"),
                c("#FABD2F"), c("#8EC07C"), c("#83A598"),
            ),
            (Preset::Gruvbox, false) => (
                c("#FBF1C7"), c("#FFF9D7"), c("#F2E5BC"), c("#F2E5BC"), c("#EBDFB5"),
                c("#E5D9B0"), c("#3C3836"), c("#5F574F"), c("#6B635B"),
                c("#8F6100"), c("#3F6B2F"), c("#076678"),
            ),
            (Preset::Catppuccin, true) => (
                c("#1E1E2E"), c("#181825"), c("#313244"), c("#313244"), c("#11111B"),
                Color::WHITE.alpha(0.10), c("#CDD6F4"), c("#B0B7D4"), c("#A6ADCA"),
                c("#CBA6F7"), c("#A6E3A1"), c("#89DCEB"),
            ),
            (Preset::Catppuccin, false) => (
                c("#EFF1F5"), c("#FFFFFF"), c("#E6E9EF"), c("#E6E9EF"), c("#DCE0E8"),
                c("#DCE0E8"), c("#4C4F69"), c("#5F6379"), c("#65687D"),
                c("#8839EF"), c("#2F7D20"), c("#1D63EE"),
            ),
            (Preset::TokyoNight, true) => (
                c("#1A1B26"), c("#16161E"), c("#292E42"), c("#1F2335"), c("#13131A"),
                Color::WHITE.alpha(0.10), c("#C0CAF5"), c("#A9B1D6"), c("#9AA5CE"),
                c("#7AA2F7"), c("#9ECE6A"), c("#7DCFFF"),
            ),
            (Preset::TokyoNight, false) => (
                c("#E1E2E7"), c("#F0F1F5"), c("#D7D8DE"), c("#D7D8DE"), c("#CFD1D8"),
                c("#D2D3DA"), c("#343B58"), c("#4F5573"), c("#585D7C"),
                c("#2E7DE9"), c("#3A7A2F"), c("#1E6A97"),
            ),
        };
    Pal {
        bg,
        panel,
        card,
        line,
        text,
        muted,
        accent,
        subtle,
        teal,
        link,
        group,
        deep,
        on_accent: on_color(accent),
        font: 1.0,
    }
}

/// A preset as the settings preview it: no overrides, no OLED.
pub(crate) fn preview(preset: Preset, dark: bool, font: f32) -> Pal {
    Pal { font, ..ramp(preset, dark) }
}

/// The palette in force: the preset, the user's overrides, then OLED.
pub(crate) fn palette(
    preset: Preset,
    dark: bool,
    oled: bool,
    font: f32,
    colors: &BTreeMap<String, String>,
) -> Pal {
    let mut p = preview(preset, dark, font);
    for role in Role::ALL {
        if let Some(color) = colors.get(role.key()).and_then(|hex| rune::color::hex(hex)) {
            p.set(role, color);
        }
    }
    if dark && oled {
        p.bg = Color::BLACK;
        p.panel = Color::BLACK;
        p.deep = Color::BLACK;
        p.card = c("#0A0B0D");
        p.group = c("#07080A");
        p.line = Color::WHITE.alpha(0.12);
    }
    p.on_accent = on_color(p.accent);
    p
}

/// Black or white on top of a fill, whichever reads better: 0.179 is where they tie (WCAG).
fn on_color(fill: Color) -> Color {
    let luminance = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
    if luminance > 0.179 {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::tok::type_;

    /// WCAG relative luminance; Color carries linear sRGB channels already.
    fn luminance(c: Color) -> f32 {
        0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (hi, lo) = if luminance(a) > luminance(b) { (a, b) } else { (b, a) };
        (luminance(hi) + 0.05) / (luminance(lo) + 0.05)
    }

    #[test]
    fn every_preset_reads_on_its_background() {
        let empty = BTreeMap::new();
        for preset in Preset::ALL {
            for (dark, oled) in [(true, false), (false, false), (true, true)] {
                let p = palette(preset, dark, oled, 1.0, &empty);
                let where_ = format!("{} ({dark}/{oled})", preset.label());
                for (role, fg) in [("text", p.text), ("muted", p.muted), ("subtle", p.subtle)] {
                    for (surface, bg) in [("bg", p.bg), ("card", p.card)] {
                        let ratio = contrast(fg, bg);
                        assert!(ratio >= 4.5, "{where_}: {role} on {surface}: {ratio:.2}:1");
                    }
                }
                assert!(contrast(p.link, p.bg) >= 4.5, "{where_}: link on bg");
                assert!(contrast(p.teal, p.bg) >= 3.0, "{where_}: teal on bg");
                assert!(contrast(p.on_accent, p.accent) >= 4.5, "{where_}: text on accent");
            }
        }
    }

    #[test]
    fn an_override_replaces_a_role_and_a_bad_hex_is_ignored() {
        let mut colors = BTreeMap::new();
        colors.insert("accent".to_string(), "#ff0000".to_string());
        colors.insert("bg".to_string(), "not a colour".to_string());
        let p = palette(Preset::Dracula, true, false, 1.0, &colors);
        assert_eq!(p.accent, c("#FF0000"));
        assert_eq!(p.bg, preview(Preset::Dracula, true, 1.0).bg, "a bad hex keeps the preset");
        assert_eq!(p.on_accent, Color::BLACK, "black reads on the red");
    }

    #[test]
    fn on_accent_picks_the_readable_one() {
        assert_eq!(on_color(c("#FABD2F")), Color::BLACK);
        assert_eq!(on_color(c("#2563EB")), Color::WHITE);
    }

    #[test]
    fn oled_turns_dark_surfaces_pure_black() {
        let empty = BTreeMap::new();
        let p = palette(Preset::Default, true, true, 1.0, &empty);
        assert_eq!(p.bg, Color::BLACK);
        assert_eq!(p.panel, Color::BLACK);
        assert_eq!(p.deep, Color::BLACK);
        // A light theme ignores the OLED setting.
        assert_ne!(palette(Preset::Default, false, true, 1.0, &empty).bg, Color::BLACK);
        assert_ne!(palette(Preset::Default, true, false, 1.0, &empty).bg, Color::BLACK);
        // Another preset keeps its accents, on black.
        let nord = palette(Preset::Nord, true, true, 1.0, &empty);
        assert_eq!(nord.bg, Color::BLACK);
        assert_eq!(nord.accent, preview(Preset::Nord, true, 1.0).accent);
    }

    #[test]
    fn the_text_setting_scales_every_type_token() {
        let empty = BTreeMap::new();
        let p = palette(Preset::Default, true, false, 1.5, &empty);
        assert!((p.t(type_::BODY).size - 19.5).abs() < 0.01);
        assert!((p.t(type_::SECTION).size - 17.25).abs() < 0.01);
        let one = palette(Preset::Default, true, false, 1.0, &empty);
        assert!((one.t(type_::BODY).size - 13.0).abs() < 0.01);
    }

    #[test]
    fn the_editor_shows_six_digits_unless_the_colour_has_alpha() {
        let empty = BTreeMap::new();
        let p = palette(Preset::Default, true, false, 1.0, &empty);
        assert_eq!(p.hex_of(Role::Bg), "#10131a");
        assert_eq!(p.hex_of(Role::Line).len(), 9, "a hairline keeps its alpha");
    }
}