use super::*;

pub(crate) fn main_col(s: &State, p: &Pal, dark: bool) -> El {
    let mut root = col().h_full().grow(1.0).min_w(0.0).padding(12.0).gap(10.0);
    if s.clip.is_none() {
        root = root.child(empty(s, p, dark));
        if !s.status.is_empty() {
            root = root.child(text(s.status.clone()).font(type_::LABEL).color(p.muted));
        }
        return root;
    }
    root = root
        .child(header(s, p))
        .child(tracks(s, p, dark))
        .child(practice(s, p));
    if !s.status.is_empty() {
        root = root.child(text(s.status.clone()).font(type_::LABEL).color(p.muted));
    }
    root
}

pub(crate) fn empty(s: &State, p: &Pal, dark: bool) -> El {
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

pub(crate) fn mode_switch(s: &State, p: &Pal) -> El {
    let segment = |key: &'static str, multi: bool, on: bool, label: &'static str, count: usize| {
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
        .child(segment("mode-normal", false, !s.multi, "Normal", 0))
        .child(segment(
            "mode-multi",
            true,
            s.multi,
            "Multitrack",
            s.stem_count,
        ))
}

pub(crate) fn header(s: &State, p: &Pal) -> El {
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

pub(crate) fn wave_wheel(s: &mut State, e: WheelEvent, _tx: &mut Tx) -> bool {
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
pub(crate) fn move_selection_edge(s: &mut State, edge_b: bool, t: f64) {
    if edge_b {
        if let Some(a) = s.a {
            s.b = Some(t.max(a + 0.02));
        }
    } else if let Some(b) = s.b {
        s.a = Some(t.clamp(0.0, (b - 0.02).max(0.0)));
    }
}

pub(crate) fn ab_drag(s: &mut State, d: &mut Drag, tx: &mut Tx) {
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
pub(crate) struct WaveArgs {
    pub(crate) bands: Vec<(f64, f64, Color)>,
    pub(crate) samples: Arc<Vec<f32>>,
    pub(crate) frames: usize,
    pub(crate) gain: f32,
    pub(crate) rate: f64,
    pub(crate) channels: usize,
    pub(crate) pick: Option<usize>,
    pub(crate) tint: Color,
}

/// The wave itself, at any height: fragment bands, peaks, the A-B band and the playhead.
pub(crate) fn wave_shape(
    s: &State,
    p: &Pal,
    args: WaveArgs,
) -> impl Fn([f32; 2], f32) -> Shape + 'static {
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

pub(crate) fn mini(p: &Pal, key: &str, glyph: &str, name: &str) -> El {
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

pub(crate) fn ab(p: &Pal, key: &str, label: &'static str, mark_b: bool, name: &str) -> El {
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
            if mark_b {
                s.mark_b();
            } else {
                s.mark_a();
            }
        })
        .child(
            text(label.to_string())
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        )
}

pub(crate) fn transport(s: &State, p: &Pal) -> El {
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
        ab(p, "set-a", "A", false, "Marcar el punto A en el cursor"),
        ab(p, "set-b", "B", true, "Marcar el punto B en el cursor"),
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

pub(crate) fn practice(s: &State, p: &Pal) -> El {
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
pub(crate) fn stems_button(s: &State, p: &Pal) -> El {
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
