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
    card.child(overview(s, p, dark, win_w))
        .child(el().w_full().h(1.0).fill(p.line))
        .child(rows)
        .child(el().w_full().h(1.0).fill(p.line))
        .child(transport(s, p))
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
    // A/B and the cursor stay grabbable on the first lane, over the same time axis.
    let (start, span) = s.view_range();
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
    wave
}
