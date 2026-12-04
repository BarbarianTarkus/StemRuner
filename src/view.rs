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
use crate::stems::{self, StemFilter, StemState};
use crate::{Filter, State};

/// The mock's 24×24 SVG paths, stroked with `line_icon`.
const ICON_METRONOME: &str = "M12 3v18M12 3l7 18H5L12 3ZM12 11l4-4";
const ICON_REPEAT: &str =
    "M17 2l4 4-4 4M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H3";
const ICON_TRASH: &str = "M3 6h18M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6M10 11v6M14 11v6";
const ICON_X: &str = "M6 6l12 12M6 18L18 6";

/// The mock's palette: near-black panels, one blue action colour, teal for the loop.
#[derive(Clone, Copy)]
struct Pal {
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
    let p = pal(dark);
    let mut root = row()
        .w_full()
        .h_full()
        .fill(p.bg)
        .accepts_extensions(&["mp3", "flac", "wav"])
        .on_drop_hover(|s: &mut State, over, _| s.drop_hot = over)
        .on_drop_files(|s: &mut State, files, _| s.add_paths(files.to_vec()))
        .child(main_col(s, &p, dark))
        .child(sidebar(s, &p, dark));
    if s.show_settings {
        root = root.child(settings_panel(s, &p));
    }
    if s.stems.show_install {
        root = root.child(install_panel(s, &p));
    }
    if s.stems.show_separate {
        root = root.child(separate_panel(s, &p));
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
                            text("Suelta para añadir a la biblioteca")
                                .font(type_::TITLE)
                                .color(p.text),
                        ),
                ),
        );
    }
    root
}

/// The one filled button: playing, closing a dialog.
fn primary(p: &Pal, key: impl Into<String>, label: &str) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .px(14.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.accent)
        .hover_fill(p.accent.alpha(0.88))
        .press_fill(p.accent.alpha(0.76))
        .child(text(label).font(type_::BODY).color(Color::WHITE))
}

/// A button that is a border and a hover, like the mock's secondary actions.
fn outlined(p: &Pal, key: impl Into<String>, label: &str) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .px(12.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .press_fill(p.group)
        .child(text(label).font(type_::BODY).color(p.text))
}

/// A button with no background of its own, for inside a group.
fn flat(p: &Pal, key: impl Into<String>, label: &str) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .px(9.0)
        .py(4.0)
        .radius(6.0)
        .hover_fill(p.line)
        .press_fill(p.line)
        .child(text(label).font(type_::BODY).color(p.text))
}

/// The pill that holds a minus, a value and a plus, as in the mock.
fn group(p: &Pal, kids: Vec<El>) -> El {
    row()
        .gap(1.0)
        .padding(2.0)
        .radius(10.0)
        .fill(p.group)
        .items_center()
        .children(kids)
}

fn keycap(p: &Pal, label: &str) -> El {
    el().px(7.0)
        .py(3.0)
        .radius(5.0)
        .fill(p.group)
        .border(1.0, p.line)
        .child(text(label).font(type_::MONO_CAPTION).color(p.muted))
}

fn dot(color: Color) -> El {
    el().w(6.0).h(6.0).radius(3.0).fill(color)
}

fn chip(p: &Pal, filter: Filter, on: bool) -> El {
    el().key(filter.key())
        .role("button")
        .label(filter.label())
        .px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(if on {
            p.text.alpha(0.10)
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if on { p.line } else { Color::TRANSPARENT })
        .hover_fill(p.card)
        .on_press(move |s: &mut State| s.set_filter(filter))
        .child(
            text(filter.label())
                .font(type_::SECTION)
                .color(if on { p.text } else { p.muted }),
        )
}

fn tag_chip(p: &Pal, key: impl Into<String>, label: &str, on: bool) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(if on {
            p.text.alpha(0.10)
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if on { p.line } else { Color::TRANSPARENT })
        .hover_fill(p.card)
        .child(text(label.to_string()).font(type_::SECTION).color(if on {
            p.text
        } else {
            p.muted
        }))
}

/// A two-option switch, e.g. Stereo | 5.1.
fn seg(p: &Pal, key: impl Into<String>, label: &str, on: bool, enabled: bool) -> El {
    let color = if on {
        p.accent
    } else if enabled {
        p.muted
    } else {
        p.subtle
    };
    let button = el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .px(7.0)
        .py(2.0)
        .radius(4.0)
        .fill(if on {
            p.accent.alpha(0.18)
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.card)
        .child(text(label.to_string()).font(type_::SECTION).color(color));
    if enabled {
        button
    } else {
        button.disabled(true)
    }
}

/// The bar that appears over a list once rows are marked.
fn bulk_bar(p: &Pal, key: &str, label: String, actions: Vec<El>) -> El {
    row()
        .key(key)
        .w_full()
        .px(8.0)
        .py(5.0)
        .gap(4.0)
        .items_center()
        .radius(8.0)
        .fill(p.accent.alpha(0.10))
        .border(1.0, p.accent.alpha(0.35))
        .child(text(label).font(type_::MONO_CAPTION).color(p.text))
        .child(el().grow(1.0))
        .children(actions)
}

/// The right sidebar: two tabs of lists, or the thin rail while collapsed.
fn sidebar(s: &State, p: &Pal, dark: bool) -> El {
    if !s.sidebar_open {
        return rail(s, p);
    }
    let songs = s.lib.songs.len();
    let frags = s.song().map_or(0, |song| song.fragments.len());
    let tab = |which: SideTab, label: String, on: bool| -> El {
        let key = match which {
            SideTab::Songs => "side-tab-songs",
            SideTab::Fragments => "side-tab-fragments",
        };
        el().key(key)
            .role("tab")
            .label(label.clone())
            .px(8.0)
            .py(3.0)
            .radius(5.0)
            .fill(if on {
                p.text.alpha(0.10)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(p.card)
            .on_press(move |s: &mut State| s.side_tab = which)
            .child(
                text(label)
                    .font(type_::SECTION)
                    .color(if on { p.text } else { p.muted }),
            )
    };
    let head = row()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(4.0)
        .items_center()
        .child(
            icon(p, "sidebar-close", "⟩", "Plegar la barra lateral")
                .on_press(|s: &mut State| s.sidebar_open = false),
        )
        .child(tab(
            SideTab::Songs,
            format!("Canciones {songs}"),
            s.side_tab == SideTab::Songs,
        ))
        .child(tab(
            SideTab::Fragments,
            format!("Fragmentos {frags}"),
            s.side_tab == SideTab::Fragments,
        ))
        .child(el().grow(1.0));
    let content = match s.side_tab {
        SideTab::Songs => songs_tab(s, p),
        SideTab::Fragments => fragments_tab(s, p, dark),
    };
    col()
        .w(280.0)
        .h_full()
        .fill(p.panel)
        .child(head)
        .child(el().w_full().h(1.0).fill(p.line))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(12.0)
                .child(content),
        )
        .child(el().w_full().h(1.0).fill(p.line))
        .child(
            row()
                .key("settings-open")
                .role("button")
                .label("Atajos…")
                .w_full()
                .px(12.0)
                .py(7.0)
                .items_center()
                .hover_fill(p.group)
                .on_press(|s: &mut State| {
                    s.show_settings = !s.show_settings;
                    s.capturing = None;
                })
                .child(text("Atajos…").font(type_::LABEL).color(p.text))
                .child(el().grow(1.0))
                .child(keycap(p, "Ctrl+K")),
        )
}

/// What the sidebar leaves behind when collapsed: reopen and a tab per list.
fn rail(s: &State, p: &Pal) -> El {
    let button = |key: &'static str, glyph: &'static str, label: &'static str, which: SideTab| {
        let on = s.side_tab == which;
        el().key(key)
            .role("button")
            .label(label)
            .w_full()
            .h(30.0)
            .center()
            .radius(6.0)
            .fill(if on {
                p.accent.alpha(0.18)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(p.group)
            .on_press(move |s: &mut State| {
                s.side_tab = which;
                s.sidebar_open = true;
            })
            .child(
                text(glyph)
                    .font(type_::BODY)
                    .color(if on { p.accent } else { p.muted }),
            )
    };
    col()
        .w(44.0)
        .h_full()
        .px(7.0)
        .py(10.0)
        .gap(6.0)
        .fill(p.panel)
        .child(
            icon(p, "sidebar-open", "⟨", "Abrir la barra lateral")
                .on_press(|s: &mut State| s.sidebar_open = true),
        )
        .child(button("rail-songs", "♪", "Canciones", SideTab::Songs))
        .child(button(
            "rail-fragments",
            "▤",
            "Fragmentos",
            SideTab::Fragments,
        ))
        .child(el().grow(1.0))
}

/// The Fragments tab: the compact form, search, tags, selection and the list.
fn fragments_tab(s: &State, p: &Pal, dark: bool) -> El {
    let name = text_input(&s.edit, type_::BODY)
        .key("fragment-name")
        .label("Nombre del fragmento")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .py(5.0)
        .radius(6.0)
        .fill(p.card)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("Nuevo fragmento…", p.muted)
        .on_edit(|s: &mut State| &mut s.edit);
    let save_glyph = if s.editing.is_some() { "✓" } else { "+" };
    let mut save = el()
        .key("save-fragment")
        .role("button")
        .label(if s.editing.is_some() {
            "Actualizar fragmento"
        } else {
            "Guardar fragmento"
        })
        .w(34.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(p.accent)
        .hover_fill(p.accent.alpha(0.85))
        .on_press(|s: &mut State| s.save_fragment())
        .child(text(save_glyph).font(type_::BODY).color(Color::WHITE));
    if s.a.is_none() || s.b.is_none() {
        save = save.disabled(true);
    }
    let tags = text_input(&s.tag_edit, type_::BODY)
        .key("fragment-tags")
        .label("Etiquetas del fragmento")
        .single_line()
        .w_full()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .fill(p.card)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("Etiquetas (ej. intro, solo)", p.muted)
        .on_edit(|s: &mut State| &mut s.tag_edit);
    let selection = match (s.a, s.b) {
        (Some(a), Some(b)) => format!("Selección {} – {}", timecode(a), timecode(b)),
        _ => "Marca A y B en la onda para guardar".to_string(),
    };

    let needle = s.frag_query.text.trim().to_lowercase();
    let shown_tag = s.frag_filter.clone();
    let items: Vec<El> = s
        .song()
        .map(|song| {
            song.fragments
                .iter()
                .enumerate()
                .filter(|(_, f)| match &shown_tag {
                    Some(tag) => f.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)),
                    None => true,
                })
                .filter(|(_, f)| {
                    needle.is_empty()
                        || f.name.to_lowercase().contains(&needle)
                        || f.tags.iter().any(|t| t.to_lowercase().contains(&needle))
                })
                .map(|(i, f)| fragment_row(s, p, dark, i, f))
                .collect()
        })
        .unwrap_or_default();

    let body = if items.is_empty() {
        text("Aún no hay fragmentos: marca A-B en la onda y guarda uno.")
            .font(type_::LABEL)
            .color(p.muted)
    } else {
        col().w_full().gap(2.0).children(items)
    };

    let mut chips = vec![
        tag_chip(p, "frag-filter-all", "Todas", s.frag_filter.is_none())
            .on_press(|s: &mut State| s.frag_filter = None),
    ];
    for (i, tag) in s.fragment_tags().iter().enumerate() {
        let tag = tag.clone();
        let on = s.frag_filter.as_deref() == Some(tag.as_str());
        chips.push(tag_chip(p, format!("frag-filter-{i}"), &tag, on).on_press(
            move |s: &mut State| {
                s.frag_filter = if s.frag_filter.as_deref() == Some(tag.as_str()) {
                    None
                } else {
                    Some(tag.clone())
                };
            },
        ));
    }

    let mut panel = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(name)
                .child(save),
        )
        .child(tags)
        .child(text(selection).font(type_::MONO_CAPTION).color(p.subtle))
        .child(
            text_input(&s.frag_query, type_::BODY)
                .key("frag-search")
                .label("Filtrar fragmentos")
                .single_line()
                .w_full()
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .fill(p.card)
                .placeholder(
                    &format!(
                        "Filtrar {} fragmentos…",
                        s.song().map_or(0, |song| song.fragments.len())
                    ),
                    p.muted,
                )
                .on_edit(|s: &mut State| &mut s.frag_query),
        )
        .child(row().w_full().gap(4.0).flex_wrap().children(chips));
    if s.join_sel.len() >= 2 {
        if let Some((a, b)) = s.join_span() {
            panel = panel.child(
                outlined(
                    p,
                    "join-loop",
                    &format!(
                        "Bucle unido ({}) · {}–{}",
                        s.join_sel.len(),
                        timecode(a),
                        timecode(b)
                    ),
                )
                .on_press(|s: &mut State| s.play_joined()),
            );
        }
    }
    if !s.frag_sel.is_empty() {
        panel = panel.child(bulk_bar(
            p,
            "bulk-frags",
            format!("{} seleccionados", s.frag_sel.len()),
            vec![
                bulk_icon(p, "bulk-frags-clear", ICON_X, "Limpiar seleccion")
                    .on_press(|s: &mut State| s.frag_sel.clear()),
                bulk_icon(
                    p,
                    "bulk-frags-merge",
                    ICON_REPEAT,
                    "Unir los fragmentos seleccionados",
                )
                .on_press(|s: &mut State| s.bulk_merge_fragments()),
                bulk_icon(
                    p,
                    "bulk-frags-remove",
                    ICON_TRASH,
                    "Eliminar los fragmentos seleccionados",
                )
                .on_press(|s: &mut State| s.bulk_remove_fragments()),
            ],
        ));
    }
    panel.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(2.0)
            .scroll(ScrollSpec::default())
            .child(body),
    )
}

/// One fragment of the list: play, mark, open its menu.
fn fragment_row(s: &State, p: &Pal, dark: bool, i: usize, f: &library::Fragment) -> El {
    let name = f.name.clone();
    let color = tok::accent(i + 1, dark);
    let sub = format!(
        "{} – {} · {:.1} s · {:.2}×",
        timecode(f.a),
        timecode(f.b),
        f.b - f.a,
        f.speed
    );
    let badges: Vec<El> = f
        .tags
        .iter()
        .map(|t| {
            el().px(6.0)
                .py(1.0)
                .radius(4.0)
                .fill(color.alpha(0.18))
                .child(text(t.clone()).font(type_::MONO_CAPTION).color(color))
        })
        .collect();
    row()
        .key(format!("frag-{i}"))
        .role("button")
        .label(name.clone())
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .fill(if s.editing == Some(i) {
            color.alpha(0.14)
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if s.editing == Some(i) {
                color.alpha(0.4)
            } else {
                Color::TRANSPARENT
            },
        )
        .hover_fill(p.group)
        .on_secondary_press(move |s: &mut State, _, _| s.frag_menu = Some(i))
        .child(
            tick(
                p,
                format!("frag-pick-{i}"),
                s.frag_sel.contains(&i),
                "Seleccionar fragmento",
            )
            .on_press(move |s: &mut State| s.toggle_frag_sel(i)),
        )
        .child(el().w(3.0).h(24.0).radius(1.5).fill(color))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .on_press(move |s: &mut State| s.use_fragment(i))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(text(name).font(type_::LABEL).color(p.text).truncate())
                        .children(badges),
                )
                .child(text(sub).font(type_::MONO_CAPTION).color(color.alpha(0.8))),
        )
        .child(
            icon(p, format!("play-{i}"), "▶", "Reproducir fragmento").on_press(
                move |s: &mut State| {
                    s.use_fragment(i);
                    if !s.playing {
                        s.play_pause();
                    }
                },
            ),
        )
        .child(
            icon(p, format!("frag-more-{i}"), "⋮", "Acciones del fragmento")
                .on_press(move |s: &mut State| s.frag_menu = Some(i)),
        )
}

/// Where "cut here" lands: the cursor, a tenth inside the fragment even when it is tiny.
fn cut_point(playhead: f64, a: f64, b: f64) -> f64 {
    let lo = a + 0.1;
    playhead.clamp(lo, (b - 0.1).max(lo))
}

/// ⋮ menu on a fragment row.
fn frag_menu(s: &State, p: &Pal, i: usize) -> El {
    let Some(f) = s.song().and_then(|song| song.fragments.get(i)) else {
        return el();
    };
    let cut_at = cut_point(s.playhead, f.a, f.b);
    let panel = col()
        .key("frag-menu")
        .role("menu")
        .label(f.name.clone())
        .anchored(format!("frag-more-{i}"), Side::Left, Align::Start, 6.0)
        .w(220.0)
        .padding(6.0)
        .gap(2.0)
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line)
        .child(
            menuitem(p, "frag-menu-play", "Reproducir", true).on_press(move |s: &mut State| {
                s.frag_menu = None;
                s.use_fragment(i);
            }),
        )
        .child(
            menuitem(p, "frag-menu-edit", "Editar", true).on_press(move |s: &mut State| {
                s.frag_menu = None;
                s.edit_fragment(i);
            }),
        )
        .child(
            menuitem(p, "frag-menu-cut", "Cortar en el cursor", true).on_press(
                move |s: &mut State| {
                    s.frag_menu = None;
                    s.split_fragment(i, cut_at);
                },
            ),
        )
        .child(
            menuitem(p, "frag-menu-join", "Incluir en el bucle unido", true).on_press(
                move |s: &mut State| {
                    s.frag_menu = None;
                    s.toggle_join(i);
                },
            ),
        )
        .child(
            menuitem(p, "frag-menu-del", "Eliminar", true).on_press(move |s: &mut State| {
                s.frag_menu = None;
                s.remove_fragment(i);
            }),
        );
    el().key("frag-menu-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.001))
        .on_press(|s: &mut State| s.frag_menu = None)
        .child(panel)
}

/// The Canciones tab: add, search, filters and the list.
fn songs_tab(s: &State, p: &Pal) -> El {
    let songs: Vec<El> = s
        .visible()
        .into_iter()
        .map(|i| {
            let song = &s.lib.songs[i];
            let selected = s.index == Some(i);
            let title = match song.name() {
                name if name.trim().is_empty() => "(sin nombre)".to_string(),
                name => name,
            };
            // dense row, mock style: "4:24 · 8 frag · 2016 Mix"
            let mut parts: Vec<String> = Vec::new();
            if let Some(secs) = song.secs {
                parts.push(minutes(secs));
            }
            if !song.fragments.is_empty() {
                parts.push(format!("{} frag", song.fragments.len()));
            }
            if let Some(folder) = song.folder() {
                parts.push(folder);
            } else {
                let date = library::date_label(song.added);
                if !date.is_empty() {
                    parts.push(date);
                }
            }
            let meta = parts.join(" · ");
            let mut top = row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    text(title.clone())
                        .font(type_::BODY)
                        .color(if selected { p.text } else { p.text.alpha(0.92) })
                        .truncate(),
                )
                .child(el().grow(1.0));
            if selected {
                top = top.child(badge("Activa", p.teal));
            }
            if let Some(f) = song.fragments.last() {
                top = top.child(badge(&format!("{:.0}s", f.b - f.a), p.teal));
            }
            el().key(format!("song-{i}"))
                .role("button")
                .label(title)
                .w_full()
                .px(8.0)
                .py(7.0)
                .radius(8.0)
                .fill(if selected {
                    p.accent.alpha(0.08)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(p.group)
                .on_secondary_press(move |s: &mut State, _, _| s.song_menu = Some(i))
                .child(
                    tick(
                        p,
                        format!("song-pick-{i}"),
                        s.song_sel.contains(&i),
                        "Seleccionar canción",
                    )
                    .on_press(move |s: &mut State| s.toggle_song_sel(i)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .on_press(move |s: &mut State| s.select(i))
                        .child(top)
                        .child(
                            text(meta)
                                .font(type_::MONO_CAPTION)
                                .color(p.muted)
                                .truncate(),
                        ),
                )
                .child(
                    icon(
                        p,
                        format!("song-more-{i}"),
                        "⋮",
                        "Más acciones de la canción",
                    )
                    .on_press(move |s: &mut State| s.song_menu = Some(i)),
                )
        })
        .collect();

    // two short rows: four chips do not fit on one line in a 280 px sidebar
    let filters = |pairs: &[Filter], s: &State| -> Vec<El> {
        pairs.iter().map(|f| chip(p, *f, s.filter == *f)).collect()
    };

    let search = text_input(&s.query, type_::BODY)
        .key("search")
        .label("Buscar canciones")
        .single_line()
        .w_full()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .fill(p.card)
        .placeholder("Buscar o filtrar…", p.muted)
        .on_edit(|s: &mut State| &mut s.query);

    let mut panel = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .child(
            row()
                .key("add")
                .role("button")
                .label("Añadir canciones…")
                .w_full()
                .px(12.0)
                .py(9.0)
                .gap(8.0)
                .items_center()
                .radius(9.0)
                .fill(p.card)
                .border(1.0, p.line)
                .hover_fill(p.group)
                .press_fill(p.group)
                .on_press_tx(|s: &mut State, tx: &mut Tx| crate::open_dialog(s, tx))
                .child(text("+").font(type_::BODY).color(p.muted))
                .child(text("Añadir canciones…").font(type_::BODY).color(p.text)),
        )
        .child(search)
        .child(row().w_full().gap(4.0).children(filters(&Filter::ALL, s)));
    if !s.song_sel.is_empty() {
        panel = panel.child(bulk_bar(
            p,
            "bulk-songs",
            format!("{} seleccionadas", s.song_sel.len()),
            vec![
                bulk_icon(p, "bulk-songs-clear", ICON_X, "Limpiar seleccion")
                    .on_press(|s: &mut State| s.song_sel.clear()),
                bulk_icon(
                    p,
                    "bulk-songs-remove",
                    ICON_TRASH,
                    "Quitar las canciones seleccionadas",
                )
                .on_press(|s: &mut State| s.bulk_remove_songs()),
            ],
        ));
    }
    panel.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(2.0)
            .scroll(ScrollSpec::default())
            .children(songs),
    )
}

/// The tracks area: overview, the lane rows of the current mode, and the transport.
fn tracks(s: &State, p: &Pal, dark: bool) -> El {
    let lanes: &[crate::Lane] = if s.multi { &s.lanes } else { &s.chans };
    let prefix = if s.multi { "lane" } else { "chan" };
    let mut rows = col().w_full().grow(1.0).min_h(0.0);
    if lanes.is_empty() {
        let note = if s.stems_loading {
            "Cargando stems…"
        } else {
            "Sin stems para esta canción"
        };
        rows = rows.child(
            col()
                .w_full()
                .h(120.0)
                .center()
                .gap(6.0)
                .child(text(note).font(type_::BODY).color(p.text))
                .child(
                    text("Separa los stems y vuelve a este modo.")
                        .font(type_::LABEL)
                        .color(p.muted),
                ),
        );
    }
    for (i, lane) in lanes.iter().enumerate() {
        if i > 0 {
            rows = rows.child(el().w_full().h(1.0).fill(p.line));
        }
        rows = rows.child(lane_row(s, p, dark, prefix, i, lane));
    }
    col()
        .key("tracks-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(overview(s, p, dark))
        .child(el().w_full().h(1.0).fill(p.line))
        .child(rows)
        .child(el().w_full().h(1.0).fill(p.line))
        .child(transport(s, p))
}

fn lane_color(name: &str) -> Color {
    match name {
        "Vocals" => c("#A78BFA"),
        "Drums" => c("#60A5FA"),
        "Bass" => c("#F472B6"),
        "Guitar" => c("#34D399"),
        "Piano" => c("#94A3B8"),
        "Other" => c("#FB923C"),
        "Izquierdo (L)" => c("#38BDF8"),
        "Derecho (R)" => c("#A78BFA"),
        "Central (C)" => c("#FBBF24"),
        "Graves (LFE)" => c("#FB7185"),
        "Izq. trasero (Ls)" => c("#34D399"),
        "Der. trasero (Rs)" => c("#FB923C"),
        _ => c("#FBBF24"),
    }
}

fn lane_status(lane: &crate::Lane) -> String {
    if lane.solo {
        "Solo".into()
    } else if lane.muted {
        "Silenciada".into()
    } else {
        format!("{}%", (lane.volume * 100.0).round() as i32)
    }
}

/// A channel or stem row: name, state, volume and M/S on the left, its wave on the right.
fn lane_row(
    s: &State,
    p: &Pal,
    dark: bool,
    prefix: &'static str,
    i: usize,
    lane: &crate::Lane,
) -> El {
    let color = lane_color(&lane.name);
    let status_color = if lane.solo {
        p.teal
    } else if lane.muted {
        p.subtle
    } else {
        p.muted
    };
    let track_w = 64.0;
    let level_w = track_w * lane.volume;
    let slider = el()
        .key(format!("{prefix}-volume-{i}"))
        .role("slider")
        .label(format!("Volumen de {}", lane.name))
        .w(track_w)
        .h(4.0)
        .radius(2.0)
        .fill(p.line)
        .cursor(Cursor::ResizeEw)
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            s.set_lane_volume(i, d.x / d.w.max(1.0));
        })
        .child(el().w(level_w).h(4.0).radius(2.0).fill(color.alpha(0.8)));
    let toggle = |key: String, glyph: &'static str, on: bool, mute: bool| {
        let name = if mute { "Silenciar" } else { "Solo" };
        el().key(key)
            .role("button")
            .label(name.to_string())
            .w(20.0)
            .h(18.0)
            .center()
            .radius(3.0)
            .fill(if on { p.accent } else { p.card })
            .border(1.0, if on { p.card } else { p.line })
            .on_press(move |s: &mut State| {
                if mute {
                    s.toggle_mute(i);
                } else {
                    s.toggle_solo(i);
                }
            })
            .child(
                text(glyph.to_string())
                    .font(type_::MONO_CAPTION)
                    .color(if on { Color::WHITE } else { p.muted }),
            )
    };
    row()
        .w_full()
        .grow(1.0)
        .min_h(56.0)
        .items_center()
        .child(
            col()
                .w(210.0)
                .min_w(210.0)
                .py(4.0)
                .px(10.0)
                .gap(5.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(dot(color).w(7.0).h(7.0))
                        .child(text(lane.name.clone()).font(type_::LABEL).color(p.text))
                        .child(el().grow(1.0))
                        .child(
                            text(lane_status(lane))
                                .font(type_::MONO_CAPTION)
                                .color(status_color),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(slider)
                        .child(el().grow(1.0))
                        .child(toggle(format!("{prefix}-mute-{i}"), "M", lane.muted, true))
                        .child(toggle(format!("{prefix}-solo-{i}"), "S", lane.solo, false)),
                ),
        )
        .child(lane_wave(s, p, dark, prefix, i, lane))
}

fn lane_wave(
    s: &State,
    p: &Pal,
    dark: bool,
    prefix: &'static str,
    i: usize,
    lane: &crate::Lane,
) -> El {
    let bands: Vec<(f64, f64, Color)> = s
        .song()
        .map(|song| {
            song.fragments
                .iter()
                .enumerate()
                .map(|(n, f)| (f.a, f.b, tok::accent(n + 1, dark)))
                .collect()
        })
        .unwrap_or_default();
    let clip = &lane.clip;
    let tint = lane_color(&lane.name);
    let mut wave = el()
        .key(format!("{prefix}-wave-{i}"))
        .role("group")
        .label(format!("Forma de onda de {}", lane.name))
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .on_layout_tx(|s: &mut State, r: [f32; 4], _tx: &mut Tx| s.wave_w = r[2])
        .on_wheel(wave_wheel)
        .pointer_buttons([PointerButton::Middle])
        .on_drag(ab_drag)
        .child(
            canvas_with(wave_shape(
                s,
                p,
                WaveArgs {
                    bands,
                    samples: clip.samples.clone(),
                    frames: clip.frames(),
                    gain: clip.gain,
                    rate: clip.sample_rate as f64,
                    channels: clip.channels,
                    pick: lane.pick,
                    tint: tint.alpha(0.8),
                },
            ))
            .w_full()
            .h_full(),
        );
    // A/B and the cursor stay grabbable on the first lane, over the same time axis.
    let (start, span) = s.view_range();
    if i == 0 && s.wave_w > 0.0 && span > 0.0 {
        let w = s.wave_w.max(1.0);
        let span_min = span.max(1e-9);
        let grab = |key: String, at: f64, edge_b: bool, label: &str| {
            let x = ((at - start) / span_min) as f32 * w;
            el().key(key)
                .role("slider")
                .label(label.to_string())
                .absolute(x - 7.0, 0.0)
                .w(14.0)
                .h_full()
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
                    if s.playing {
                        return;
                    }
                    let (_, span) = s.view_range();
                    let w = s.wave_w.max(1.0) as f64;
                    match d.phase {
                        Phase::Down => s.drag_from = if edge_b { s.b } else { s.a },
                        Phase::Move => {
                            if let Some(from) = s.drag_from {
                                let p = from + d.dx as f64 / w * span;
                                move_selection_edge(s, edge_b, p);
                            }
                        }
                        Phase::Up => {
                            s.drag_from = None;
                            s.sync_engine();
                        }
                    }
                })
        };
        let head_x = ((s.playhead - start) / span_min) as f32 * w;
        wave = wave.child(
            el().key("playhead-handle")
                .role("slider")
                .label("Mover el cursor de reproducción")
                .absolute(head_x - 7.0, 0.0)
                .w(14.0)
                .h(48.0)
                .cursor(Cursor::ResizeEw)
                .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
                    let (_, span) = s.view_range();
                    let w = s.wave_w.max(1.0) as f64;
                    match d.phase {
                        Phase::Down => s.drag_from = Some(s.playhead),
                        Phase::Move => {
                            if let Some(from) = s.drag_from {
                                s.seek(from + d.dx as f64 / w * span);
                            }
                        }
                        Phase::Up => s.drag_from = None,
                    }
                }),
        );
        if let (Some(a), Some(b)) = (s.a, s.b) {
            wave = wave.child(grab("handle-a".into(), a, false, "Mover el inicio A"));
            wave = wave.child(grab("handle-b".into(), b, true, "Mover el final B"));
        }
    }
    wave
}

/// The overview: channel layout on the left, the whole song with its fragments and zoom.
fn overview(s: &State, p: &Pal, dark: bool) -> El {
    let d = s.duration();
    let (start, span) = s.view_range();
    let peers = s.clip.as_ref().map(|c| c.peaks.clone()).unwrap_or_default();
    let frags: Vec<(f64, f64, Color, String)> = s
        .song()
        .map(|song| {
            song.fragments
                .iter()
                .enumerate()
                .map(|(i, f)| (f.a, f.b, tok::accent(i + 1, dark), f.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    let accent = p.accent;
    let wave = p.subtle;
    let buckets = peers.len().max(1) as f64;
    let head_t = s.playhead;

    let mut gutter = col()
        .w(180.0)
        .min_w(180.0)
        .py(1.0)
        .gap(6.0)
        .child(text("CANALES · AUDIO").font(type_::SECTION).color(p.muted));
    if s.multi {
        gutter = gutter.child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text("Limpiar S/M")
                        .font(type_::MONO_CAPTION)
                        .color(p.subtle),
                )
                .child(
                    el().key("clear-lane")
                        .role("button")
                        .label("Quitar mute y solo de todos los carriles")
                        .px(7.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(p.card)
                        .border(1.0, p.line)
                        .hover_fill(p.group)
                        .on_press(|s: &mut State| s.clear_lane_mix())
                        .child(text("Limpiar").font(type_::LABEL).color(p.text)),
                ),
        );
    } else {
        let has_51 = s.clip.as_ref().is_some_and(|c| c.source_channels > 2);
        let stereo = seg(p, "layout-stereo", "Stereo", !s.layout_51, true)
            .on_press(|s: &mut State| s.set_layout_51(false));
        let mut surround = seg(p, "layout-51", "5.1", s.layout_51, has_51);
        if has_51 {
            surround = surround.on_press(|s: &mut State| s.set_layout_51(true));
        }
        gutter = gutter.child(
            row()
                .padding(2.0)
                .gap(2.0)
                .radius(6.0)
                .fill(p.group)
                .border(1.0, p.line)
                .child(stereo)
                .child(surround),
        );
    }

    let legend: Vec<El> = frags
        .iter()
        .take(6)
        .map(|(_, _, color, name)| {
            row()
                .gap(4.0)
                .items_center()
                .child(dot(*color).w(6.0).h(6.0))
                .child(text(name.clone()).font(type_::MONO_CAPTION).color(p.muted))
        })
        .collect();
    let mut legend_row = row().gap(10.0).items_center().children(legend);
    if frags.is_empty() {
        legend_row = legend_row.child(
            text("Marca A-B para guardar un fragmento")
                .font(type_::MONO_CAPTION)
                .color(p.subtle),
        );
    }

    let zoom = row()
        .padding(2.0)
        .gap(2.0)
        .items_center()
        .radius(6.0)
        .fill(p.deep)
        .border(1.0, Color::WHITE.alpha(0.05))
        .child(
            mini(p, "zoom-out", "−", "Alejar la onda").on_press(|s: &mut State| {
                let (start, span) = s.view_range();
                s.zoom_at(1.0 / 1.6, start + span * 0.5);
            }),
        )
        .child(
            el().key("zoom")
                .role("button")
                .label("Volver a la canción entera")
                .px(4.0)
                .py(2.0)
                .radius(3.0)
                .hover_fill(p.card)
                .on_press(|s: &mut State| s.reset_view())
                .child(
                    text(format!("{:.1}×", s.zoom))
                        .font(type_::MONO_CAPTION)
                        .color(p.text),
                ),
        )
        .child(
            mini(p, "zoom-in", "+", "Acercar la onda").on_press(|s: &mut State| {
                let (start, span) = s.view_range();
                s.zoom_at(1.6, start + span * 0.5);
            }),
        );

    let mut nav = el()
        .w_full()
        .h(20.0)
        .radius(5.0)
        .clip_rounded(5.0)
        .fill(p.deep)
        .border(1.0, Color::WHITE.alpha(0.05));
    if d > 0.0 {
        let frag_bands: Vec<(f64, f64, Color)> =
            frags.iter().map(|(a, b, c, _)| (*a, *b, *c)).collect();
        nav = nav
            .key("wave-nav")
            .role("slider")
            .label("Vista de la onda: arrastra para moverte")
            .on_drag(|s: &mut State, dr: &mut Drag, _tx: &mut Tx| {
                let d = s.duration();
                if d <= 0.0 || dr.w <= 0.0 {
                    return;
                }
                let (start, span) = s.view_range();
                let at = (dr.x.clamp(0.0, dr.w) as f64 / dr.w as f64) * d;
                match dr.phase {
                    Phase::Down => {
                        let inside = at >= start && at <= start + span;
                        let off = if inside { at - start } else { span * 0.5 };
                        s.nav_off = Some(off);
                        s.goto_view(at, off);
                    }
                    Phase::Move => {
                        if let Some(off) = s.nav_off {
                            s.goto_view(at, off);
                        }
                    }
                    Phase::Up => s.nav_off = None,
                }
            })
            .child(
                canvas_with(move |size: [f32; 2], _scale: f32| {
                    let (w, h) = (size[0], size[1]);
                    let mut shape = Shape::new();
                    if w <= 0.0 || h <= 0.0 || d <= 0.0 {
                        return shape;
                    }
                    let mid = h * 0.5;
                    let cols = w.round().max(1.0) as usize;
                    for col in 0..cols {
                        let peak = peers
                            .get((col as f64 / cols as f64 * buckets) as usize)
                            .copied()
                            .unwrap_or(0.0);
                        let half = (peak * (mid - 2.0)).max(0.5);
                        let x = col as f32 + 0.5;
                        shape =
                            shape.line([x, mid - half], [x, mid + half], 1.0, LineCap::Butt, wave);
                    }
                    for (fa, fb, color) in &frag_bands {
                        let x0 = (*fa / d) as f32 * w;
                        let x1 = (*fb / d) as f32 * w;
                        shape = shape.fill(
                            vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]],
                            color.alpha(0.35),
                        );
                    }
                    let x0 = (start / d) as f32 * w;
                    let x1 = ((start + span) / d) as f32 * w;
                    shape = shape.rounded_rect(
                        [x0, 0.0, (x1 - x0).max(2.0), h],
                        3.0,
                        accent.alpha(0.18),
                    );
                    shape = shape.line([x0, 0.0], [x0, h], 1.5, LineCap::Butt, accent);
                    shape = shape.line([x1, 0.0], [x1, h], 1.5, LineCap::Butt, accent.alpha(0.7));
                    let xh = (head_t / d) as f32 * w;
                    shape.line(
                        [xh, 0.0],
                        [xh, h],
                        1.0,
                        LineCap::Butt,
                        Color::WHITE.alpha(0.7),
                    )
                })
                .w_full()
                .h_full(),
            );
    }

    let ruler = row()
        .w_full()
        .gap(0.0)
        .items_center()
        .child(
            text(timecode(start))
                .font(type_::MONO_CAPTION)
                .color(p.subtle),
        )
        .child(el().grow(1.0))
        .child(
            text(timecode(start + span * 0.5))
                .font(type_::MONO_CAPTION)
                .color(p.subtle),
        )
        .child(el().grow(1.0))
        .child(
            text(timecode(start + span))
                .font(type_::MONO_CAPTION)
                .color(p.subtle),
        );

    row()
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(10.0)
        .items_start()
        .child(gutter)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .items_center()
                        .child(legend_row)
                        .child(el().grow(1.0))
                        .child(zoom),
                )
                .child(nav)
                .child(ruler),
        )
}

fn main_col(s: &State, p: &Pal, dark: bool) -> El {
    let mut root = col().h_full().grow(1.0).min_w(0.0).padding(12.0).gap(10.0);
    if s.clip.is_none() {
        root = root.child(empty(s, p, dark));
        if !s.status.is_empty() {
            root = root.child(text(s.status.clone()).font(type_::LABEL).color(p.muted));
        }
        return root;
    }
    root = root
        .child(header(s, p, dark))
        .child(tracks(s, p, dark))
        .child(practice(s, p));
    if !s.status.is_empty() {
        root = root.child(text(s.status.clone()).font(type_::LABEL).color(p.muted));
    }
    root
}

fn empty(s: &State, p: &Pal, dark: bool) -> El {
    let _ = (s, dark);
    col()
        .w_full()
        .grow(1.0)
        .center()
        .gap(12.0)
        .child(
            text("Todavía no hay canciones")
                .font(type_::TITLE)
                .color(p.text),
        )
        .child(
            text("Añade un mp3, flac o wav, o arrástralo aquí, para practicar por fragmentos.")
                .font(type_::BODY)
                .color(p.muted),
        )
        .child(
            primary(p, "add-empty", "Añadir canciones…")
                .on_press_tx(|s: &mut State, tx: &mut Tx| crate::open_dialog(s, tx)),
        )
}

fn timecode(secs: f64) -> String {
    let secs = secs.max(0.0);
    let m = (secs / 60.0).floor() as u64;
    let s = secs - m as f64 * 60.0;
    format!("{m}:{s:04.1}")
}

/// The short "4:24" the song list shows next to the fragment count.
fn minutes(secs: f64) -> String {
    let m = (secs / 60.0).floor() as u64;
    let s = (secs - m as f64 * 60.0).round() as u64;
    if s >= 60 {
        format!("{}:00", m + 1)
    } else {
        format!("{m}:{s:02}")
    }
}

fn mode_switch(s: &State, p: &Pal) -> El {
    let segment = |key: &'static str, on: bool, label: &'static str, count: usize| {
        let multi = key == "mode-multi";
        let mut button = row()
            .key(key)
            .role("button")
            .label(format!("Reproducir en modo {label}"))
            .px(9.0)
            .py(4.0)
            .gap(5.0)
            .items_center()
            .radius(6.0)
            .fill(if on { p.card } else { p.group })
            .hover_fill(p.card)
            .on_press(move |s: &mut State| s.set_multi(multi))
            .child(
                text(label)
                    .font(type_::LABEL)
                    .color(if on { p.text } else { p.muted }),
            );
        if multi && count > 0 {
            button = button.child(
                el().px(5.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(p.accent.alpha(0.2))
                    .child(
                        text(count.to_string())
                            .font(type_::MONO_CAPTION)
                            .color(p.accent),
                    ),
            );
        }
        button
    };
    row()
        .key("mode-switch")
        .role("group")
        .label("Modo de reproducción")
        .padding(2.0)
        .gap(2.0)
        .items_center()
        .radius(8.0)
        .fill(p.group)
        .border(1.0, p.line)
        .child(segment("mode-normal", !s.multi, "Normal", 0))
        .child(segment("mode-multi", s.multi, "Multitrack", s.stem_count))
}

fn header(s: &State, p: &Pal, dark: bool) -> El {
    let _ = dark;
    let title = s
        .song()
        .map_or_else(|| "Sin canción".to_string(), |song| song.name());
    let folder = s.song().and_then(|song| song.folder());
    let mut head = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(dot(p.teal).w(8.0).h(8.0))
        .child(text(title).font(type_::TITLE).color(p.text));
    if let Some(folder) = folder {
        head = head.child(
            el().px(7.0)
                .py(2.0)
                .radius(5.0)
                .fill(Color::WHITE.alpha(0.05))
                .border(1.0, Color::WHITE.alpha(0.05))
                .child(text(folder).font(type_::MONO_CAPTION).color(p.subtle)),
        );
    }
    head = head.child(el().grow(1.0));
    if let (Some(a), Some(b)) = (s.a, s.b) {
        let badge_color = if s.looping { p.accent } else { p.muted };
        head = head.child(
            row()
                .px(8.0)
                .py(3.0)
                .gap(5.0)
                .items_center()
                .radius(6.0)
                .fill(badge_color.alpha(0.12))
                .border(1.0, badge_color.alpha(0.35))
                .child(line_icon(badge_color, ICON_REPEAT))
                .child(
                    text(format!("Bucle: {}–{}", timecode(a), timecode(b)))
                        .font(type_::MONO_CAPTION)
                        .color(if s.looping { p.text } else { p.muted }),
                ),
        );
    }
    head = head.child(mode_switch(s, p)).child(
        el().key("separate-stems")
            .role("button")
            .label("Separar stems…")
            .px(10.0)
            .py(5.0)
            .radius(7.0)
            .fill(p.panel)
            .border(1.0, p.line)
            .hover_fill(p.card)
            .on_press(|s: &mut State| s.stems.open())
            .child(text("Separar stems…").font(type_::LABEL).color(p.text)),
    );
    head
}

fn wave_wheel(s: &mut State, e: WheelEvent, _tx: &mut Tx) -> bool {
    if s.clip.is_none() {
        return false;
    }
    let w = s.wave_w.max(1.0) as f64;
    let (start, span) = s.view_range();
    // Ctrl/Cmd+wheel zooms around the pointer, the way browsers and editors do
    if e.mods.ctrl || e.mods.cmd {
        let at = start + (e.x.clamp(0.0, w as f32) as f64 / w) * span;
        s.zoom_at((e.dy as f64 * 0.004).exp(), at);
        return true;
    }
    // the wheel scrolls the song; a vertical wheel reads like a sideways one
    s.pan((e.dx + e.dy) as f64 / w * span);
    true
}

/// Moves one end of the selection, keeping the 20 ms gap the overlap checks assume.
fn move_selection_edge(s: &mut State, edge_b: bool, t: f64) {
    if edge_b {
        if let Some(a) = s.a {
            s.b = Some(t.max(a + 0.02));
        }
    } else if let Some(b) = s.b {
        s.a = Some(t.clamp(0.0, (b - 0.02).max(0.0)));
    }
}

fn ab_drag(s: &mut State, d: &mut Drag, tx: &mut Tx) {
    let (start, span) = s.view_range();
    let width = d.w.max(1.0);
    if s.duration() <= 0.0 || span <= 0.0 {
        return;
    }
    // the middle button drags the song under a fixed view, like a map
    if tx.button() == PointerButton::Middle {
        match d.phase {
            Phase::Down => s.panning = true,
            // dragging right pulls the song right, so the view starts earlier
            Phase::Move => s.pan(-(d.dx as f64 / width as f64) * span * 0.4),
            Phase::Up => s.panning = false,
        }
        return;
    }
    let at = |x: f32| start + (x.clamp(0.0, width) as f64 / width as f64) * span;
    let tol = span * 8.0 / width as f64;
    match d.phase {
        // the selection can be drawn while the song plays; letting go keeps playing
        Phase::Down => {
            let p = at(d.x);
            // near an edge of the selection: move that edge, do not start a new one
            let edge = match (s.a, s.b) {
                (Some(a), Some(b)) if (p - a).abs() <= tol && (p - a).abs() <= (p - b).abs() => {
                    Some(false)
                }
                (Some(_), Some(b)) if (p - b).abs() <= tol => Some(true),
                _ => None,
            };
            s.drag_edge = edge;
            if edge.is_some() {
                s.drag_from = None;
            } else {
                s.drag_from = Some(p);
                s.a = Some(p);
                s.b = Some(p);
            }
        }
        Phase::Move => {
            let p = at(d.x);
            match s.drag_edge {
                Some(edge_b) => move_selection_edge(s, edge_b, p),
                None => {
                    let from = s.drag_from.unwrap_or(p);
                    s.a = Some(from.min(p));
                    s.b = Some(from.max(p));
                }
            }
        }
        Phase::Up => {
            let grabbed = s.drag_edge.take().is_some();
            s.drag_from = None;
            if grabbed {
                s.sync_engine();
                return;
            }
            let (Some(a), Some(b)) = (s.a, s.b) else {
                return;
            };
            if b - a < 0.15 {
                // a click, not a drag: drop the degenerate selection and jump there,
                // even mid-playback, like any player's scrub bar
                s.a = None;
                s.b = None;
                s.seek(a);
            }
            s.sync_engine();
        }
    }
}

/// What a waveform is drawn from: bands, raw samples and how to read them.
struct WaveArgs {
    bands: Vec<(f64, f64, Color)>,
    samples: Arc<Vec<f32>>,
    frames: usize,
    gain: f32,
    rate: f64,
    channels: usize,
    pick: Option<usize>,
    tint: Color,
}

/// The wave itself, at any height: fragment bands, peaks, the A-B band and the playhead.
fn wave_shape(s: &State, p: &Pal, args: WaveArgs) -> impl Fn([f32; 2], f32) -> Shape + 'static {
    let WaveArgs {
        bands,
        samples,
        frames,
        gain,
        rate,
        channels,
        pick,
        tint,
    } = args;
    let (start, span) = s.view_range();
    let (a, b) = (s.a, s.b);
    let head = s.playhead;
    let wave = tint;
    let accent = p.accent;
    let span_min = span.max(1e-9);
    let ch = channels.max(1);
    move |size: [f32; 2], _scale: f32| {
        let (w, h) = (size[0], size[1]);
        let mut shape = Shape::new();
        if w <= 0.0 || h <= 0.0 || span <= 0.0 {
            return shape;
        }
        let x_of = |t: f64| (((t - start) / span_min) as f32 * w).clamp(0.0, w);
        let mid = h * 0.5;
        shape = shape.line([0.0, mid], [w, mid], 0.5, LineCap::Butt, wave.alpha(0.3));

        for (fa, fb, color) in &bands {
            let (x0, x1) = (x_of(*fa), x_of(*fb));
            if x1 - x0 < 1.0 {
                continue;
            }
            shape = shape.fill(
                vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]],
                color.alpha(0.18),
            );
            shape = shape.line([x0, 0.0], [x0, h], 1.5, LineCap::Butt, color.alpha(0.45));
            shape = shape.rounded_rect([x0, h - 3.0, x1 - x0, 3.0], 1.5, color.alpha(0.9));
        }

        // read the samples, not a fixed peak table: zooming in keeps the detail
        if frames > 0 && !samples.is_empty() {
            let cols = w.round().max(1.0) as usize;
            for col in 0..cols {
                let t0 = start + span * col as f64 / cols as f64;
                let t1 = start + span * (col + 1) as f64 / cols as f64;
                let f0 = ((t0.max(0.0) * rate) as usize).min(frames - 1);
                let f1 = (((t1.max(0.0) * rate) as usize).max(f0 + 1)).min(frames);
                let step = ((f1 - f0) / 32).max(1);
                let mut peak = 0.0f32;
                let mut i = f0;
                while i < f1 {
                    let base = i * ch;
                    let value = match pick {
                        Some(channel) => samples.get(base + channel).copied().unwrap_or(0.0).abs(),
                        None if ch == 1 => samples.get(base).copied().unwrap_or(0.0).abs(),
                        None => samples
                            .get(base)
                            .copied()
                            .unwrap_or(0.0)
                            .abs()
                            .max(samples.get(base + 1).copied().unwrap_or(0.0).abs()),
                    };
                    peak = peak.max(value);
                    i += step;
                }
                let half = ((peak * gain).min(1.0) * (mid - 2.0)).max(0.5);
                let x = col as f32 + 0.5;
                shape = shape.line([x, mid - half], [x, mid + half], 1.0, LineCap::Butt, wave);
            }
        }

        // A-B: a visible band, two solid edges, and a handle at each end
        if let (Some(a), Some(b)) = (a, b) {
            let (x0, x1) = (x_of(a), x_of(b));
            if x1 > x0 {
                shape = shape.fill(
                    vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]],
                    accent.alpha(0.30),
                );
                shape = shape.rounded_rect([x0 - 3.0, 0.0, 6.0, 16.0], 3.0, accent);
                shape = shape.rounded_rect([x1 - 3.0, h - 16.0, 6.0, 16.0], 3.0, accent);
                shape = shape.line([x0, 0.0], [x0, h], 2.0, LineCap::Butt, accent);
                shape = shape.line([x1, 0.0], [x1, h], 2.0, LineCap::Butt, accent);
            }
        }
        let x = x_of(head);
        shape = shape.rounded_rect([x - 4.0, 0.0, 8.0, 8.0], 4.0, Color::WHITE);
        shape.line([x, 0.0], [x, h], 2.0, LineCap::Butt, Color::WHITE)
    }
}

fn mini(p: &Pal, key: &str, glyph: &str, name: &str) -> El {
    el().key(key.to_string())
        .role("button")
        .label(name.to_string())
        .w(18.0)
        .h(18.0)
        .center()
        .radius(3.0)
        .hover_fill(p.card)
        .child(
            text(glyph.to_string())
                .font(type_::MONO_CAPTION)
                .color(p.muted),
        )
}

fn ab(p: &Pal, key: &str, label: &'static str, name: &str) -> El {
    el().key(key.to_string())
        .role("button")
        .label(name.to_string())
        .w(26.0)
        .h(24.0)
        .center()
        .radius(5.0)
        .fill(p.card)
        .border(1.0, Color::WHITE.alpha(0.05))
        .hover_fill(p.accent.alpha(0.2))
        .on_press(move |s: &mut State| {
            if label == "A" {
                s.mark_a();
            } else {
                s.mark_b();
            }
        })
        .child(
            text(label.to_string())
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        )
}

fn transport(s: &State, p: &Pal) -> El {
    let play_label = if s.playing { "Pausa" } else { "Reproducir" };
    let glyph = if s.playing { "❚❚" } else { "▶" };
    // every control is a direct child: nested rows get laid out at the wrong y here
    let center = vec![
        outlined(p, "home", "⏮").on_press(|s: &mut State| {
            let from = s.region().map_or(0.0, |r| r.0);
            s.seek(from);
        }),
        outlined(p, "skip-back", "-5s").on_press(|s: &mut State| s.skip(-5.0)),
        primary(p, "play", &format!("{glyph}  {play_label}"))
            .on_press(|s: &mut State| s.play_pause()),
        outlined(p, "skip-fwd", "+5s").on_press(|s: &mut State| s.skip(5.0)),
    ];
    let tool = |key: &'static str, label: &'static str, glyph: &'static str, color: Color| {
        el().key(key)
            .role("button")
            .label(label)
            .w(26.0)
            .h(26.0)
            .center()
            .radius(6.0)
            .fill(p.card)
            .border(1.0, p.line)
            .hover_fill(p.group)
            .child(text(glyph).font(type_::LABEL).color(color))
    };
    let cut_key = tool("cut", "Cortar el fragmento en el cursor", "✂", p.text);
    let cut_key = if s.fragment_at_cursor().is_some() {
        cut_key.on_press(|s: &mut State| s.cut_at_cursor())
    } else {
        cut_key.disabled(true)
    };
    let loop_key = el()
        .key("loop")
        .role("button")
        .label("Bucle A-B")
        .w(26.0)
        .h(26.0)
        .center()
        .radius(6.0)
        .fill(if s.looping {
            p.accent.alpha(0.20)
        } else {
            p.card
        })
        .border(
            1.0,
            if s.looping {
                p.accent.alpha(0.55)
            } else {
                p.line
            },
        )
        .hover_fill(p.group)
        .on_press(|s: &mut State| s.toggle_loop())
        .child(line_icon(
            if s.looping {
                p.accent
            } else {
                p.muted.alpha(0.6)
            },
            ICON_REPEAT,
        ));
    let right = vec![
        ab(p, "set-a", "A", "Marcar el punto A en el cursor"),
        ab(p, "set-b", "B", "Marcar el punto B en el cursor"),
        cut_key,
        loop_key,
    ];
    let mut mid = group(p, center);
    if s.wave_w >= 760.0 {
        mid = mid.child(keycap(p, &s.settings.binding("play")));
    }
    row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .items_center()
        .child(
            row()
                .px(8.0)
                .py(4.0)
                .gap(5.0)
                .radius(6.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(
                    text(timecode(s.playhead))
                        .font(type_::MONO_CAPTION)
                        .color(p.text),
                )
                .child(text("/").font(type_::MONO_CAPTION).color(p.subtle))
                .child(
                    text(timecode(s.duration()))
                        .font(type_::MONO_CAPTION)
                        .color(p.muted),
                ),
        )
        .child(el().grow(1.0))
        .child(mid)
        .child(el().grow(1.0))
        .child(group(p, right))
}

fn practice(s: &State, p: &Pal) -> El {
    let presets = [0.25f32, 0.5, 0.75, 0.9, 1.0, 1.25];
    let chips: Vec<El> = presets
        .iter()
        .map(|value| {
            let value = *value;
            let on = (s.speed - value).abs() < 0.005;
            el().key(format!("preset-{}", (value * 100.0).round() as u32))
                .role("button")
                .label(format!("{value:.2}×"))
                .px(9.0)
                .py(4.0)
                .radius(4.0)
                .fill(if on { p.accent } else { Color::TRANSPARENT })
                .hover_fill(p.card)
                .on_press(move |s: &mut State| s.set_speed(value))
                .child(
                    text(format!("{value:.2}×"))
                        .font(type_::MONO_CAPTION)
                        .color(if on { Color::WHITE } else { p.muted }),
                )
        })
        .collect();
    let metro = el()
        .key("metro")
        .role("button")
        .label("Metrónomo")
        .w(26.0)
        .h(26.0)
        .center()
        .radius(6.0)
        .fill(if s.metro_on {
            p.accent.alpha(0.20)
        } else {
            p.card
        })
        .border(
            1.0,
            if s.metro_on {
                p.accent.alpha(0.55)
            } else {
                p.line
            },
        )
        .hover_fill(p.group)
        .on_press(|s: &mut State| s.toggle_metro())
        .child(line_icon(
            if s.metro_on { p.accent } else { p.muted },
            ICON_METRONOME,
        ));
    let beats = el()
        .key("beats")
        .role("button")
        .label("Compás")
        .px(10.0)
        .py(5.0)
        .radius(7.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .on_press(|s: &mut State| s.cycle_beat())
        .child(
            text(format!("{}/4", s.beat))
                .font(type_::BODY)
                .color(p.text),
        );
    let pulse: Vec<El> = (1..=s.beat as usize)
        .map(|n| {
            dot(if n == 1 {
                p.accent
            } else {
                p.muted.alpha(0.35)
            })
            .w(7.0)
            .h(7.0)
        })
        .collect();

    let mut row_body = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(metro)
        .child(group(
            p,
            vec![
                flat(p, "bpm-down", "−").on_press(|s: &mut State| s.set_bpm(s.bpm - 4.0)),
                flat(p, "bpm", &format!("{:.0} BPM", s.bpm))
                    .on_press(|s: &mut State| s.set_bpm(120.0)),
                flat(p, "bpm-up", "+").on_press(|s: &mut State| s.set_bpm(s.bpm + 4.0)),
            ],
        ))
        .child(beats)
        .child(group(
            p,
            vec![
                flat(p, "gap-down", "−").on_press(|s: &mut State| s.set_gap(s.gap - 0.5)),
                flat(p, "gap", &format!("{} s", s.gap)).on_press(|s: &mut State| s.set_gap(0.0)),
                flat(p, "gap-up", "+").on_press(|s: &mut State| s.set_gap(s.gap + 0.5)),
            ],
        ))
        .child(row().gap(5.0).items_center().children(pulse));
    if let Some(bpm) = s.detected_bpm {
        let meter_on = s.detected_beats.map_or(true, |beats| s.beat == beats);
        let on = (s.bpm - bpm).abs() < 0.5 && meter_on;
        let label = match s.detected_beats {
            Some(beats) => format!("Auto · {bpm:.0} · {beats}/4"),
            None => format!("Auto · {bpm:.0}"),
        };
        row_body = row_body.child(
            tag_chip(p, "bpm-auto", &label, on).on_press(|s: &mut State| s.apply_detected_tempo()),
        );
    }
    row_body = row_body
        .child(el().grow(1.0))
        .child(text("VELOCIDAD").font(type_::SECTION).color(p.muted))
        .child(group(p, chips))
        .child(group(
            p,
            vec![
                flat(p, "slower", "−").on_press(|s: &mut State| s.set_speed(s.speed - 0.05)),
                flat(p, "speed", &format!("{:.2}×", s.speed))
                    .on_press(|s: &mut State| s.set_speed(1.0)),
                flat(p, "faster", "+").on_press(|s: &mut State| s.set_speed(s.speed + 0.05)),
            ],
        ))
        .child(
            el().key("speed-reset")
                .role("button")
                .label("Volver a 1.00×")
                .px(4.0)
                .py(2.0)
                .radius(4.0)
                .hover_fill(p.card)
                .on_press(|s: &mut State| s.set_speed(1.0))
                .child(text("↺").font(type_::BODY).color(p.muted)),
        )
        .child(stems_button(s, p));
    row()
        .w_full()
        .px(10.0)
        .py(9.0)
        .radius(10.0)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(row_body)
}

/// The way into phase 2: the install dialog, or the separation picker once ready.
fn stems_button(s: &State, p: &Pal) -> El {
    let ready = s.stems.installed();
    el().key("stems")
        .role("button")
        .label("Stems")
        .px(10.0)
        .py(5.0)
        .gap(7.0)
        .items_center()
        .radius(7.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .on_press(|s: &mut State| {
            s.show_settings = false;
            s.stems.open();
        })
        .child(dot(if ready { p.teal } else { p.muted.alpha(0.6) }))
        .child(text("Stems").font(type_::LABEL).color(p.text))
}

fn icon(p: &Pal, key: impl Into<String>, glyph: &str, name: &str) -> El {
    el().key(key)
        .role("button")
        .label(name)
        .w(26.0)
        .h(26.0)
        .center()
        .radius(6.0)
        .hover_fill(p.line)
        .press_fill(p.line)
        .child(text(glyph).font(type_::BODY).color(p.muted))
}

/// A stroked 24×24 line icon, as in the mock's SVGs.
fn line_icon(color: Color, d: &'static str) -> El {
    canvas_with(move |_: [f32; 2], _: f32| {
        Shape::new()
            .stroke_svg(d, 1.8, LineCap::Round, color)
            .view_box(24.0, 24.0)
    })
    .w(14.0)
    .h(14.0)
}

/// A bare icon button for list actions (clear, delete, merge).
fn bulk_icon(p: &Pal, key: impl Into<String>, d: &'static str, name: &str) -> El {
    el().key(key)
        .role("button")
        .label(name)
        .w(24.0)
        .h(22.0)
        .center()
        .radius(5.0)
        .hover_fill(p.line)
        .press_fill(p.line)
        .child(line_icon(p.text, d))
}

fn tick(p: &Pal, key: impl Into<String>, on: bool, name: &str) -> El {
    el().key(key)
        .role("checkbox")
        .label(name)
        .checked(on)
        .w(20.0)
        .h(20.0)
        .center()
        .radius(5.0)
        .fill(if on { p.accent } else { Color::TRANSPARENT })
        .border(1.0, if on { p.accent } else { p.line })
        .hover_fill(p.group)
        .press_fill(p.group)
        .child(
            text(if on { "✓" } else { "" })
                .font(type_::LABEL)
                .color(Color::WHITE),
        )
}

fn settings_panel(s: &State, p: &Pal) -> El {
    let rows: Vec<El> = settings::ACTIONS
        .iter()
        .map(|(id, label, _)| {
            let action = *id;
            let capturing = s.capturing.as_deref() == Some(action);
            let shown = if capturing {
                "Pulsa una tecla…".to_string()
            } else {
                s.settings.binding(action)
            };
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(text(*label).font(type_::LABEL).color(p.text).grow(1.0))
                .child(
                    el().key(format!("bind-{action}"))
                        .role("button")
                        .label(shown.clone())
                        .px(10.0)
                        .py(5.0)
                        .radius(7.0)
                        .fill(if capturing { p.accent } else { p.group })
                        .border(1.0, if capturing { p.accent } else { p.line })
                        .hover_fill(p.line)
                        .on_press(move |s: &mut State| {
                            s.capturing = Some(action.to_string());
                        })
                        .child(text(shown).font(type_::MONO_CAPTION).color(if capturing {
                            Color::WHITE
                        } else {
                            p.text
                        })),
                )
        })
        .collect();

    el()
        .key("settings-overlay")
        .role("dialog")
        .label("Atajos de teclado")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w(430.0)
                .padding(18.0)
                .gap(10.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(text("Atajos").font(type_::TITLE).color(p.text))
                .child(
                    text("Pulsa un atajo y luego la tecla nueva. Esc cancela. Los atajos no actúan mientras escribes en un campo de texto.")
                        .font(type_::MONO_CAPTION)
                        .color(p.muted),
                )
                .children(rows)
                .child(el().h(2.0))
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .items_center()
                        .child(el().grow(1.0))
                        .child(
                            outlined(p, "bind-reset", "Restablecer")
                                .on_press(|s: &mut State| s.settings.reset()),
                        )
                        .child(
                            primary(p, "settings-close", "Cerrar").on_press(|s: &mut State| {
                                s.show_settings = false;
                                s.capturing = None;
                            }),
                        ),
                ),
        )
}

fn badge(label: &str, color: Color) -> El {
    el().px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(color.alpha(0.14))
        .border(1.0, color.alpha(0.35))
        .child(text(label.to_string()).font(type_::SECTION).color(color))
}

fn progress_bar(p: &Pal, frac: f32, h: f32) -> El {
    let frac = frac.clamp(0.0, 1.0);
    let mut bar = row()
        .w_full()
        .h(h)
        .radius(h * 0.5)
        .fill(p.deep)
        .clip_rounded(h * 0.5);
    if frac > 0.0 {
        bar = bar.child(el().w_frac(frac).h(h).fill(p.accent));
    }
    bar
}

fn spec_row(p: &Pal, label: &str, value: String, color: Color) -> El {
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(text(label).font(type_::LABEL).color(p.muted))
        .child(el().grow(1.0))
        .child(
            text(value)
                .font(type_::MONO_CAPTION)
                .color(color)
                .truncate(),
        )
}

fn install_stage(s: &State) -> usize {
    if s.stems.installed() {
        4
    } else if s.stems.busy {
        match s.stems.step {
            0 | 1 => 0,
            2 => 1,
            3 => 2,
            _ => 3,
        }
    } else {
        0
    }
}

fn install_step(s: &State, p: &Pal, i: usize, title: &str, sub: &str) -> El {
    let stage = install_stage(s);
    let done = stage > i;
    let active = s.stems.busy && stage == i;
    let circle = el()
        .w(16.0)
        .h(16.0)
        .radius(8.0)
        .fill(if done {
            p.teal
        } else if active {
            p.accent
        } else {
            p.card
        })
        .center()
        .child(
            text(if done {
                "✓".to_string()
            } else {
                format!("{}", i + 1)
            })
            .font(type_::MONO_CAPTION)
            .color(if done || active {
                Color::WHITE
            } else {
                p.muted
            }),
        );
    col()
        .w_frac(0.235)
        .grow(1.0)
        .min_h(0.0)
        .gap(5.0)
        .padding(10.0)
        .radius(9.0)
        .fill(if active {
            p.accent.alpha(0.08)
        } else {
            p.group
        })
        .border(1.0, if active { p.accent.alpha(0.45) } else { p.line })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(circle)
                .child(text(title).font(type_::LABEL).color(p.text).truncate()),
        )
        .child(
            text(sub)
                .font(type_::MONO_CAPTION)
                .color(p.muted)
                .truncate(),
        )
}

fn install_panel(s: &State, p: &Pal) -> El {
    let hw = &s.stems.hw;
    let ready = s.stems.installed();
    let busy = s.stems.busy;
    let amber = c("#F59E0B");
    let state_label = if ready {
        "Listo"
    } else if busy {
        "Instalando"
    } else {
        "Pendiente"
    };
    let state_color = if ready {
        p.teal
    } else if busy {
        p.accent
    } else {
        p.muted
    };
    let space = if hw.free_gb > 0.0 {
        format!("~{:.1} GB · {:.1} GB libres", stems::NEEDED_GB, hw.free_gb)
    } else {
        format!("~{:.1} GB · espacio desconocido", stems::NEEDED_GB)
    };
    let tight = hw.free_gb > 0.0 && hw.free_gb < stems::NEEDED_GB;

    let steps = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(install_step(s, p, 0, "Python 3.11", "Portable · ~42 MB"))
        .child(install_step(
            s,
            p,
            1,
            "venv aislado",
            "Sin tocar el sistema",
        ))
        .child(install_step(
            s,
            p,
            2,
            "audio-separator",
            "Con PyTorch y ONNX",
        ))
        .child(install_step(
            s,
            p,
            3,
            "Catálogo JSON",
            "Modelos disponibles",
        ));

    let note_color = if s.stems.error.is_some() {
        c("#F87171")
    } else {
        p.muted
    };
    let note = s.stems.error.clone().unwrap_or_else(|| {
        if ready {
            format!("Entorno listo en {}", s.stems.base.display())
        } else {
            s.stems.note.clone()
        }
    });

    let folder = el()
        .key("stems-folder")
        .role("button")
        .label("Elegir carpeta de caché…")
        .px(12.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .on_press_tx(|s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "Carpeta del entorno de separación".into(),
                directory: Some(s.stems.base.clone()),
                file_name: None,
                filters: Vec::new(),
                add_to_recent: true,
            };
            tx.open_folder(options, |s: &mut State, result, _tx| match result {
                Ok(Some(path)) => {
                    s.settings.stem_dir = Some(path.clone());
                    s.settings.save();
                    s.stems.set_base(path);
                }
                Ok(None) => {}
                Err(e) => s.stems.error = Some(format!("Diálogo: {e}")),
            });
        })
        .child(
            text("Elegir carpeta de caché…")
                .font(type_::BODY)
                .color(p.text),
        );

    let primary_button = if ready {
        primary(p, "stems-install-close", "Cerrar").on_press(|s: &mut State| s.stems.close())
    } else if busy {
        primary(p, "stems-install-busy", "Instalando…").disabled(true)
    } else {
        primary(p, "stems-install", "Instalar entorno automáticamente")
            .on_press(|s: &mut State| s.stems.install())
    };
    let secondary = if busy {
        outlined(p, "stems-install-cancel", "Cancelar").on_press(|s: &mut State| s.stems.cancel())
    } else {
        outlined(p, "stems-install-later", "Ahora no").on_press(|s: &mut State| s.stems.close())
    };

    el()
        .key("stems-install-overlay")
        .role("dialog")
        .label("Configurar motor de separación de stems")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w(720.0)
                .padding(18.0)
                .gap(12.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text("Configurar motor de separación de stems")
                                .font(type_::TITLE)
                                .color(p.text),
                        )
                        .child(badge("1 sola vez", p.muted))
                        .child(el().grow(1.0))
                        .child(badge(state_label, state_color)),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("StemRuner instalará un Python 3.11 portable y un entorno aislado con python-audio-separator.")
                                .font(type_::MONO_CAPTION)
                                .color(p.muted),
                        )
                        .child(
                            text("No modifica tu sistema ni requiere abrir una consola.")
                                .font(type_::MONO_CAPTION)
                                .color(p.muted),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(7.0)
                        .padding(12.0)
                        .radius(10.0)
                        .fill(p.group)
                        .child(spec_row(p, "Hardware", format!("{} · {}", hw.ram_label(), hw.gpu_label()), p.text))
                        .child(spec_row(p, "Aceleración", hw.accel_label(), p.text))
                        .child(spec_row(p, "Espacio", space, if tight { amber } else { p.text }))
                        .child(
                            text("Aceleración automática solo con DirectML (experimental). ROCm exige un PyTorch ROCm instalado a mano.")
                                .font(type_::MONO_CAPTION)
                                .color(p.subtle),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(10.0)
                                .items_center()
                                .child(text(note).font(type_::MONO_CAPTION).color(note_color).truncate())
                                .child(el().grow(1.0))
                                .child(
                                    text(format!("{:.0}%", if ready { 100.0 } else { s.stems.pct }))
                                        .font(type_::MONO_CAPTION)
                                        .color(if ready { p.teal } else { p.text }),
                                ),
                        )
                        .child(progress_bar(p, if ready { 1.0 } else { s.stems.pct / 100.0 }, 6.0)),
                )
                .child(steps)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .items_center()
                        .child(
                            outlined(p, "stems-existing", "Usar entorno existente…").on_press_tx(
                                |s: &mut State, tx: &mut Tx| {
                                    let options = FileDialogOptions {
                                        title: "Carpeta del venv con audio-separator".into(),
                                        directory: Some(s.stems.base.clone()),
                                        file_name: None,
                                        filters: Vec::new(),
                                        add_to_recent: true,
                                    };
                                    tx.open_folder(options, |s: &mut State, result, _tx| {
                                        match result {
                                            Ok(Some(path)) => {
                                                if s.stems.adopt(path.clone()) {
                                                    s.settings.stem_env = Some(path);
                                                    s.settings.save();
                                                    s.stems.open();
                                                }
                                            }
                                            Ok(None) => {}
                                            Err(e) => s.stems.error = Some(format!("Diálogo: {e}")),
                                        }
                                    });
                                },
                            ),
                        )
                        .child(
                            text("¿Ya instalaste audio-separator con ROCm? Elige su venv.")
                                .font(type_::MONO_CAPTION)
                                .color(p.subtle)
                                .grow(1.0)
                                .truncate(),
                        ),
                )
                .child(el().h(2.0))
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .items_center()
                        .child(folder)
                        .child(el().grow(1.0))
                        .child(secondary)
                        .child(primary_button),
                ),
        )
}

/// Catalog stem names come lowercase from the CLI; the design capitalizes them.
fn cap_first(name: &str) -> String {
    let mut c = name.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn model_load_color(p: &Pal, load: &str) -> Color {
    match load {
        "Óptimo" | "Ligero" => p.teal,
        "Ajustado" => c("#F59E0B"),
        _ => p.accent,
    }
}

fn model_desc(model: &stems::Model) -> String {
    let what = if model.filename.contains("htdemucs_6s") {
        "Añade Guitar y Piano separados"
    } else if model.filename.contains("htdemucs") {
        "Vocals, Drums, Bass, Other"
    } else if model.filename.contains("roformer") {
        "BS-Roformer · Máxima fidelidad vocal"
    } else if model.filename.contains("mdx23c") {
        "MDX23C · Voz e instrumental de alta fidelidad"
    } else {
        "Vocals + Instrumental limpio y rápido"
    };
    what.to_string()
}

fn model_row(s: &State, p: &Pal, model: &stems::Model) -> El {
    let on = s.stems.selected.as_deref() == Some(model.filename.as_str());
    let (vram, ram, load) = stems::estimate(&model.filename);
    let runtime = s.stems.runtime(model);
    let accelerated = s.stems.accelerated(model);
    let tint = if accelerated {
        model_load_color(p, load)
    } else {
        p.muted
    };
    let cached = s.stems.cached(model);
    let first = s
        .stems
        .models
        .first()
        .is_some_and(|m| m.filename == model.filename);
    let label = if first {
        "Recomendado".to_string()
    } else if load == "Ajustado" {
        "Alta carga".to_string()
    } else {
        format!("{} stems", model.stems.len())
    };
    let mut badges = row()
        .gap(6.0)
        .items_center()
        .child(badge(&label, if first { p.accent } else { p.muted }));
    if s.stems.gpu().is_some() && !accelerated {
        badges = badges.child(badge("Solo CPU", p.muted));
    }
    let radio = el()
        .w(15.0)
        .h(15.0)
        .radius(7.5)
        .border(1.5, if on { p.accent } else { p.subtle })
        .center();
    let radio = if on {
        radio.child(el().w(7.0).h(7.0).radius(3.5).fill(p.accent))
    } else {
        radio
    };
    let filename = model.filename.clone();
    el().key(format!("model-{}", model.filename))
        .role("radio")
        .label(model.filename.clone())
        .w_full()
        .gap(10.0)
        .padding(10.0)
        .radius(9.0)
        .fill(if on { p.accent.alpha(0.10) } else { p.group })
        .border(1.0, if on { p.accent.alpha(0.50) } else { p.line })
        .hover_fill(p.card)
        .on_press(move |s: &mut State| s.stems.selected = Some(filename.clone()))
        .child(radio)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .gap(3.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(model.filename.clone())
                                .font(type_::MONO_CAPTION)
                                .color(p.text)
                                .truncate(),
                        )
                        .child(badges),
                )
                .child(
                    text(model_desc(model))
                        .font(type_::MONO_CAPTION)
                        .color(p.muted)
                        .truncate(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(dot(tint))
                        .child(
                            text(if accelerated {
                                format!("{load} · GPU · {vram:.1} GB VRAM")
                            } else {
                                format!("{load} · {runtime}")
                            })
                            .font(type_::MONO_CAPTION)
                            .color(tint),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(format!("{ram:.1} GB RAM"))
                                .font(type_::MONO_CAPTION)
                                .color(p.muted),
                        )
                        .child(badge(
                            if cached {
                                "Descargado"
                            } else {
                                "Sin descargar"
                            },
                            if cached { p.teal } else { p.muted },
                        )),
                ),
        )
}

fn stem_state_label(state: StemState) -> &'static str {
    match state {
        StemState::Queued => "En cola",
        StemState::Working => "Procesando…",
        StemState::Done => "Listo",
    }
}

fn separate_panel(s: &State, p: &Pal) -> El {
    let song = s.song().map(library::Song::name).unwrap_or_default();
    let badge_label = s.clip.as_ref().map_or_else(
        || "FLAC".to_string(),
        |clip| format!("{:.1} kHz · FLAC", clip.sample_rate as f32 / 1000.0),
    );
    let models: Vec<El> = s
        .stems
        .visible_models()
        .iter()
        .map(|m| model_row(s, p, m))
        .collect();
    let (have, total) = s.stems.cached_count();
    let filters: Vec<El> = StemFilter::ALL
        .iter()
        .map(|f| {
            let f = *f;
            let on = s.stems.filter == f;
            let mut b = tag_chip(p, format!("stem-filter-{}", f.label()), f.label(), on);
            b = b.on_press(move |s: &mut State| s.stems.filter = f);
            b
        })
        .collect();
    let separator = s
        .stems
        .model()
        .map(|m| m.filename.clone())
        .unwrap_or_else(|| "—".into());
    let stems_list: Vec<(String, StemState)> = if s.stems.sep_stems.is_empty() {
        s.stems
            .model()
            .map(|m| {
                m.stems
                    .iter()
                    .map(|n| (n.clone(), StemState::Queued))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        s.stems.sep_stems.clone()
    };
    let stem_rows: Vec<El> = stems_list
        .iter()
        .map(|(name, state)| {
            let color = match state {
                StemState::Done => p.teal,
                StemState::Working => p.accent,
                StemState::Queued => p.muted,
            };
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(dot(color))
                .child(text(cap_first(name)).font(type_::BODY).color(p.text))
                .child(el().grow(1.0))
                .child(
                    text(stem_state_label(*state))
                        .font(type_::MONO_CAPTION)
                        .color(color),
                )
        })
        .collect();
    let progress = if s.stems.separating {
        s.stems.sep_pct
    } else if !s.stems.outputs.is_empty() {
        100.0
    } else {
        0.0
    };
    let progress_note = if s.stems.sep_note.is_empty() {
        "Listo para empezar.".to_string()
    } else {
        s.stems.sep_note.clone()
    };
    let err_note = s.stems.error.clone().unwrap_or_default();
    let timing = if s.stems.separating {
        match (s.stems.sep_elapsed(), s.stems.sep_est) {
            (Some(t), Some(total)) => Some(format!("{} / ~{}", minutes(t), minutes(total))),
            (Some(t), None) => Some(minutes(t)),
            _ => None,
        }
    } else if s.stems.outputs.is_empty() && err_note.is_empty() {
        Some(s.stems.estimate(s.duration()).map_or_else(
            || "Primera vez con este modelo".to_string(),
            |e| {
                let runs = if e.runs == 1 {
                    "1 ejecución".to_string()
                } else {
                    format!("{} ejecuciones", e.runs)
                };
                format!("≈ {} · {runs}", minutes(e.secs))
            },
        ))
    } else {
        None
    };
    let hint = if s.stems.separating {
        "Puedes cerrar y seguir practicando.".to_string()
    } else if !s.stems.outputs.is_empty() {
        format!(
            "Modelo: {separator} · {} pistas escritas",
            s.stems.outputs.len()
        )
    } else {
        format!("Modelo: {separator} · Puedes cerrar y seguir practicando")
    };

    let cancel = outlined(p, "stems-separate-cancel", "Cancelar").on_press(|s: &mut State| {
        if s.stems.separating {
            s.stems.cancel();
        } else {
            s.stems.close();
        }
    });
    let open = if s.stems.outputs.is_empty() {
        outlined(p, "stems-open", "Abrir carpeta de stems").disabled(true)
    } else {
        outlined(p, "stems-open", "Abrir carpeta de stems").on_press(|s: &mut State| {
            if let Some(path) = s.stems.outputs.first() {
                crate::reveal(path, false);
            }
        })
    };
    let can_start = !s.stems.separating && s.song().is_some() && s.stems.model().is_some();
    let start_label = if s.stems.separating {
        "Separando…"
    } else if s.stems.outputs.is_empty() {
        "Iniciar separación"
    } else {
        "Separar otra vez"
    };
    let start = if can_start {
        primary(p, "stems-separate-start", start_label).on_press(|s: &mut State| {
            if let Some(path) = s.song().map(|song| song.path.clone()) {
                s.stems.separate(&path, s.duration());
            }
        })
    } else {
        primary(p, "stems-separate-start", start_label).disabled(true)
    };

    let env_line = if s.stems.env.is_some() {
        format!(
            "audio-separator · {} / {} ({})",
            s.stems.hw.ram_label(),
            s.stems.hw.gpu_label(),
            s.stems.device_label()
        )
    } else {
        "Entorno aún no instalado".to_string()
    };

    el().key("stems-separate-overlay")
        .role("dialog")
        .label("Separar stems")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w(860.0)
                .padding(18.0)
                .gap(12.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(format!("Separar Stems · {song}"))
                                .font(type_::TITLE)
                                .color(p.text),
                        )
                        .child(badge(&badge_label, p.muted))
                        .child(el().grow(1.0))
                        .child(dot(p.teal))
                        .child(
                            text("Entorno listo")
                                .font(type_::MONO_CAPTION)
                                .color(p.teal),
                        ),
                )
                .child(text(env_line).font(type_::MONO_CAPTION).color(p.muted))
                .child(
                    row()
                        .w_full()
                        .gap(16.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_h(0.0)
                                .gap(8.0)
                                .child(
                                    row()
                                        .w_full()
                                        .gap(8.0)
                                        .items_center()
                                        .child(
                                            text("MODELOS DISPONIBLES")
                                                .font(type_::SECTION)
                                                .color(p.muted),
                                        )
                                        .child(el().grow(1.0))
                                        .child(
                                            text(format!("{have} de {total} descargados"))
                                                .font(type_::MONO_CAPTION)
                                                .color(p.muted),
                                        )
                                        .child(
                                            flat(p, "stems-models", "Usar modelos descargados…")
                                                .on_press_tx(|s: &mut State, tx: &mut Tx| {
                                                    let options = FileDialogOptions {
                                                        title: "Elige un modelo ya descargado"
                                                            .into(),
                                                        directory: Some(s.stems.models_dir.clone()),
                                                        file_name: None,
                                                        filters: vec![(
                                                            "Modelos".into(),
                                                            ["ckpt", "onnx", "pth", "yaml", "th"]
                                                                .map(String::from)
                                                                .to_vec(),
                                                        )],
                                                        add_to_recent: true,
                                                    };
                                                    tx.open_file(
                                                        options,
                                                        |s: &mut State, result, _tx| match result {
                                                            Ok(Some(file)) => {
                                                                if let Some(dir) = file.parent() {
                                                                    s.settings.stem_models =
                                                                        Some(dir.to_path_buf());
                                                                    s.settings.save();
                                                                    s.stems.set_models_dir(
                                                                        dir.to_path_buf(),
                                                                    );
                                                                }
                                                            }
                                                            Ok(None) => {}
                                                            Err(e) => {
                                                                s.stems.error =
                                                                    Some(format!("Diálogo: {e}"))
                                                            }
                                                        },
                                                    );
                                                }),
                                        )
                                        .child(
                                            text("-l --list_format json")
                                                .font(type_::MONO_CAPTION)
                                                .color(p.subtle),
                                        ),
                                )
                                .child(row().gap(6.0).items_center().children(filters))
                                .child(
                                    col()
                                        .w_full()
                                        .min_h(0.0)
                                        .max_h(330.0)
                                        .gap(6.0)
                                        .scroll(ScrollSpec::default())
                                        .children(models),
                                ),
                        )
                        .child(
                            col()
                                .w(270.0)
                                .min_h(0.0)
                                .gap(9.0)
                                .padding(12.0)
                                .radius(10.0)
                                .fill(p.group)
                                .border(1.0, p.line)
                                .child(
                                    row()
                                        .w_full()
                                        .items_center()
                                        .child(text("Progreso").font(type_::LABEL).color(p.muted))
                                        .child(el().grow(1.0))
                                        .child(
                                            text(format!("{progress:.0}%"))
                                                .font(type_::MONO_CAPTION)
                                                .color(p.text),
                                        ),
                                )
                                .child(progress_bar(p, progress / 100.0, 6.0))
                                .child(text(progress_note).font(type_::MONO_CAPTION).color(p.muted))
                                .children(timing.map_or_else(Vec::new, |t| {
                                    vec![
                                        text(t)
                                            .key("stems-estimate")
                                            .font(type_::MONO_CAPTION)
                                            .color(p.subtle),
                                    ]
                                }))
                                .children(if err_note.is_empty() {
                                    Vec::new()
                                } else {
                                    vec![
                                        text(err_note)
                                            .font(type_::MONO_CAPTION)
                                            .color(c("#F87171")),
                                    ]
                                })
                                .child(el().w_full().h(1.0).fill(p.line))
                                .child(
                                    row()
                                        .w_full()
                                        .items_center()
                                        .child(
                                            text("PISTAS RESULTANTES")
                                                .font(type_::SECTION)
                                                .color(p.muted),
                                        )
                                        .child(el().grow(1.0))
                                        .child(
                                            text(format!("{} stems · FLAC", stems_list.len()))
                                                .font(type_::MONO_CAPTION)
                                                .color(p.muted),
                                        ),
                                )
                                .children(stem_rows),
                        ),
                )
                .child(el().h(2.0))
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .items_center()
                        .child(
                            text(hint)
                                .font(type_::MONO_CAPTION)
                                .color(p.muted)
                                .truncate(),
                        )
                        .child(el().grow(1.0))
                        .child(cancel)
                        .child(open)
                        .child(start),
                ),
        )
}

/// Right-click menu on a song row: only the library entry, never the files.
fn song_menu(s: &State, p: &Pal, i: usize) -> El {
    let song = &s.lib.songs[i];
    let path = song.path.clone();
    let stems_dir = s
        .stems
        .stem_files(&path)
        .first()
        .and_then(|(_, file)| file.parent().map(|d| d.to_path_buf()));

    let mut panel = col()
        .key("song-menu")
        .role("menu")
        .label(song.name())
        .anchored(format!("song-{i}"), Side::Left, Align::Start, 6.0)
        .w(248.0)
        .padding(6.0)
        .gap(2.0)
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line)
        .child(
            menuitem(p, "song-menu-remove", "Eliminar de la biblioteca", true)
                .on_press(move |s: &mut State| s.remove_song(i)),
        )
        .child(
            menuitem(
                p,
                "song-menu-reveal",
                "Abrir canción en el Explorador",
                true,
            )
            .on_press(move |s: &mut State| {
                if let Some(song) = s.lib.songs.get(i) {
                    crate::reveal(&song.path, true);
                }
                s.song_menu = None;
            }),
        );
    panel = match stems_dir {
        Some(dir) => panel.child(
            menuitem(p, "song-menu-stems", "Abrir carpeta de stems", true).on_press(
                move |s: &mut State| {
                    crate::reveal(&dir, false);
                    s.song_menu = None;
                },
            ),
        ),
        None => panel.child(menuitem(
            p,
            "song-menu-stems",
            "Abrir carpeta de stems",
            false,
        )),
    };

    el().key("song-menu-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.001))
        .on_press(|s: &mut State| s.song_menu = None)
        .child(panel)
}

fn menuitem(p: &Pal, key: &str, label: &str, enabled: bool) -> El {
    let color = if enabled { p.text } else { p.subtle };
    let item = el()
        .key(key)
        .role("menuitem")
        .label(label)
        .w_full()
        .px(10.0)
        .py(7.0)
        .radius(7.0)
        .child(text(label).font(type_::BODY).color(color));
    if enabled {
        item.hover_fill(p.group)
    } else {
        item.disabled(true)
    }
}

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
