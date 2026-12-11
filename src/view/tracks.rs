use super::*;

/// The tracks area: overview, the lane rows of the current mode, and the transport.
pub(crate) fn tracks(s: &State, p: &Pal, dark: bool, win_w: f32) -> El {
    let lanes: &[crate::Lane] = if s.multi { &s.lanes } else { &s.chans };
    let prefix = if s.multi { "lane" } else { "chan" };
    let mut rows = col()
        .key("tracks-lanes")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    // the names sit over the time axis, held at the top while the lanes scroll under them
    if s.song().is_some() {
        rows = rows.child(frag_strip(s, p, dark, win_w));
    }
    if lanes.is_empty() {
        let note = if s.stems_loading {
            t!("Cargando stems…")
        } else {
            t!("Sin stems para esta canción")
        };
        rows = rows.child(
            col()
                .key("tracks-empty")
                .w_full()
                .h(120.0)
                .center()
                .gap(6.0)
                .child(text(note).font(p.t(type_::BODY)).color(p.text))
                .child(
                    text(t!("Separa los stems y vuelve a este modo."))
                        .font(p.t(type_::LABEL))
                        .color(p.muted),
                ),
        );
    }
    for (i, lane) in lanes.iter().enumerate() {
        if i > 0 {
            rows = rows.child(el().key(format!("{prefix}-sep-{i}")).w_full().h(1.0).fill(p.line));
        }
        rows = rows.child(lane_row(s, p, dark, prefix, i, lane, win_w));
    }
    let mut card = col()
        .key("tracks-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(p.panel)
        .border(1.0, p.line);
    // the pictures sit over the tracks, with their own height, until they are detached
    if s.video_on && s.video.is_some() && !s.video_float {
        card = card.child(video_dock(s, p)).child(video_splitter(p));
    }
    let mut card = card
        .child(overview(s, p, dark, win_w))
        .child(el().w_full().h(1.0).fill(p.line));
    // a fragment being edited says so, with its exact A and B to type
    if s.editing.is_some() {
        card = card
            .child(edit_banner(s, p))
            .child(el().w_full().h(1.0).fill(p.line));
    }
    card.child(rows)
        .child(el().w_full().h(1.0).fill(p.line))
        .child(transport(s, p))
}

/// The bar that says which fragment is being edited, and its ends to type exactly.
pub(crate) fn edit_banner(s: &State, p: &Pal) -> El {
    let Some(i) = s.editing else { return el() };
    let Some((name, fa, fb)) = s
        .song()
        .and_then(|song| song.fragments.get(i))
        .map(|f| (f.name.clone(), f.a, f.b))
    else {
        return el();
    };
    let (a, b) = (s.a.unwrap_or(fa), s.b.unwrap_or(fb));
    let edge = |edge_b: bool, at: f64, mark: &str| -> El {
        let which = if edge_b { "b" } else { "a" };
        if let Some((_, field)) = s.tuning.as_ref().filter(|(eb, _)| *eb == edge_b) {
            return text_input(field, type_::MONO_CAPTION)
                .key(format!("edit-tune-{which}"))
                .label(t!("Segundo exacto"))
                .single_line()
                .w(70.0)
                .px(5.0)
                .py(2.0)
                .radius(5.0)
                .fill(p.deep)
                .border(1.0, p.accent)
                .color(p.text)
                .on_edit_opt(|s: &mut State| s.tuning.as_mut().map(|(_, field)| field))
                .on_submit(|s: &mut State, _tx: &mut Tx| s.commit_tune())
                .on_escape(|s: &mut State, _tx: &mut Tx| s.cancel_tune());
        }
        el().key(format!("edit-{which}"))
            .role("button")
            .label(t!("Editar el tiempo de %{mark}", mark = mark))
            .px(6.0)
            .py(2.0)
            .radius(5.0)
            .fill(p.card)
            .border(1.0, p.line)
            .hover_fill(p.group)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.start_tune(edge_b);
                tx.focus_when_shown(format!("edit-tune-{which}"), true);
            })
            .child(
                text(format!("{mark} {at:.2} s"))
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.link),
            )
    };
    let mut bar = row()
        .key("edit-banner")
        .role("group")
        .label(t!("Editando «%{name}»", name = name.clone()))
        .w_full()
        .px(10.0)
        .py(5.0)
        .gap(8.0)
        .items_center()
        .fill(p.accent.alpha(0.10))
        .child(
            text(format!("✎ {}", t!("Editando «%{name}»", name = name)))
                .font(p.t(type_::LABEL))
                .color(p.text)
                .truncate(),
        )
        .child(edge(false, a, "A"))
        .child(edge(true, b, "B"))
        .child(
            text(format!("· {:.2} s", (b - a).max(0.0)))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted),
        )
        .child(el().grow(1.0));
    bar = bar.child(
        el().key("edit-save")
            .role("button")
            .label(t!("Actualizar el fragmento"))
            .px(10.0)
            .py(4.0)
            .radius(6.0)
            .fill(p.accent)
            .hover_fill(p.accent.alpha(0.85))
            .on_press(|s: &mut State, tx: &mut Tx| s.save_fragment(tx))
            .child(
                text(t!("Actualizar"))
                    .font(p.t(type_::LABEL))
                    .color(Color::WHITE),
            ),
    );
    bar.child(
        mini(p, "edit-cancel", "✕", &t!("Dejar de editar"))
            .on_press(|s: &mut State| s.cancel_edit()),
    )
}

pub(crate) fn lane_color(name: &str) -> Color {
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

pub(crate) fn lane_status(lane: &crate::Lane) -> String {
    if lane.solo {
        t!("Solo").into()
    } else if lane.muted {
        t!("Silenciada").into()
    } else {
        format!("{}%", (lane.volume * 100.0).round() as i32)
    }
}

/// A channel or stem row: name, state, volume and M/S on the left, its wave on the right.
pub(crate) fn lane_row(
    s: &State,
    p: &Pal,
    dark: bool,
    prefix: &'static str,
    i: usize,
    lane: &crate::Lane,
    win_w: f32,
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
    let label_w = if win_w < 1000.0 { 160.0 } else { 210.0 };
    let level_w = track_w * lane.volume;
    let slider = el()
        .key(format!("{prefix}-volume-{i}"))
        .role("slider")
        .label(t!("Volumen de %{lane}", lane = t!(&lane.name)))
        .range_value(lane.volume as f64, 0.0, 1.0)
        .range_step(0.05)
        .focusable(true)
        .on_step(move |s: &mut State, dir: i32, _tx: &mut Tx| {
            let current = s.active_lanes_mut().get(i).map_or(0.0, |l| l.volume);
            s.set_lane_volume(i, current + dir as f32 * 0.05);
        })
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
        let name = if mute { t!("Silenciar") } else { t!("Solo") };
        el().key(key)
            .role("button")
            .label(name.to_string())
            .checked(on)
            .w(24.0)
            .h(24.0)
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
                    .font(p.t(type_::MONO_CAPTION))
                    .color(if on { Color::WHITE } else { p.muted }),
            )
    };
    row()
        .key(format!("{prefix}-row-{i}"))
        .w_full()
        .grow(1.0)
        .min_h(56.0)
        .items_center()
        .child(
            col()
                .w(label_w)
                .min_w(label_w)
                .py(4.0)
                .px(10.0)
                .gap(5.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(dot(color).w(7.0).h(7.0))
                        .child(
                            text(t!(lane.name.clone()))
                                .font(p.t(type_::LABEL))
                                .color(p.text)
                                .truncate(),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(lane_status(lane))
                                .font(p.t(type_::MONO_CAPTION))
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

pub(crate) fn lane_wave(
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
        .label(t!("Forma de onda de %{lane}", lane = t!(&lane.name)))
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
                    wave: clip.wave.clone(),
                    samples: clip.samples.clone(),
                    frames: clip.frames(),
                    rate: clip.sample_rate as f64,
                    channels: clip.channels,
                    pick: lane.pick,
                    tint: tint.alpha(0.8),
                },
            ))
            .w_full()
            .h_full(),
        );
    // the saved fragments: a pointer over their area and a grip on each end
    let (start, span) = s.view_range();
    if s.wave_w > 0.0 && span > 0.0 {
        let w = s.wave_w.max(1.0);
        let span_min = span.max(1e-9);
        let x_of = |t: f64| (((t - start) / span_min) as f32 * w).clamp(0.0, w);
        // on the first lane the A/B handles own the edges they sit on
        let tol = span * 8.0 / w as f64;
        let taken = |at: f64| {
            i == 0
                && (s.a.is_some_and(|a| (a - at).abs() <= tol)
                    || s.b.is_some_and(|b| (b - at).abs() <= tol))
        };
        let mut marks = Vec::new();
        for (n, f) in s.song().into_iter().flat_map(|s| s.fragments.iter()).enumerate() {
            if f.b <= start || f.a >= start + span {
                continue;
            }
            let (x0, x1) = (x_of(f.a), x_of(f.b));
            if x1 - x0 < 2.0 {
                continue;
            }
            let color = tok::accent(n + 1, dark);
            marks.push(
                el().key(format!("{prefix}-band-{i}-{n}"))
                    .role("group")
                    .label(f.name.clone())
                    .absolute(x0, 0.0)
                    .w(x1 - x0)
                    .h_full()
                    .cursor(Cursor::Pointer),
            );
            // the ends of the fragment on the bench stay put until Actualizar
            if x1 - x0 >= 14.0 && s.editing != Some(n) {
                for (left, at) in [(true, f.a), (false, f.b)] {
                    if taken(at) {
                        continue;
                    }
                    let x = x_of(at);
                    let name = if left {
                        t!("Mover el inicio del fragmento")
                    } else {
                        t!("Mover el final del fragmento")
                    };
                    marks.push(
                        el().key(format!(
                            "{prefix}-grip-{}-{i}-{n}",
                            if left { "a" } else { "b" }
                        ))
                        .role("slider")
                        .label(name.to_string())
                        .absolute(x - 4.0, 0.0)
                        .w(8.0)
                        .h_full()
                        .hit()
                        .cursor(Cursor::ResizeEw)
                        .hover_fill(color.alpha(0.35))
                        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
                            let (_, span) = s.view_range();
                            let w = s.wave_w.max(1.0) as f64;
                            match d.phase {
                                Phase::Down => s.drag_from = Some(at),
                                Phase::Move => {
                                    if let Some(from) = s.drag_from {
                                        let t = from + d.dx as f64 / w * span;
                                        s.move_fragment_edge(n, left, t);
                                    }
                                }
                                Phase::Up => {
                                    s.drag_from = None;
                                    s.lib.save();
                                    s.sync_engine();
                                }
                            }
                        }),
                    );
                }
            }
        }
        wave = wave.children(marks);
    }
    // A/B and the cursor stay grabbable on the first lane, over the same time axis.
    if i == 0 && s.wave_w > 0.0 && span > 0.0 {
        let w = s.wave_w.max(1.0);
        let span_min = span.max(1e-9);
        let grab = |key: String, at: f64, edge_b: bool, label: &str| {
            let x = ((at - start) / span_min) as f32 * w;
            el().key(key)
                .role("slider")
                .label(label)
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
                                s.move_selection_edge(edge_b, p);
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
                .label(t!("Mover el cursor de reproducción"))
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
            wave = wave.child(grab("handle-a".into(), a, false, &t!("Mover el inicio A")));
            wave = wave.child(grab("handle-b".into(), b, true, &t!("Mover el final B")));
        }
    }
    // naming a fresh selection: the card sits on it, focused and ready for Enter
    if i == 0 && s.draft.is_some() && s.wave_w > 0.0 && span > 0.0 {
        wave = wave.child(draft_card(s, p, start, span));
    }
    wave
}

/// The card over a new selection: name it and create it, or drop it.
pub(crate) fn draft_card(s: &State, p: &Pal, start: f64, span: f64) -> El {
    let Some(field) = &s.draft else {
        return el();
    };
    let (Some(a), Some(b)) = (s.a, s.b) else {
        return el();
    };
    if b <= a {
        return el();
    }
    let w = s.wave_w.max(1.0);
    let x = (((a - start) / span.max(1e-9)) as f32 * w).clamp(0.0, w);
    let card_w = 240.0_f32.min(w.max(120.0));
    row()
        .key("frag-draft")
        .absolute(x.min((w - card_w).max(0.0)), 3.0)
        .w(card_w)
        .h(26.0)
        .px(5.0)
        .gap(4.0)
        .items_center()
        .radius(7.0)
        .fill(p.card)
        .border(1.0, p.accent)
        .on_escape(|s: &mut State, _tx: &mut Tx| s.close_draft())
        .child(
            text_input(field, type_::LABEL)
                .key("frag-draft-name")
                .label(t!("Nombre del fragmento"))
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .px(6.0)
                .py(3.0)
                .radius(5.0)
                .fill(p.group)
                .border(1.0, p.line)
                .color(p.text)
                .on_edit_opt(|s: &mut State| s.draft.as_mut())
                .on_submit(|s: &mut State, tx: &mut Tx| s.save_fragment(tx)),
        )
        .child(
            el().key("frag-draft-create")
                .role("button")
                .label(t!("Crear fragmento"))
                .w(26.0)
                .h(22.0)
                .center()
                .radius(5.0)
                .fill(p.accent)
                .hover_fill(p.accent.alpha(0.85))
                .on_press(|s: &mut State, tx: &mut Tx| s.save_fragment(tx))
                .child(text("✓").font(p.t(type_::BODY)).color(Color::WHITE)),
        )
        .child(
            mini(p, "frag-draft-cancel", "✕", &t!("Descartar el nombre"))
                .on_press(|s: &mut State| s.close_draft()),
        )
}

/// The names of the saved fragments, over the same time axis as the lanes.
pub(crate) fn frag_strip(s: &State, p: &Pal, dark: bool, win_w: f32) -> El {
    let label_w = if win_w < 1000.0 { 160.0 } else { 210.0 };
    let mut area = el()
        .key("frag-strip-wave")
        .role("group")
        .label(t!("Fragmentos sobre la onda"))
        .grow(1.0)
        .min_w(0.0)
        .h(20.0)
        .on_layout_tx(|s: &mut State, r: [f32; 4], _tx: &mut Tx| s.wave_w = r[2]);
    let (start, span) = s.view_range();
    let w = s.wave_w;
    if w > 1.0 && span > 0.0 && let Some(song) = s.song() {
        let span_min = span.max(1e-9);
        let x_of = |t: f64| (((t - start) / span_min) as f32 * w).clamp(0.0, w);
        let mut quiet = Vec::new();
        let mut picked = None;
        for (n, f) in song.fragments.iter().enumerate() {
            if f.b <= start || f.a >= start + span {
                continue;
            }
            let (x0, x1) = (x_of(f.a), x_of(f.b));
            if x1 - x0 < 3.0 {
                continue;
            }
            let color = tok::accent(n + 1, dark);
            let width = x1 - x0;
            if s.renaming == Some(n) {
                picked = Some(rename_chip(s, p, n, x0, width, color, w));
            } else if s.active_frag == Some(n) {
                picked = Some(name_chip(p, n, f, x0, width, color, true, w));
            } else {
                quiet.push(name_chip(p, n, f, x0, width, color, false, w));
            }
        }
        area = area.children(quiet);
        if let Some(chip) = picked {
            area = area.child(chip);
        }
        // the name being typed for a new selection shows over the stretch it will save
        if let Some(field) = &s.draft
            && let (Some(a), Some(b)) = (s.a, s.b)
            && b > a
        {
            let (x0, x1) = (x_of(a), x_of(b));
            area = area.child(
                el().key("frag-draft-chip")
                    .role("group")
                    .label(field.text.clone())
                    .absolute(x0, 1.0)
                    .w((x1 - x0).max(24.0))
                    .h(18.0)
                    .px(5.0)
                    .gap(3.0)
                    .items_center()
                    .radius(4.0)
                    .fill(p.accent.alpha(0.16))
                    .border(1.0, p.accent)
                    .a11y_hidden()
                    .child(dot(p.accent).w(5.0).h(5.0))
                    .child(
                        text(field.text.clone())
                            .font(p.t(type_::MONO_CAPTION))
                            .color(p.link)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            );
        }
    }
    col()
        .key("frag-strip")
        .w_full()
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    col().w(label_w).min_w(label_w).px(10.0).child(
                        text(t!("FRAGMENTOS"))
                            .font(p.t(type_::SECTION))
                            .color(p.muted),
                    ),
                )
                .child(area),
        )
        .child(el().w_full().h(1.0).fill(p.line))
        .sticky_top(0.0)
        .fill(p.panel)
}

/// A fragment's name over its band; the active one also carries its quick actions.
#[allow(clippy::too_many_arguments)]
fn name_chip(
    p: &Pal,
    n: usize,
    f: &library::Fragment,
    x: f32,
    width: f32,
    color: Color,
    active: bool,
    strip_w: f32,
) -> El {
    let name = f.name.clone();
    let total = if active { width.max(168.0) } else { width };
    let left = if active {
        x.min((strip_w - total).max(0.0))
    } else {
        x
    };
    let mut chip = el()
        .key(format!("frag-name-{n}"))
        .role("button")
        .label(name.clone())
        .focusable(false)
        .absolute(left, 1.0)
        .w(total)
        .h(18.0)
        .px(5.0)
        .gap(3.0)
        .items_center()
        .radius(4.0)
        .fill(color.alpha(if active { 0.24 } else { 0.12 }))
        .border(1.0, color.alpha(if active { 0.6 } else { 0.26 }))
        .hover_fill(color.alpha(0.26))
        .on_press(move |s: &mut State, tx: &mut Tx| s.select_fragment(n, tx))
        .on_double_press(move |s: &mut State, tx: &mut Tx| {
            s.start_rename(n);
            tx.focus_when_shown("frag-rename", true);
        })
        .child(dot(color).w(5.0).h(5.0));
    if active || width >= 46.0 {
        chip = chip.child(
            text(name)
                .font(p.t(type_::MONO_CAPTION))
                .color(color)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    }
    if active {
        chip = chip
            .child(
                mini(p, format!("frag-strip-play-{n}"), "▶", &t!("Reproducir fragmento"))
                    .on_press(move |s: &mut State| {
                        s.use_fragment(n);
                        if !s.playing {
                            s.play_pause();
                        }
                    }),
            )
            .child(
                mini(p, format!("frag-strip-rename-{n}"), "✎", &t!("Renombrar fragmento"))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.start_rename(n);
                        tx.focus_when_shown("frag-rename", true);
                    }),
            )
            .child(
                mini(p, format!("frag-strip-more-{n}"), "⋯", &t!("Más acciones del fragmento"))
                    .on_press(move |s: &mut State| {
                        s.frag_menu = Some(n);
                        s.frag_menu_at = Some(format!("frag-strip-more-{n}"));
                    }),
            );
    }
    chip
}

/// The name chip while it is being typed: a field in its place.
fn rename_chip(s: &State, p: &Pal, n: usize, x: f32, width: f32, color: Color, strip_w: f32) -> El {
    let total = width.max(150.0);
    el().key(format!("frag-name-{n}"))
        .absolute(x.min((strip_w - total).max(0.0)), 1.0)
        .w(total)
        .h(18.0)
        .child(
            text_input(&s.rename, type_::MONO_CAPTION)
                .key("frag-rename")
                .label(t!("Nombre del fragmento"))
                .single_line()
                .w_full()
                .px(5.0)
                .py(1.0)
                .radius(4.0)
                .fill(p.card)
                .border(1.0, color)
                .color(p.text)
                .on_edit(|s: &mut State| &mut s.rename)
                .on_submit(|s: &mut State, _tx: &mut Tx| s.commit_rename())
                .on_escape(|s: &mut State, _tx: &mut Tx| s.cancel_rename()),
        )
}
