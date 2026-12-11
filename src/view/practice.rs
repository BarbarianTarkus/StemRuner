use super::*;

pub(crate) fn main_col(s: &State, p: &Pal, dark: bool, win_w: f32) -> El {
    let mut root = col().h_full().grow(1.0).min_w(0.0).padding(12.0).gap(10.0);
    if s.clip.is_none() {
        root = root.child(empty(s, p, dark));
        if !s.status.is_empty() {
            root = root.child(text(s.status.clone()).font(p.t(type_::LABEL)).color(p.muted));
        }
        return root;
    }
    root = root
        .child(header(s, p, win_w))
        .child(tracks(s, p, dark, win_w))
        .child(practice(s, p));
    if !s.status.is_empty() {
        root = root.child(text(s.status.clone()).font(p.t(type_::LABEL)).color(p.muted));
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
            text(t!("Todavía no hay canciones"))
                .font(p.t(type_::TITLE))
                .color(p.text),
        )
        .child(
            text(t!(
                "Añade un mp3, flac, wav o un vídeo mp4, o arrástralo aquí, para practicar por fragmentos."
            ))
                .font(p.t(type_::BODY))
                .color(p.muted),
        )
        .child(
            primary(p, "add-empty", t!("Elegir canción o vídeo…"))
                .on_press(|s: &mut State, tx: &mut Tx| crate::open_dialog(s, tx)),
        )
}

pub(crate) fn mode_switch(s: &State, p: &Pal) -> El {
    let segment = |key: &'static str, multi: bool, on: bool, label: &'static str, count: usize| {
        let mut button = row()
            .key(key)
            .role("button")
            .label(t!("Reproducir en modo %{mode}", mode = label))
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
                    .font(p.t(type_::LABEL))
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
                            .font(p.t(type_::MONO_CAPTION))
                            .color(p.link),
                    ),
            );
        }
        button
    };
    row()
        .key("mode-switch")
        .role("group")
        .label(t!("Modo de reproducción"))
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

pub(crate) fn header(s: &State, p: &Pal, win_w: f32) -> El {
    let title = s
        .song()
        .map_or_else(|| t!("Sin canción").to_string(), |song| song.name());
    let folder = s.song().and_then(|song| song.folder());
    let mut head = row()
        .key("practice-header")
        .w_full()
        .gap(10.0)
        .items_center()
        .child(dot(p.teal).w(8.0).h(8.0))
        .child(
            text(title)
                .font(p.t(type_::TITLE))
                .color(p.text)
                .truncate()
                .max_w((win_w - 560.0).max(120.0)),
        );
    if let Some(folder) = folder.filter(|_| win_w >= 1000.0) {
        head = head.child(
            el().px(7.0)
                .py(2.0)
                .radius(5.0)
                .fill(Color::WHITE.alpha(0.05))
                .border(1.0, Color::WHITE.alpha(0.05))
                .child(text(folder).font(p.t(type_::MONO_CAPTION)).color(p.subtle)),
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
                    text(t!("Bucle: %{a}–%{b}", a = timecode(a), b = timecode(b)))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(if s.looping { p.text } else { p.muted }),
                ),
        );
    }
    head = head.child(mode_switch(s, p));
    if s.song().is_some_and(library::Song::has_video) {
        let on = s.video_on;
        head = head.child(
            el().key("video-toggle")
                .role("button")
                .label(t!("Mostrar u ocultar la pista de vídeo"))
                .checked(on)
                .px(8.0)
                .py(4.0)
                .gap(5.0)
                .items_center()
                .radius(6.0)
                .fill(if on { p.accent.alpha(0.18) } else { p.panel })
                .border(1.0, if on { p.accent.alpha(0.5) } else { p.line })
                .hover_fill(if on { p.accent.alpha(0.28) } else { p.card })
                .on_press(|s: &mut State| s.toggle_video())
                .child(line_icon(if on { p.link } else { p.muted }, ICON_VIDEO))
                .child(
                    text(t!("Vídeo"))
                        .font(p.t(type_::LABEL))
                        .color(if on { p.link } else { p.text }),
                ),
        );
    }
    head = head.child(
        el().key("separate-stems")
            .role("button")
            .label(t!("Separar stems…"))
            .px(10.0)
            .py(5.0)
            .radius(7.0)
            .fill(p.panel)
            .border(1.0, p.line)
            .hover_fill(p.card)
            .on_press(|s: &mut State| s.stems.open())
            .child(text(t!("Separar stems…")).font(p.t(type_::LABEL)).color(p.text)),
    );
    head
}

/// A few seconds of "what just happened", under the header.
pub(crate) fn notice(s: &State, p: &Pal) -> El {
    let Some((msg, _)) = &s.notice else {
        return el();
    };
    row()
        .key("notice")
        .role("status")
        .label(msg.clone())
        .anchored("practice-header", Side::Bottom, Align::End, 8.0)
        .px(11.0)
        .py(6.0)
        .gap(7.0)
        .items_center()
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.accent.alpha(0.45))
        .child(dot(p.teal).w(7.0).h(7.0))
        .child(text(msg.clone()).font(p.t(type_::LABEL)).color(p.text))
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
            s.drag_moved = false;
            s.press_seek = false;
            // a double press picks the fragment under it and puts the cursor back where the
            // click run started, so picking does not also scrub
            if d.clicks >= 2 {
                s.drag_edge = None;
                s.drag_from = None;
                s.press_seek = true;
                match s.fragment_at(p) {
                    Some(i) => {
                        s.seek(s.press_head);
                        s.select_fragment(i, tx);
                    }
                    None => s.seek(p),
                }
                return;
            }
            s.press_head = s.playhead;
            // near an edge of the selection: move that edge, do not start a new one
            let edge = match (s.a, s.b) {
                (Some(a), Some(b)) if (p - a).abs() <= tol && (p - a).abs() <= (p - b).abs() => {
                    Some(false)
                }
                (Some(_), Some(b)) if (p - b).abs() <= tol => Some(true),
                _ => None,
            };
            s.drag_edge = edge;
            // the selection is only replaced once the pointer really moves, so a click on a band
            // does not blink it away
            s.drag_from = (edge.is_none()).then_some(p);
        }
        Phase::Move => {
            let p = at(d.x);
            s.drag_moved = true;
            match s.drag_edge {
                Some(edge_b) => s.move_selection_edge(edge_b, p),
                None => {
                    let from = s.drag_from.unwrap_or(p);
                    s.a = Some(from.min(p));
                    s.b = Some(from.max(p));
                }
            }
        }
        Phase::Up => {
            let grabbed = s.drag_edge.take().is_some();
            let press = s.drag_from.take();
            let moved = std::mem::replace(&mut s.drag_moved, false);
            let seeked = std::mem::replace(&mut s.press_seek, false);
            if seeked {
                return;
            }
            if grabbed {
                s.lib.save();
                s.sync_engine();
                return;
            }
            let span = match (s.a, s.b) {
                (Some(a), Some(b)) => b - a,
                _ => 0.0,
            };
            if !moved || span < 0.15 {
                // a click, not a drag: drop the degenerate selection and jump there, even
                // mid-playback, like any player's scrub bar
                s.a = None;
                s.b = None;
                s.close_draft();
                s.seek(press.unwrap_or(s.playhead));
                s.sync_engine();
                return;
            }
            // a fresh stretch asks for a name right where it was drawn
            s.open_draft();
            s.sync_engine();
        }
    }
}

pub(crate) fn mini(p: &Pal, key: impl Into<String>, glyph: &str, name: &str) -> El {
    el().key(key)
        .role("button")
        .label(name.to_string())
        .w(18.0)
        .h(18.0)
        .center()
        .radius(3.0)
        .hover_fill(p.card)
        .child(
            text(glyph.to_string())
                .font(p.t(type_::MONO_CAPTION))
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
                .font(p.t(type_::MONO_CAPTION))
                .color(p.link),
        )
}

pub(crate) fn transport(s: &State, p: &Pal) -> El {
    let play_label = if s.playing { t!("Pausa") } else { t!("Reproducir") };
    let glyph = if s.playing { "❚❚" } else { "▶" };
    // every control is a direct child: nested rows get laid out at the wrong y here
    let center = vec![
        outlined(p, "home", "⏮").on_press(|s: &mut State| {
            let from = s.region().map_or(0.0, |r| r.0);
            s.seek(from);
        }),
        outlined(p, "skip-back", "-5s").on_press(|s: &mut State| s.skip(-5.0)),
        primary(p, "play", format!("{glyph}  {play_label}"))
            .on_press(|s: &mut State| s.play_pause()),
        outlined(p, "skip-fwd", "+5s").on_press(|s: &mut State| s.skip(5.0)),
    ];
    let tool = |key: &'static str, label: &str, glyph: &'static str, color: Color| {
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
            .child(text(glyph).font(p.t(type_::LABEL)).color(color))
    };
    let cut_key = tool("cut", &t!("Cortar el fragmento en el cursor"), "✂", p.text);
    let cut_key = if s.fragment_at_cursor().is_some() {
        cut_key.on_press(|s: &mut State| s.cut_at_cursor())
    } else {
        cut_key.disabled(true)
    };
    let loop_key = el()
        .key("loop")
        .role("button")
        .label(t!("Bucle A-B"))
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
        ab(p, "set-a", "A", false, &t!("Marcar el punto A en el cursor")),
        ab(p, "set-b", "B", true, &t!("Marcar el punto B en el cursor")),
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
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.text),
                )
                .child(text("/").font(p.t(type_::MONO_CAPTION)).color(p.subtle))
                .child(
                    text(timecode(s.duration()))
                        .font(p.t(type_::MONO_CAPTION))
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
                        .font(p.t(type_::MONO_CAPTION))
                        .color(if on { p.on_accent } else { p.muted }),
                )
        })
        .collect();
    let metro = el()
        .key("metro")
        .role("button")
        .label(t!("Metrónomo"))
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
        .label(t!("Compás"))
        .px(10.0)
        .py(5.0)
        .radius(7.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .on_press(|s: &mut State| s.cycle_beat())
        .child(
            text(format!("{}/4", s.beat))
                .font(p.t(type_::BODY))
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
                flat(p, "bpm", format!("{:.0} BPM", s.bpm))
                    .on_press(|s: &mut State| s.set_bpm(120.0)),
                flat(p, "bpm-up", "+").on_press(|s: &mut State| s.set_bpm(s.bpm + 4.0)),
            ],
        ))
        .child(beats)
        .child(group(
            p,
            vec![
                flat(p, "gap-down", "−").on_press(|s: &mut State| s.set_gap(s.gap - 0.5)),
                flat(p, "gap", format!("{} s", s.gap)).on_press(|s: &mut State| s.set_gap(0.0)),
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
    let bottom = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0))
        .child(text(t!("VELOCIDAD")).font(p.t(type_::SECTION)).color(p.muted))
        .child(group(p, chips))
        .child(group(
            p,
            vec![
                flat(p, "slower", "−").on_press(|s: &mut State| s.set_speed(s.speed - 0.05)),
                flat(p, "speed", format!("{:.2}×", s.speed))
                    .on_press(|s: &mut State| s.set_speed(1.0)),
                flat(p, "faster", "+").on_press(|s: &mut State| s.set_speed(s.speed + 0.05)),
            ],
        ))
        .child(
            el().key("speed-reset")
                .role("button")
                .label(t!("Volver a 1.00×"))
                .px(4.0)
                .py(2.0)
                .radius(4.0)
                .hover_fill(p.card)
                .on_press(|s: &mut State| s.set_speed(1.0))
                .child(text("↺").font(p.t(type_::BODY)).color(p.muted)),
        )
        .child(stems_button(s, p));
    col()
        .w_full()
        .px(10.0)
        .py(9.0)
        .gap(8.0)
        .radius(10.0)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(row_body)
        .child(bottom)
}

/// The way into phase 2: the install dialog, or the separation picker once ready.
pub(crate) fn stems_button(s: &State, p: &Pal) -> El {
    let ready = s.stems.installed();
    el().key("stems")
        .role("button")
        .label(t!("Stems"))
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
        .child(text(t!("Stems")).font(p.t(type_::LABEL)).color(p.text))
}
