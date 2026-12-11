use super::*;

/// The right sidebar: two tabs of lists, or the thin rail while collapsed.
pub(crate) fn sidebar(s: &State, p: &Pal, dark: bool, win_w: f32) -> El {
    if win_w < 980.0 || !s.sidebar_open {
        return rail(s, p, win_w < 980.0);
    }
    panel(s, p, dark, (win_w * 0.27).clamp(240.0, 300.0), false)
}

/// The sidebar over the content when it cannot sit beside it.
pub(crate) fn sidebar_drawer(s: &State, p: &Pal, dark: bool, win_w: f32) -> El {
    let width = (win_w * 0.27).clamp(240.0, 300.0);
    row()
        .key("sidebar-drawer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.45))
        .on_press(|s: &mut State| s.sidebar_drawer = false)
        .justify_end()
        .child(panel(s, p, dark, width, true))
}

fn panel(s: &State, p: &Pal, dark: bool, width: f32, drawer: bool) -> El {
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
            .checked(on)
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
                    .font(p.t(type_::SECTION))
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
            icon(p, "sidebar-close", "⟩", t!("Plegar la barra lateral")).on_press(
                move |s: &mut State| {
                    if drawer {
                        s.sidebar_drawer = false;
                    } else {
                        s.sidebar_open = false;
                    }
                },
            ),
        )
        .child(tab(
            SideTab::Songs,
            t!("Canciones %{n}", n = songs).to_string(),
            s.side_tab == SideTab::Songs,
        ))
        .child(tab(
            SideTab::Fragments,
            t!("Fragmentos %{n}", n = frags).to_string(),
            s.side_tab == SideTab::Fragments,
        ))
        .child(el().grow(1.0));
    let content = match s.side_tab {
        SideTab::Songs => songs_tab(s, p),
        SideTab::Fragments => fragments_tab(s, p, dark),
    };
    col()
        .key("sidebar-panel")
        .w(width)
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
                .label(t!("Ajustes…"))
                .w_full()
                .px(12.0)
                .py(7.0)
                .items_center()
                .hover_fill(p.group)
                .on_press(|s: &mut State| {
                    s.show_settings = !s.show_settings;
                    s.capturing = None;
                    if s.show_settings {
                        s.sidebar_drawer = false;
                    }
                })
                .child(text(t!("Ajustes…")).font(p.t(type_::LABEL)).color(p.text))
                .child(el().grow(1.0))
                .child(keycap(p, "Ctrl+K")),
        )
}

/// What the sidebar leaves behind when collapsed: reopen and a tab per list.
pub(crate) fn rail(s: &State, p: &Pal, narrow: bool) -> El {
    let button = |key: &'static str, glyph: &'static str, label: &str, which: SideTab| {
        let on = s.side_tab == which;
        el().key(key)
            .role("button")
            .label(label)
            .checked(on)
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
                if narrow {
                    s.sidebar_drawer = true;
                } else {
                    s.sidebar_open = true;
                }
            })
            .child(
                text(glyph)
                    .font(p.t(type_::BODY))
                    .color(if on { p.link } else { p.muted }),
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
            icon(p, "sidebar-open", "⟨", t!("Abrir la barra lateral")).on_press(
                move |s: &mut State| {
                    if narrow {
                        s.sidebar_drawer = true;
                    } else {
                        s.sidebar_open = true;
                    }
                },
            ),
        )
        .child(button("rail-songs", "♪", &t!("Canciones"), SideTab::Songs))
        .child(button(
            "rail-fragments",
            "▤",
            &t!("Fragmentos"),
            SideTab::Fragments,
        ))
        .child(el().grow(1.0))
}

/// The Fragments tab: the compact form, search, tags, selection and the list.
pub(crate) fn fragments_tab(s: &State, p: &Pal, dark: bool) -> El {
    let name = text_input(&s.edit, type_::BODY)
        .key("fragment-name")
        .label(t!("Nombre del fragmento"))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .py(5.0)
        .radius(6.0)
        .fill(p.card)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder(t!("Nuevo fragmento…"), p.muted)
        .on_edit(|s: &mut State| &mut s.edit);
    let save_glyph = if s.editing.is_some() { "✓" } else { "+" };
    let mut save = el()
        .key("save-fragment")
        .role("button")
        .label(if s.editing.is_some() {
            t!("Actualizar fragmento")
        } else {
            t!("Guardar fragmento")
        })
        .w(34.0)
        .h(28.0)
        .center()
        .radius(6.0)
        .fill(p.accent)
        .hover_fill(p.accent.alpha(0.85))
        .on_press(|s: &mut State, tx: &mut Tx| s.save_fragment(tx))
        .child(text(save_glyph).font(p.t(type_::BODY)).color(p.on_accent));
    if s.a.is_none() || s.b.is_none() {
        save = save.disabled(true);
    }
    let tags = text_input(&s.tag_edit, type_::BODY)
        .key("fragment-tags")
        .label(t!("Etiquetas del fragmento"))
        .single_line()
        .w_full()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .fill(p.card)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder(t!("Etiquetas (ej. intro, solo)"), p.muted)
        .on_edit(|s: &mut State| &mut s.tag_edit);
    let selection = match (s.a, s.b) {
        (Some(a), Some(b)) => t!("Selección %{a} – %{b}", a = timecode(a), b = timecode(b)).to_string(),
        _ => t!("Marca A y B en la onda para guardar").to_string(),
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
        text(t!("Aún no hay fragmentos: marca A-B en la onda y guarda uno."))
            .font(p.t(type_::LABEL))
            .color(p.muted)
    } else {
        col().w_full().gap(2.0).children(items)
    };

    let mut chips = vec![
        tag_chip(p, "frag-filter-all", t!("Todas"), s.frag_filter.is_none())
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
        .child(text(selection).font(p.t(type_::MONO_CAPTION)).color(p.subtle))
        .child(
            text_input(&s.frag_query, type_::BODY)
                .key("frag-search")
                .label(t!("Filtrar fragmentos"))
                .single_line()
                .w_full()
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .fill(p.card)
                .placeholder(
                    t!(
                        "Filtrar %{n} fragmentos…",
                        n = s.song().map_or(0, |song| song.fragments.len())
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
                    t!(
                        "Bucle unido (%{n}) · %{a}–%{b}",
                        n = s.join_sel.len(),
                        a = timecode(a),
                        b = timecode(b)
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
            t!("%{n} seleccionados", n = s.frag_sel.len()).to_string(),
            vec![
                bulk_icon(p, "bulk-frags-clear", ICON_X, t!("Limpiar seleccion"))
                    .on_press(|s: &mut State| s.frag_sel.clear()),
                bulk_icon(
                    p,
                    "bulk-frags-merge",
                    ICON_REPEAT,
                    t!("Unir los fragmentos seleccionados"),
                )
                .on_press(|s: &mut State| s.bulk_merge_fragments()),
                bulk_icon(
                    p,
                    "bulk-frags-remove",
                    ICON_TRASH,
                    t!("Eliminar los fragmentos seleccionados"),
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
pub(crate) fn fragment_row(s: &State, p: &Pal, dark: bool, i: usize, f: &library::Fragment) -> El {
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
                .child(text(t.clone()).font(p.t(type_::MONO_CAPTION)).color(color))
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
        .on_secondary_press(move |s: &mut State, _, _| {
            s.frag_menu = Some(i);
            s.frag_menu_at = Some(format!("frag-more-{i}"));
        })
        .child(
            tick(
                p,
                format!("frag-pick-{i}"),
                s.frag_sel.contains(&i),
                t!("Seleccionar fragmento"),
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
                        .child(text(name).font(p.t(type_::LABEL)).color(p.text).truncate())
                        .children(badges),
                )
                .child(text(sub).font(p.t(type_::MONO_CAPTION)).color(color.alpha(0.8))),
        )
        .child(
            icon(p, format!("play-{i}"), "▶", t!("Reproducir fragmento")).on_press(
                move |s: &mut State| {
                    s.use_fragment(i);
                    if !s.playing {
                        s.play_pause();
                    }
                },
            ),
        )
        .child(
            icon(p, format!("frag-more-{i}"), "⋮", t!("Acciones del fragmento"))
                .on_press(move |s: &mut State| {
                    s.frag_menu = Some(i);
                    s.frag_menu_at = Some(format!("frag-more-{i}"));
                }),
        )
}

/// Where "cut here" lands: the cursor, a tenth inside the fragment even when it is tiny.
pub(crate) fn cut_point(playhead: f64, a: f64, b: f64) -> f64 {
    let lo = a + 0.1;
    playhead.clamp(lo, (b - 0.1).max(lo))
}

/// ⋮ menu on a fragment row.
pub(crate) fn frag_menu(s: &State, p: &Pal, i: usize) -> El {
    let Some(f) = s.song().and_then(|song| song.fragments.get(i)) else {
        return el();
    };
    let cut_at = cut_point(s.playhead, f.a, f.b);
    let anchor = s
        .frag_menu_at
        .clone()
        .unwrap_or_else(|| format!("frag-more-{i}"));
    // the strip's ⋯ hangs the menu below it; the sidebar's opens into the workbench
    let side = if anchor.starts_with("frag-strip") {
        Side::Bottom
    } else {
        Side::Left
    };
    let panel = col()
        .key("frag-menu")
        .role("menu")
        .label(f.name.clone())
        .anchored(anchor, side, Align::Start, 6.0)
        .w(220.0)
        .padding(6.0)
        .gap(2.0)
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line)
        .child(
            menuitem(p, "frag-menu-play", t!("Reproducir"), true).on_press(move |s: &mut State| {
                s.frag_menu = None;
                s.use_fragment(i);
            }),
        )
        .child(
            menuitem(p, "frag-menu-rename", t!("Renombrar"), true).on_press(
                move |s: &mut State, tx: &mut Tx| {
                    s.frag_menu = None;
                    s.active_frag = Some(i);
                    s.start_rename(i);
                    tx.focus_when_shown("frag-rename", true);
                },
            ),
        )
        .child(
            menuitem(p, "frag-menu-edit", t!("Editar"), true).on_press(
                move |s: &mut State, tx: &mut Tx| {
                    s.frag_menu = None;
                    s.reveal_fragment(i, tx);
                },
            ),
        )
        .child(
            menuitem(p, "frag-menu-cut", t!("Cortar en el cursor"), true).on_press(
                move |s: &mut State| {
                    s.frag_menu = None;
                    s.split_fragment(i, cut_at);
                },
            ),
        )
        .child(
            menuitem(p, "frag-menu-join", t!("Incluir en el bucle unido"), true).on_press(
                move |s: &mut State| {
                    s.frag_menu = None;
                    s.toggle_join(i);
                },
            ),
        )
        .child(
            menuitem(p, "frag-menu-del", t!("Eliminar"), true).on_press(move |s: &mut State| {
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
pub(crate) fn songs_tab(s: &State, p: &Pal) -> El {
    let songs: Vec<El> = s
        .visible()
        .into_iter()
        .map(|i| {
            let song = &s.lib.songs[i];
            let selected = s.index == Some(i);
            let title = match song.name() {
                name if name.trim().is_empty() => t!("(sin nombre)").to_string(),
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
                        .font(p.t(type_::BODY))
                        .color(if selected { p.text } else { p.text.alpha(0.92) })
                        .truncate(),
                )
                .child(el().grow(1.0));
            if selected {
                top = top.child(badge(p, t!("Activa"), p.teal));
            }
            if let Some(f) = song.fragments.last() {
                top = top.child(badge(p, &format!("{:.0}s", f.b - f.a), p.teal));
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
                        t!("Seleccionar canción"),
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
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.muted)
                                .truncate(),
                        ),
                )
                .child(
                    icon(
                        p,
                        format!("song-more-{i}"),
                        "⋮",
                        t!("Más acciones de la canción"),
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
        .label(t!("Buscar canciones"))
        .single_line()
        .w_full()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .fill(p.card)
        .placeholder(t!("Buscar o filtrar…"), p.muted)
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
                .label(t!("Elegir canción o vídeo…"))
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
                .on_press(|s: &mut State, tx: &mut Tx| crate::open_dialog(s, tx))
                .child(line_icon(p.muted, ICON_FOLDER).w(18.0).h(18.0))
                .child(
                    text(t!("Elegir canción o vídeo…"))
                        .font(p.t(type_::BODY))
                        .color(p.text)
                        .truncate(),
                ),
        )
        .child(
            row()
                .key("ytdlp-open")
                .role("button")
                .label(t!("Descargar de YouTube con yt-dlp"))
                .w_full()
                .px(12.0)
                .py(7.0)
                .gap(8.0)
                .items_center()
                .radius(9.0)
                .fill(Color::TRANSPARENT)
                .border(1.0, p.line)
                .hover_fill(p.group)
                .press_fill(p.group)
                .on_press(|s: &mut State| {
                    s.ytdlp.open = true;
                    s.ytdlp.error = None;
                    if s.ytdlp.version.is_none() {
                        s.ytdlp.check();
                    }
                })
                .child(youtube_mark(18.0))
                .child(text("YouTube").font(p.t(type_::BODY)).color(p.text)),
        )
        .child(search)
        .child(row().w_full().gap(4.0).children(filters(&Filter::ALL, s)));
    if !s.song_sel.is_empty() {
        panel = panel.child(bulk_bar(
            p,
            "bulk-songs",
            t!("%{n} seleccionadas", n = s.song_sel.len()).to_string(),
            vec![
                bulk_icon(p, "bulk-songs-clear", ICON_X, t!("Limpiar seleccion"))
                    .on_press(|s: &mut State| s.song_sel.clear()),
                bulk_icon(
                    p,
                    "bulk-songs-remove",
                    ICON_TRASH,
                    t!("Quitar las canciones seleccionadas"),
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
