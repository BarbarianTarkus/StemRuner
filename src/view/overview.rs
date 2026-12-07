use super::*;

/// The overview: channel layout on the left, the whole song with its fragments and zoom.
pub(crate) fn overview(s: &State, p: &Pal, dark: bool, win_w: f32) -> El {
    let (start, span) = s.view_range();
    let frags = overview_frags(s, dark);
    row()
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(10.0)
        .items_start()
        .child(overview_gutter(s, p, win_w))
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
                        .child(overview_legend(p, &frags, win_w))
                        .child(el().grow(1.0))
                        .child(overview_zoom(s, p)),
                )
                .child(overview_nav(s, p, &frags))
                .child(overview_ruler(p, start, span)),
        )
}

/// `(start, end, colour, name)` of every fragment, for the overview bands.
pub(crate) fn overview_frags(s: &State, dark: bool) -> Vec<(f64, f64, Color, String)> {
    s.song()
        .map(|song| {
            song.fragments
                .iter()
                .enumerate()
                .map(|(i, f)| (f.a, f.b, tok::accent(i + 1, dark), f.name.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// Left column: layout switch and waveform mode, or the clear-mute/solo action in multitrack.
pub(crate) fn overview_gutter(s: &State, p: &Pal, win_w: f32) -> El {
    let width = if win_w < 1000.0 { 160.0 } else { 180.0 };
    let mut gutter = col()
        .w(width)
        .min_w(width)
        .py(1.0)
        .gap(6.0)
        .child(text(t!("CANALES · AUDIO")).font(p.t(type_::SECTION)).color(p.muted));
    if s.multi {
        gutter = gutter.child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text(t!("Limpiar S/M"))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.subtle),
                )
                .child(
                    el().key("clear-lane")
                        .role("button")
                        .label(t!("Quitar mute y solo de todos los carriles"))
                        .px(7.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(p.card)
                        .border(1.0, p.line)
                        .hover_fill(p.group)
                        .on_press(|s: &mut State| s.clear_lane_mix())
                        .child(text(t!("Limpiar")).font(p.t(type_::LABEL)).color(p.text)),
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
    gutter.child(wave_switch(s, p))
}

/// The waveform view modes: peaks, RMS core or the true min/max.
fn wave_switch(s: &State, p: &Pal) -> El {
    let modes: [(settings::WaveMode, &str, String); 3] = [
        (settings::WaveMode::Peaks, "wave-peaks", t!("Picos").to_string()),
        (settings::WaveMode::Rms, "wave-rms", "RMS".to_string()),
        (settings::WaveMode::Detail, "wave-detail", t!("Detalle").to_string()),
    ];
    let mut group = row()
        .key("wave-switch")
        .role("group")
        .label(t!("Vista de la onda"))
        .padding(2.0)
        .gap(2.0)
        .radius(6.0)
        .fill(p.group)
        .border(1.0, p.line);
    for (mode, key, label) in modes {
        group = group.child(
            seg(p, key, label, s.wave_mode == mode, true)
                .on_press(move |s: &mut State| s.set_wave_mode(mode)),
        );
    }
    col()
        .gap(4.0)
        .child(text(t!("ONDA")).font(p.t(type_::SECTION)).color(p.muted))
        .child(group)
}

pub(crate) fn overview_legend(
    p: &Pal,
    frags: &[(f64, f64, Color, String)],
    win_w: f32,
) -> El {
    let take = if win_w < 1100.0 { 3 } else { 6 };
    let legend: Vec<El> = frags
        .iter()
        .take(take)
        .map(|(_, _, color, name)| {
            row()
                .gap(4.0)
                .items_center()
                .child(dot(*color).w(6.0).h(6.0))
                .child(
                    text(name.clone())
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .truncate()
                        .max_w(110.0),
                )
        })
        .collect();
    let mut legend_row = row().gap(10.0).items_center().children(legend);
    if frags.is_empty() {
        legend_row = legend_row.child(
            text(t!("Marca A-B para guardar un fragmento"))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle),
        );
    }
    legend_row
}

pub(crate) fn overview_zoom(s: &State, p: &Pal) -> El {
    row()
        .padding(2.0)
        .gap(2.0)
        .items_center()
        .radius(6.0)
        .fill(p.deep)
        .border(1.0, Color::WHITE.alpha(0.05))
        .child(
            mini(p, "zoom-out", "−", &t!("Alejar la onda")).on_press(|s: &mut State| {
                let (start, span) = s.view_range();
                s.zoom_at(1.0 / 1.6, start + span * 0.5);
            }),
        )
        .child(
            el().key("zoom")
                .role("button")
                .label(t!("Volver a la canción entera"))
                .px(4.0)
                .py(2.0)
                .radius(3.0)
                .hover_fill(p.card)
                .on_press(|s: &mut State| s.reset_view())
                .child(
                    text(format!("{:.1}×", s.zoom))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.text),
                ),
        )
        .child(
            mini(p, "zoom-in", "+", &t!("Acercar la onda")).on_press(|s: &mut State| {
                let (start, span) = s.view_range();
                s.zoom_at(1.6, start + span * 0.5);
            }),
        )
}

/// The whole-song minimap: wave, fragment bands, view window and playhead.
pub(crate) fn overview_nav(s: &State, p: &Pal, frags: &[(f64, f64, Color, String)]) -> El {
    let mut nav = el()
        .w_full()
        .h(20.0)
        .radius(5.0)
        .clip_rounded(5.0)
        .fill(p.deep)
        .border(1.0, Color::WHITE.alpha(0.05));
    let d = s.duration();
    let source = s
        .clip
        .as_ref()
        .map(|c| (c.wave.clone(), c.samples.clone(), c.frames(), c.channels));
    if d > 0.0 {
        let frag_bands: Vec<(f64, f64, Color)> =
            frags.iter().map(|(a, b, c, _)| (*a, *b, *c)).collect();
        let (start, span) = s.view_range();
        let accent = p.accent;
        let wave_color = p.subtle;
        let head_t = s.playhead;
        nav = nav
            .key("wave-nav")
            .role("slider")
            .label(t!("Vista de la onda: arrastra para moverte"))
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
                    if let Some((wave, samples, frames, ch)) = &source {
                        let scale = (mid - 2.0).max(0.5);
                        let k = if wave.peak > 1e-6 {
                            1.0 / wave.peak
                        } else {
                            0.0
                        };
                        let cols =
                            columns(wave, samples, *ch, None, *frames, 0.0, *frames as f64, cols);
                        for (i, col) in cols.iter().enumerate() {
                            let level = col.min.abs().max(col.max.abs());
                            let half = (level * k).clamp(0.0, 1.0) * scale;
                            let x = i as f32 + 0.5;
                            shape = shape.line(
                                [x, mid - half.max(0.5)],
                                [x, mid + half.max(0.5)],
                                1.0,
                                LineCap::Butt,
                                wave_color,
                            );
                        }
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
    nav
}

pub(crate) fn overview_ruler(p: &Pal, start: f64, span: f64) -> El {
    row()
        .w_full()
        .gap(0.0)
        .items_center()
        .child(
            text(timecode(start))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle),
        )
        .child(el().grow(1.0))
        .child(
            text(timecode(start + span * 0.5))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle),
        )
        .child(el().grow(1.0))
        .child(
            text(timecode(start + span))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle),
        )
}
