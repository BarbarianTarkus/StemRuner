//! The whole window: song list, waveform with A-B selection, transport, fragments strip, settings.

use std::sync::Arc;

use rune::tok::{self, type_};
use rune::TextStyle;
use rune::{
    Align, Color, Cursor, Cx, Drag, El, FileDialogOptions, LineCap, Phase, PointerButton,
    ScrollSpec, Shape, Side, Tx, WheelEvent, canvas_with, col, el, row, text, text_input,
};

use crate::SideTab;
use crate::library;
use crate::settings;
use crate::stems::{self, StemFilter, StemState, Usage};
use crate::{Filter, SettingsTab, State, VideoDrag};

/// The mock's palette: near-black panels, one blue action colour, teal for the loop.
#[derive(Clone, Copy)]
pub(crate) struct Pal {
    bg: Color,
    panel: Color,
    card: Color,
    line: Color,
    text: Color,
    muted: Color,
    accent: Color,
    subtle: Color,
    teal: Color,
    /// Accent-coloured text, readable on the background.
    link: Color,
    group: Color,
    deep: Color,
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
}

fn c(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::WHITE)
}

fn pal(dark: bool, oled: bool, font: f32) -> Pal {
    if dark && oled {
        Pal {
            bg: Color::BLACK,
            panel: Color::BLACK,
            card: c("#0A0B0D"),
            line: Color::WHITE.alpha(0.12),
            text: c("#E1E2EC"),
            muted: c("#8E929B"),
            subtle: c("#8B8F99"),
            accent: c("#2563EB"),
            teal: c("#34D399"),
            link: c("#93C5FD"),
            group: c("#07080A"),
            deep: Color::BLACK,
            font,
        }
    } else if dark {
        Pal {
            bg: c("#10131A"),
            panel: c("#141519"),
            card: c("#191B23"),
            line: Color::WHITE.alpha(0.08),
            text: c("#E1E2EC"),
            muted: c("#8E929B"),
            subtle: c("#8B8F99"),
            accent: c("#2563EB"),
            teal: c("#34D399"),
            link: c("#93C5FD"),
            group: c("#0F1116"),
            deep: c("#0C0D0E"),
            font,
        }
    } else {
        Pal {
            bg: c("#F4F5F7"),
            panel: c("#FFFFFF"),
            card: c("#FFFFFF"),
            line: c("#DDE1E7"),
            text: c("#191B23"),
            muted: c("#5F6673"),
            subtle: c("#6A707C"),
            accent: c("#2563EB"),
            teal: c("#059669"),
            link: c("#1D4ED8"),
            group: c("#EEF1F5"),
            deep: c("#EDEFF3"),
            font,
        }
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.settings.theme.dark(cx.system_dark());
    cx.zoom(s.settings.ui_scale);
    cx.web_focus();
    cx.press_on_return();
    cx.focus_into_popovers();
    cx.tab_into_view();
    let (win_w, win_h) = cx.window_size();
    let p = pal(
        dark,
        s.settings.oled,
        s.settings.font_scale(cx.system_text_scale()),
    );
    cx.focus_ring(2.0, 2.0, p.accent);
    let mut root = row()
        .w_full()
        .h_full()
        .fill(p.bg)
        .accepts_extensions(&["mp3", "flac", "wav", "m4a", "mp4", "m4v", "mov"])
        .on_drop_hover(|s: &mut State, over, _| s.drop_hot = over)
        .on_drop_files(|s: &mut State, files, _| s.add_paths(files.to_vec()))
        .child(main_col(s, &p, dark, win_w))
        .child(sidebar(s, &p, dark, win_w));
    if s.sidebar_drawer && win_w < 980.0 {
        root = root.child(sidebar_drawer(s, &p, dark, win_w));
    }
    if s.show_settings {
        root = root.child(settings_panel(s, &p, dark, win_w, win_h));
    }
    if s.ytdlp.open {
        root = root.child(download_panel(s, &p, win_w, win_h));
    }
    if s.stems.show_install {
        root = root.child(install_panel(s, &p, win_w, win_h));
    }
    if s.stems.show_separate {
        root = root.child(separate_panel(s, &p, win_w, win_h));
    }
    if s.notice.is_some() {
        root = root.child(notice(s, &p));
    }
    if let Some(i) = s.song_menu.filter(|&i| i < s.lib.songs.len()) {
        root = root.child(song_menu(s, &p, i));
    }
    if let Some(i) = s
        .frag_menu
        .filter(|&i| s.song().is_some_and(|song| i < song.fragments.len()))
    {
        root = root.child(frag_menu(s, &p, i));
    }
    if s.video_on && s.video_float && s.video.is_some() {
        root = root.child(video_float(s, &p, win_w, win_h));
    }
    if s.drop_hot {
        root = root.child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .radius(0.0)
                .fill(p.accent.alpha(0.14))
                .border(2.0, p.accent)
                .center()
                .a11y_hidden()
                .child(
                    row()
                        .px(18.0)
                        .py(10.0)
                        .radius(12.0)
                        .fill(p.card)
                        .border(1.0, p.accent.alpha(0.5))
                        .child(
                            text(t!("Suelta para añadir a la biblioteca"))
                                .font(p.t(type_::TITLE))
                                .color(p.text),
                        ),
                ),
        );
    }
    root
}

mod download;
mod install;
mod overview;
mod practice;
mod separate;
mod settings_panel;
mod sidebar;
mod theme;
mod tracks;
mod video;
mod wave;

pub(crate) use download::*;
pub(crate) use install::*;
pub(crate) use overview::*;
pub(crate) use practice::*;
pub(crate) use separate::*;
pub(crate) use settings_panel::*;
pub(crate) use sidebar::*;
pub(crate) use theme::*;
pub(crate) use tracks::*;
pub(crate) use video::*;
pub(crate) use wave::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_point_stays_inside_tiny_fragments() {
        assert_eq!(cut_point(5.0, 4.0, 6.0), 5.0);
        // narrower than the 0.2 s of air used to panic f64::clamp
        assert_eq!(cut_point(5.0, 5.0, 5.1), 5.1);
        assert_eq!(cut_point(0.0, 5.0, 5.1), 5.1);
    }

    /// WCAG relative luminance; Color carries linear sRGB channels already.
    fn luminance(c: Color) -> f32 {
        0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (hi, lo) = if luminance(a) > luminance(b) { (a, b) } else { (b, a) };
        (luminance(hi) + 0.05) / (luminance(lo) + 0.05)
    }

    #[test]
    fn every_text_token_reads_on_its_background() {
        for (dark, oled) in [(true, false), (false, false), (true, true)] {
            let p = pal(dark, oled, 1.0);
            for (role, fg) in [("text", p.text), ("muted", p.muted), ("subtle", p.subtle)] {
                for (surface, bg) in [("bg", p.bg), ("card", p.card)] {
                    let ratio = contrast(fg, bg);
                    assert!(ratio >= 4.5, "{role} on {surface}: {ratio:.2}:1");
                }
            }
            assert!(contrast(p.link, p.bg) >= 4.5, "link on bg: {dark}/{oled}");
            assert!(contrast(Color::WHITE, p.accent) >= 4.5, "white on accent");
            assert!(contrast(p.teal, p.bg) >= 3.0, "teal on bg: {dark}/{oled}");
        }
    }

    #[test]
    fn oled_turns_dark_surfaces_pure_black() {
        let p = pal(true, true, 1.0);
        assert_eq!(p.bg, Color::BLACK);
        assert_eq!(p.panel, Color::BLACK);
        assert_eq!(p.deep, Color::BLACK);
        // A light theme ignores the OLED setting.
        assert_ne!(pal(false, true, 1.0).bg, Color::BLACK);
        assert_ne!(pal(true, false, 1.0).bg, Color::BLACK);
    }

    #[test]
    fn the_text_setting_scales_every_type_token() {
        let p = pal(true, false, 1.5);
        assert!((p.t(type_::BODY).size - 19.5).abs() < 0.01);
        assert!((p.t(type_::SECTION).size - 17.25).abs() < 0.01);
        assert!((pal(true, false, 1.0).t(type_::BODY).size - 13.0).abs() < 0.01);
    }
}
