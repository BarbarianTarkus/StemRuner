//! The whole window: song list, waveform with A-B selection, transport, fragments strip, settings.

use std::sync::Arc;

use rune::tok::{self, type_};
use rune::{
    Align, Color, Cursor, Cx, Drag, El, FileDialogOptions, LineCap, Phase, PointerButton,
    ScrollSpec, Shape, Side, Tx, WheelEvent, canvas_with, col, el, row, text, text_input,
};

use crate::SideTab;
use crate::library;
use crate::settings;
use crate::stems::{self, StemFilter, StemState, Usage};
use crate::{Filter, State};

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
    group: Color,
    deep: Color,
}

fn c(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::WHITE)
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: c("#10131A"),
            panel: c("#141519"),
            card: c("#191B23"),
            line: Color::WHITE.alpha(0.08),
            text: c("#E1E2EC"),
            muted: c("#8E929B"),
            subtle: c("#626670"),
            accent: c("#3B82F6"),
            teal: c("#34D399"),
            group: c("#0F1116"),
            deep: c("#0C0D0E"),
        }
    } else {
        Pal {
            bg: c("#F4F5F7"),
            panel: c("#FFFFFF"),
            card: c("#FFFFFF"),
            line: c("#DDE1E7"),
            text: c("#191B23"),
            muted: c("#6B7280"),
            subtle: c("#9AA1AC"),
            accent: c("#2563EB"),
            teal: c("#059669"),
            group: c("#EEF1F5"),
            deep: c("#EDEFF3"),
        }
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let (win_w, win_h) = cx.window_size();
    let p = pal(dark);
    let mut root = row()
        .w_full()
        .h_full()
        .fill(p.bg)
        .accepts_extensions(&["mp3", "flac", "wav"])
        .on_drop_hover(|s: &mut State, over, _| s.drop_hot = over)
        .on_drop_files(|s: &mut State, files, _| s.add_paths(files.to_vec()))
        .child(main_col(s, &p, dark, win_w))
        .child(sidebar(s, &p, dark, win_w));
    if s.sidebar_drawer && win_w < 980.0 {
        root = root.child(sidebar_drawer(s, &p, dark, win_w));
    }
    if s.show_settings {
        root = root.child(settings_panel(s, &p, win_w));
    }
    if s.stems.show_install {
        root = root.child(install_panel(s, &p, win_w));
    }
    if s.stems.show_separate {
        root = root.child(separate_panel(s, &p, win_w, win_h));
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
                                .font(type_::TITLE)
                                .color(p.text),
                        ),
                ),
        );
    }
    root
}

mod install;
mod overview;
mod practice;
mod separate;
mod sidebar;
mod theme;
mod tracks;
mod wave;

pub(crate) use install::*;
pub(crate) use overview::*;
pub(crate) use practice::*;
pub(crate) use separate::*;
pub(crate) use sidebar::*;
pub(crate) use theme::*;
pub(crate) use tracks::*;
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
