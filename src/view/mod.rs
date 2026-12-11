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

mod appearance;
mod palette;

pub(crate) use appearance::*;
pub(crate) use palette::*;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.settings.theme.dark(cx.system_dark());
    cx.zoom(s.settings.ui_scale);
    cx.web_focus();
    cx.press_on_return();
    cx.focus_into_popovers();
    cx.tab_into_view();
    let (win_w, win_h) = cx.window_size();
    let p = palette(
        s.settings.preset,
        dark,
        s.settings.oled,
        s.settings.font_scale(cx.system_text_scale()),
        &s.settings.colors,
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
}
