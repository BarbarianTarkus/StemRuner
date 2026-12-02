//! The whole window: song list, waveform with A-B selection, transport, fragments strip, settings.

use std::sync::Arc;

use rune::tok::{self, type_};
use rune::{
    Cursor, Cx, Color, Drag, El, LineCap, Phase, PointerButton, ScrollSpec, Shape, Tx, WheelEvent,
    canvas_with,
    col, el, row, text, text_input,
};

use crate::library;
use crate::settings;
use crate::{Filter, State};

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
        .child(sidebar(s, &p))
        .child(main_col(s, &p, dark));
    if s.show_settings {
        root = root.child(settings_panel(s, &p));
    }
    if s.drop_hot {
        root = root.child(
            el()
                .absolute(0.0, 0.0)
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
    el()
        .key(key)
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
    el()
        .key(key)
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
    el()
        .key(key)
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
    el()
        .px(7.0)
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
    el()
        .key(filter.key())
        .role("button")
        .label(filter.label())
        .px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(if on { p.text.alpha(0.10) } else { Color::TRANSPARENT })
        .border(1.0, if on { p.line } else { Color::TRANSPARENT })
        .hover_fill(p.card)
        .on_press(move |s: &mut State| s.set_filter(filter))
        .child(text(filter.label()).font(type_::SECTION).color(if on { p.text } else { p.muted }))
}

fn tag_chip(p: &Pal, key: impl Into<String>, label: &str, on: bool) -> El {
    el()
        .key(key)
        .role("button")
        .label(label)
        .px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(if on { p.text.alpha(0.10) } else { Color::TRANSPARENT })
        .border(1.0, if on { p.line } else { Color::TRANSPARENT })
        .hover_fill(p.card)
        .child(text(label.to_string()).font(type_::SECTION).color(if on { p.text } else { p.muted }))
}

fn sidebar(s: &State, p: &Pal) -> El {
    let songs: Vec<El> = s
        .visible()
        .into_iter()
        .map(|i| {
            let song = &s.lib.songs[i];
            let selected = s.index == Some(i);
            let title = song.name();
            let count = match song.fragments.len() {
                0 => "sin fragmentos".to_string(),
                1 => "1 fragmento".to_string(),
                n => format!("{n} fragmentos"),
            };
            let mut meta = row().w_full().gap(8.0).items_center().child(
                text(song.folder().unwrap_or_default())
                    .font(type_::MONO_CAPTION)
                    .color(p.muted)
                    .truncate(),
            );
            meta = meta.child(el().grow(1.0));
            if let Some(secs) = song.secs {
                meta = meta.child(text(minutes(secs)).font(type_::MONO_CAPTION).color(p.muted));
            }
            let count_color = if song.fragments.is_empty() { p.muted } else { p.accent };
            let date = library::date_label(song.added);
            let mut foot = row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(dot(count_color.alpha(0.85)))
                .child(text(count).font(type_::MONO_CAPTION).color(count_color));
            if !date.is_empty() {
                foot = foot
                    .child(el().grow(1.0))
                    .child(text(date).font(type_::MONO_CAPTION).color(p.muted));
            }
            el()
                .key(format!("song-{i}"))
                .role("button")
                .label(title.clone())
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(8.0)
                .fill(if selected { p.accent.alpha(0.10) } else { Color::TRANSPARENT })
                .border(1.0, if selected { p.accent.alpha(0.55) } else { Color::TRANSPARENT })
                .hover_fill(p.group)
                .on_press(move |s: &mut State| s.select(i))
                .child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .child(text(title).font(type_::TITLE).color(p.text).truncate())
                        .child(meta)
                        .child(el().w_full().h(1.0).fill(p.line))
                        .child(foot),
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

    col()
        .w(280.0)
        .h_full()
        .padding(16.0)
        .gap(10.0)
        .fill(p.panel)
        .child(text("CANCIONES").font(type_::SECTION).color(p.muted))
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
        .child(col().w_full().gap(4.0)
            .child(row().w_full().gap(4.0).children(filters(&[Filter::All, Filter::Fragments], s)))
            .child(row().w_full().gap(4.0).children(filters(&[Filter::Artist, Filter::Date], s))))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(2.0)
                .scroll(ScrollSpec::default())
                .children(songs),
        )
        .child(el().w_full().h(1.0).fill(p.line))
        .child(
            row()
                .key("settings-open")
                .role("button")
                .label("Atajos…")
                .w_full()
                .py(4.0)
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

fn waveform_block(s: &State, p: &Pal, dark: bool) -> El {
    col()
        .w_full()
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(navigator(s, p))
        .child(el().w_full().h(1.0).fill(p.line))
        .child(waveform(s, p, dark))
        .child(el().w_full().h(1.0).fill(p.line))
        .child(transport(s, p))
}

fn main_col(s: &State, p: &Pal, dark: bool) -> El {
    let mut root = col().h_full().grow(1.0).min_w(0.0).padding(20.0).gap(12.0);
    if s.clip.is_none() {
        root = root.child(empty(s, p, dark));
        if !s.status.is_empty() {
            root = root.child(text(s.status.clone()).font(type_::LABEL).color(p.muted));
        }
        return root;
    }
    root = root
        .child(header(s, p, dark))
        .child(waveform_block(s, p, dark))
        .child(practice(s, p))
        .child(save_row(s, p))
        .child(strip(s, p, dark));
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
        .child(text("Todavía no hay canciones").font(type_::TITLE).color(p.text))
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

fn header(s: &State, p: &Pal, dark: bool) -> El {
    let _ = dark;
    let title = s.song().map_or_else(|| "Sin canción".to_string(), |song| song.name());
    let folder = s.song().and_then(|song| song.folder());
    let mut head = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(dot(p.teal).w(8.0).h(8.0))
        .child(text(title).font(type_::TITLE).color(p.text));
    if let Some(folder) = folder {
        head = head.child(
            el()
                .px(7.0)
                .py(2.0)
                .radius(5.0)
                .fill(Color::WHITE.alpha(0.05))
                .border(1.0, Color::WHITE.alpha(0.05))
                .child(text(folder).font(type_::MONO_CAPTION).color(p.subtle)),
        );
    }
    head = head.child(el().grow(1.0));
    if let (Some(a), Some(b)) = (s.a, s.b) {
        head = head.child(
            text(format!("A {}   B {}", timecode(a), timecode(b)))
                .font(type_::MONO_CAPTION)
                .color(p.muted),
        );
    }
    head.child(
        row()
            .px(10.0)
            .py(5.0)
            .gap(5.0)
            .items_center()
            .radius(7.0)
            .fill(p.panel)
            .border(1.0, p.line)
            .child(text(timecode(s.playhead)).font(type_::MONO_CAPTION).color(p.text))
            .child(text("/").font(type_::MONO_CAPTION).color(p.subtle))
            .child(text(timecode(s.duration())).font(type_::MONO_CAPTION).color(p.muted)),
    )
}

fn waveform(s: &State, p: &Pal, dark: bool) -> El {
    let (start, span) = s.view_range();
    let (a, b) = (s.a, s.b);
    let head = s.playhead;
    let wave = p.text.alpha(0.65);
    let accent = p.accent;
    let (samples, frames, gain, rate) = match &s.clip {
        Some(c) => (c.samples.clone(), c.frames(), c.gain, c.sample_rate as f64),
        None => (Arc::new(Vec::new()), 0, 1.0, 44_100.0),
    };
    // saved fragments, the same colours as their cards in the strip below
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
    let wave_w = s.wave_w;
    let span_min = span.max(1e-9);
    let bands = frags.clone();

    let build = move |size: [f32; 2], _scale: f32| {
        let (w, h) = (size[0], size[1]);
        let mut shape = Shape::new();
        if w <= 0.0 || h <= 0.0 || span <= 0.0 {
            return shape;
        }
        let x_of = |t: f64| (((t - start) / span_min) as f32 * w).clamp(0.0, w);
        let mid = h * 0.5;
        shape = shape.line([0.0, mid], [w, mid], 0.5, LineCap::Butt, wave.alpha(0.3));

        for (fa, fb, color, _) in &bands {
            let (x0, x1) = (x_of(*fa), x_of(*fb));
            if x1 - x0 < 1.0 {
                continue;
            }
            shape = shape.fill(vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]], color.alpha(0.18));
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
                    peak = peak.max(samples[i * 2].abs()).max(samples[i * 2 + 1].abs());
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
                shape = shape.fill(vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]], accent.alpha(0.30));
                shape = shape.rounded_rect([x0 - 3.0, 0.0, 6.0, 16.0], 3.0, accent);
                shape = shape.rounded_rect([x1 - 3.0, h - 16.0, 6.0, 16.0], 3.0, accent);
                shape = shape.line([x0, 0.0], [x0, h], 2.0, LineCap::Butt, accent);
                shape = shape.line([x1, 0.0], [x1, h], 2.0, LineCap::Butt, accent);
            }
        }
        let x = x_of(head);
        shape = shape.rounded_rect([x - 4.0, 0.0, 8.0, 8.0], 4.0, Color::WHITE);
        shape.line([x, 0.0], [x, h], 2.0, LineCap::Butt, Color::WHITE)
    };

    let mut wave_el = el()
        .key("waveform")
        .role("group")
        .label("Forma de onda: arrastra para marcar A-B, rueda para acercar, Mayús+rueda para mover")
        .w_full()
        .h(165.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(p.card)
        .on_layout_tx(|s: &mut State, r: [f32; 4], _tx: &mut Tx| s.wave_w = r[2])
        .on_wheel(|s: &mut State, e: WheelEvent, _tx: &mut Tx| {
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
        })
        .pointer_buttons([PointerButton::Middle])
        .on_drag(|s: &mut State, d: &mut Drag, tx: &mut Tx| {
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
                        Some(true) => {
                            if let Some(a) = s.a {
                                s.b = Some(p.max(a + 0.02));
                            }
                        }
                        Some(false) => {
                            if let Some(b) = s.b {
                                s.a = Some(p.min(b - 0.02));
                            }
                        }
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
                    let (Some(a), Some(b)) = (s.a, s.b) else { return };
                    if b - a < 0.15 {
                        s.a = None;
                        s.b = None;
                        if !s.playing {
                            s.seek(a);
                        }
                    }
                    s.sync_engine();
                }
            }
        })
        .child(canvas_with(build).w_full().h_full());

    // the two ends of the selection, as wide, resizable strips that also change the cursor
    if wave_w > 0.0 && span > 0.0 {
        let grab = |key: String, at: f64, edge_b: bool, label: &str| {
            let x = ((at - start) / span_min) as f32 * wave_w;
            el()
                .key(key)
                .role("slider")
                .label(label.to_string())
                .absolute(x - 7.0, 0.0)
                .w(14.0)
                .h(165.0)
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
                                if edge_b {
                                    if let Some(a) = s.a {
                                        s.b = Some(p.max(a + 0.02));
                                    }
                                } else if let Some(b) = s.b {
                                    s.a = Some(p.clamp(0.0, b - 0.02));
                                }
                            }
                        }
                        Phase::Up => {
                            s.drag_from = None;
                            s.sync_engine();
                        }
                    }
                })
        };
        if let (Some(a), Some(b)) = (a, b) {
            wave_el = wave_el.child(grab("handle-a".into(), a, false, "Mover el inicio A"));
            wave_el = wave_el.child(grab("handle-b".into(), b, true, "Mover el final B"));
        }
    }

    // a name over each fragment wide enough to carry one
    if wave_w > 0.0 && span > 0.0 {
        for (i, (fa, fb, color, name)) in frags.iter().enumerate() {
            let x0 = ((fa - start) / span_min) as f32 * wave_w;
            let x1 = ((fb - start) / span_min) as f32 * wave_w;
            let band_w = x1 - x0;
            if band_w < 26.0 || x1 < 0.0 || x0 > wave_w {
                continue;
            }
            let label: String = name.chars().take(24).collect();
            // rough text width, enough to sit the chip in the middle of the band
            let est = label.chars().count() as f32 * 6.6 + 14.0;
            let left = x0.max(0.0) + ((band_w - est) * 0.5).max(3.0);
            wave_el = wave_el.child(
                el()
                    .key(format!("wave-label-{i}"))
                    .absolute(left, 10.0)
                    .max_w(band_w - 6.0)
                    .px(7.0)
                    .py(2.0)
                    .radius(6.0)
                    .fill(color.alpha(0.92))
                    .child(text(label).font(type_::MONO_CAPTION).color(Color::WHITE)),
            );
        }
    }
    // A and B tags over the edges, and the file's format in a corner
    if wave_w > 0.0 && span > 0.0 {
        let tag = |key: &str, label: &str, x: f32| {
            el()
                .key(key.to_string())
                .absolute(x.clamp(2.0, (wave_w - 20.0).max(2.0)), 6.0)
                .px(4.0)
                .py(1.0)
                .radius(3.0)
                .fill(p.accent)
                .child(text(label.to_string()).font(type_::SECTION).color(Color::WHITE))
        };
        if let (Some(a), Some(b)) = (a, b) {
            let xa = ((a - start) / span_min) as f32 * wave_w;
            let xb = ((b - start) / span_min) as f32 * wave_w;
            wave_el = wave_el.child(tag("marker-a", "A", xa + 4.0));
            wave_el = wave_el.child(tag("marker-b", "B", xb - 20.0));
        }
        if let Some(clip) = &s.clip {
            let spec = format!("CH 1-2 · {:.1} kHz", clip.sample_rate as f64 / 1000.0);
            wave_el = wave_el.child(
                el()
                    .absolute(9.0, 148.0)
                    .child(text(spec).font(type_::MONO_CAPTION).color(p.subtle)),
            );
        }
    }
    wave_el
}

fn mini(p: &Pal, key: &str, glyph: &str, name: &str) -> El {
    el()
        .key(key.to_string())
        .role("button")
        .label(name.to_string())
        .w(18.0)
        .h(18.0)
        .center()
        .radius(3.0)
        .hover_fill(p.card)
        .child(text(glyph.to_string()).font(type_::MONO_CAPTION).color(p.muted))
}

fn navigator(s: &State, p: &Pal) -> El {
    let d = s.duration();
    let (start, span) = s.view_range();
    let peers = s.clip.as_ref().map(|c| c.peaks.clone()).unwrap_or_default();
    let frags: Vec<(f64, f64, Color)> = s
        .song()
        .map(|song| {
            song.fragments
                .iter()
                .enumerate()
                .map(|(i, f)| (f.a, f.b, tok::accent(i + 1, true)))
                .collect()
        })
        .unwrap_or_default();
    let accent = p.accent;
    let wave = p.subtle;
    let buckets = peers.len().max(1) as f64;
    let head_t = s.playhead;

    let zoom = row()
        .padding(2.0)
        .gap(2.0)
        .items_center()
        .radius(6.0)
        .fill(p.deep)
        .border(1.0, Color::WHITE.alpha(0.05))
        .child(mini(p, "zoom-out", "−", "Alejar la onda").on_press(|s: &mut State| {
            let (start, span) = s.view_range();
            s.zoom_at(1.0 / 1.6, start + span * 0.5);
        }))
        .child(
            el()
                .key("zoom")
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
        .child(mini(p, "zoom-in", "+", "Acercar la onda").on_press(|s: &mut State| {
            let (start, span) = s.view_range();
            s.zoom_at(1.6, start + span * 0.5);
        }));

    let head = row()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(text("VISTA GENERAL · NAVEGACIÓN").font(type_::SECTION).color(p.muted))
        .child(el().grow(1.0))
        .child(zoom)
        .child(
            text(format!("{} — {}", timecode(start), timecode(start + span)))
                .font(type_::MONO_CAPTION)
                .color(p.muted),
        );

    let mut body = el()
        .w_full()
        .h(26.0)
        .radius(5.0)
        .clip_rounded(5.0)
        .fill(p.deep)
        .border(1.0, Color::WHITE.alpha(0.05));
    if d > 0.0 {
        body = body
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
                        shape = shape.line([x, mid - half], [x, mid + half], 1.0, LineCap::Butt, wave);
                    }
                    for (fa, fb, color) in &frags {
                        let x0 = (*fa / d) as f32 * w;
                        let x1 = (*fb / d) as f32 * w;
                        shape = shape.fill(vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]], color.alpha(0.35));
                    }
                    let x0 = (start / d) as f32 * w;
                    let x1 = ((start + span) / d) as f32 * w;
                    shape = shape.rounded_rect([x0, 0.0, (x1 - x0).max(2.0), h], 3.0, accent.alpha(0.18));
                    shape = shape.line([x0, 0.0], [x0, h], 1.5, LineCap::Butt, accent);
                    shape = shape.line([x1, 0.0], [x1, h], 1.5, LineCap::Butt, accent.alpha(0.7));
                    let xh = (head_t / d) as f32 * w;
                    shape.line([xh, 0.0], [xh, h], 1.0, LineCap::Butt, Color::WHITE.alpha(0.7))
                })
                .w_full()
                .h_full(),
            );
    }
    col()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(6.0)
        .child(head)
        .child(body)
}

fn ab(p: &Pal, key: &str, label: &'static str, name: &str) -> El {
    el()
        .key(key.to_string())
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
        .child(text(label.to_string()).font(type_::MONO_CAPTION).color(p.accent))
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
    let right = vec![
        ab(p, "set-a", "A", "Marcar el punto A en el cursor"),
        ab(p, "set-b", "B", "Marcar el punto B en el cursor"),
        {
            let can = s.fragment_at_cursor().is_some();
            let cut = row()
                .key("cut")
                .role("button")
                .label("Cortar el fragmento en el cursor")
                .px(10.0)
                .py(6.0)
                .gap(6.0)
                .items_center()
                .radius(8.0)
                .fill(p.card)
                .border(1.0, p.line)
                .hover_fill(p.group)
                .press_fill(p.group)
                .child(text("✂").font(type_::LABEL).color(if can { p.text } else { p.subtle }))
                .child(
                    text("Cortar")
                        .font(type_::LABEL)
                        .color(if can { p.text } else { p.subtle }),
                );
            if can {
                cut.on_press(|s: &mut State| s.cut_at_cursor())
            } else {
                cut.disabled(true)
            }
        },
        row()
            .key("loop")
            .role("button")
            .label("Bucle A-B")
            .px(10.0)
            .py(6.0)
            .gap(6.0)
            .items_center()
            .radius(8.0)
            .fill(if s.looping { p.accent.alpha(0.22) } else { p.card })
            .border(1.0, if s.looping { p.accent.alpha(0.55) } else { p.line })
            .hover_fill(p.group)
            .press_fill(p.group)
            .on_press(|s: &mut State| s.toggle_loop())
            .child(dot(if s.looping { p.accent } else { p.muted.alpha(0.5) }))
            .child(
                text(if s.looping { "Bucle A-B activo" } else { "Bucle A-B" })
                    .font(type_::LABEL)
                    .color(p.text),
            ),
    ];
    let mut bar = row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .justify_center();
    if s.wave_w >= 700.0 {
        bar = bar.child(keycap(p, &s.settings.binding("play")));
    }
    for part in center {
        bar = bar.child(part);
    }
    bar = bar.child(el().w(12.0));
    for part in right {
        bar = bar.child(part);
    }
    bar
}

fn practice(s: &State, p: &Pal) -> El {
    let presets = [0.25f32, 0.5, 0.75, 0.9, 1.0, 1.25];
    let chips: Vec<El> = presets
        .iter()
        .map(|value| {
            let value = *value;
            let on = (s.speed - value).abs() < 0.005;
            el()
                .key(format!("preset-{}", (value * 100.0).round() as u32))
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
    let metro = row()
        .key("metro")
        .role("button")
        .label("Metrónomo")
        .px(10.0)
        .py(5.0)
        .gap(7.0)
        .items_center()
        .radius(7.0)
        .fill(if s.metro_on { p.accent.alpha(0.18) } else { p.card })
        .border(1.0, if s.metro_on { p.accent.alpha(0.5) } else { p.line })
        .hover_fill(p.group)
        .on_press(|s: &mut State| s.toggle_metro())
        .child(dot(if s.metro_on { p.accent } else { p.muted.alpha(0.6) }))
        .child(text("Metrónomo").font(type_::LABEL).color(p.text));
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
        .child(text(format!("{}/4", s.beat)).font(type_::BODY).color(p.text));

    col()
        .w_full()
        .gap(9.0)
        .px(10.0)
        .py(9.0)
        .radius(10.0)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text("VELOCIDAD DE PRÁCTICA (TONO PRESERVADO)")
                        .font(type_::SECTION)
                        .color(p.muted),
                )
                .child(el().grow(1.0))
                .child(
                    el()
                        .key("speed-reset")
                        .role("button")
                        .label("Volver a 1.00×")
                        .px(4.0)
                        .py(2.0)
                        .radius(4.0)
                        .hover_fill(p.card)
                        .on_press(|s: &mut State| s.set_speed(1.0))
                        .child(text("Restablecer 1.00×").font(type_::MONO_CAPTION).color(p.accent)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(group(p, chips))
                .child(el().grow(1.0))
                .child(group(
                    p,
                    vec![
                        flat(p, "slower", "−").on_press(|s: &mut State| s.set_speed(s.speed - 0.05)),
                        flat(p, "speed", &format!("{:.2}×", s.speed))
                            .on_press(|s: &mut State| s.set_speed(1.0)),
                        flat(p, "faster", "+").on_press(|s: &mut State| s.set_speed(s.speed + 0.05)),
                    ],
                )),
        )
        .child(el().w_full().h(1.0).fill(p.line))
        .child(
            row()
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
                        flat(p, "gap", &format!("{} s", s.gap))
                            .on_press(|s: &mut State| s.set_gap(0.0)),
                        flat(p, "gap-up", "+").on_press(|s: &mut State| s.set_gap(s.gap + 0.5)),
                    ],
                ))
                .child(el().grow(1.0))
                .child(if s.wave_w >= 780.0 {
                    text("Arrastra sobre la onda o usa A / B para marcar el bucle")
                        .font(type_::MONO_CAPTION)
                        .color(p.subtle)
                } else {
                    el()
                }),
        )
}

fn save_row(s: &State, p: &Pal) -> El {
    let can = s.a.zip(s.b).is_some_and(|(a, b)| b - a > 0.05);
    let save_label = if s.editing.is_some() { "Actualizar fragmento" } else { "Guardar fragmento" };
    let field = text_input(&s.edit, type_::BODY)
        .key("fragment-name")
        .label("Nombre del fragmento")
        .single_line()
        .w(240.0)
        .px(10.0)
        .py(8.0)
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("Nombre del nuevo fragmento.", p.muted)
        .on_edit(|s: &mut State| &mut s.edit);
    let save = if can {
        outlined(p, "save-fragment", &format!("＋  {save_label}"))
            .on_press(|s: &mut State| s.save_fragment())
    } else {
        outlined(p, "save-fragment", &format!("＋  {save_label}")).disabled(true)
    };
    let sel = match s.a.zip(s.b) {
        Some((a, b)) if b - a > 0.05 => {
            format!("Selección: {} – {}", timecode(a), timecode(b))
        }
        _ => "Selección: ninguna".to_string(),
    };
    let tag_field = text_input(&s.tag_edit, type_::BODY)
        .key("fragment-tags")
        .label("Etiquetas del fragmento")
        .single_line()
        .w(180.0)
        .px(10.0)
        .py(8.0)
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.line)
        .color(p.text)
        .placeholder("Etiquetas: intro, solo", p.muted)
        .on_edit(|s: &mut State| &mut s.tag_edit);
    let mut r = row().w_full().gap(8.0).items_center().child(field).child(tag_field).child(save);
    if s.editing.is_some() {
        r = r.child(outlined(p, "cancel-edit", "Cancelar").on_press(|s: &mut State| s.cancel_edit()));
    }
    col()
        .w_full()
        .gap(7.0)
        .padding(8.0)
        .radius(10.0)
        .fill(p.panel)
        .border(1.0, p.line)
        .child(r)
        .child(text(sel).font(type_::MONO_CAPTION).color(p.subtle))
}

fn icon(p: &Pal, key: impl Into<String>, glyph: &str, name: &str) -> El {
    el()
        .key(key)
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

fn tick(p: &Pal, key: impl Into<String>, on: bool, name: &str) -> El {
    el()
        .key(key)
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
        .child(text(if on { "✓" } else { "" }).font(type_::LABEL).color(Color::WHITE))
}

fn strip(s: &State, p: &Pal, dark: bool) -> El {
    let shown = s.frag_filter.clone();
    let items: Vec<El> = s
        .song()
        .map(|song| {
            song.fragments
                .iter()
                .enumerate()
                .filter(|(_, f)| match &shown {
                    Some(tag) => f.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)),
                    None => true,
                })
                .map(|(i, f)| {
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
                    let cut_at = s.playhead.clamp(f.a + 0.1, f.b - 0.1);
                    row()
                        .key(format!("frag-{i}"))
                        .role("button")
                        .label(name.clone())
                        .w_fit()
                        .px(12.0)
                        .py(9.0)
                        .gap(10.0)
                        .items_center()
                        .radius(10.0)
                        .fill(if s.editing == Some(i) { color.alpha(0.14) } else { p.card })
                        .border(1.0, color.alpha(0.4))
                        .hover_fill(color.alpha(0.18))
                        .on_press(move |s: &mut State| s.use_fragment(i))
                        .child(
                            tick(p, format!("join-{i}"), s.join_sel.contains(&i), "Incluir en el bucle unido")
                                .on_press(move |s: &mut State| s.toggle_join(i)),
                        )
                        .child(el().w(4.0).h(26.0).radius(2.0).fill(color))
                        .child(
                            col()
                                .gap(3.0)
                                .child(
                                    row()
                                        .gap(6.0)
                                        .items_center()
                                        .child(text(name).font(type_::TITLE).color(p.text))
                                        .children(badges),
                                )
                                .child(text(sub).font(type_::MONO_CAPTION).color(color.alpha(0.8))),
                        )
                        .child(icon(p, format!("play-{i}"), "▶", "Reproducir fragmento").on_press(
                            move |s: &mut State| {
                                s.use_fragment(i);
                                if !s.playing {
                                    s.play_pause();
                                }
                            },
                        ))
                        .child(
                            icon(p, format!("cut-{i}"), "✂", "Cortar el fragmento en el cursor")
                                .on_press(move |s: &mut State| s.split_fragment(i, cut_at)),
                        )
                        .child(
                            icon(p, format!("edit-{i}"), "✎", "Editar fragmento")
                                .on_press(move |s: &mut State| s.edit_fragment(i)),
                        )
                        .child(
                            icon(p, format!("del-{i}"), "×", "Eliminar fragmento")
                                .on_press(move |s: &mut State| s.remove_fragment(i)),
                        )
                })
                .collect()
        })
        .unwrap_or_default();

    let body = if items.is_empty() {
        row().child(
            text(match &s.frag_filter {
                Some(tag) => format!("Ningún fragmento con la etiqueta \"{tag}\"."),
                None => "Aún no hay fragmentos: marca A-B en la onda y guarda uno.".to_string(),
            })
            .font(type_::LABEL)
            .color(p.muted),
        )
    } else {
        row().w_full().gap(10.0).items_center().flex_wrap().children(items)
    };

    let count = s.song().map_or(0, |song| song.fragments.len());
    let mut head = row()
        .gap(8.0)
        .items_center()
        .child(text("FRAGMENTOS").font(type_::SECTION).color(p.muted))
        .child(
            el().px(6.0)
                .py(2.0)
                .radius(5.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(
                    text(format!("{count} guardados"))
                        .font(type_::MONO_CAPTION)
                        .color(p.muted),
                ),
        );
    if let Some((a, b)) = s.join_span()
        && s.join_sel.len() >= 2
    {
        head = head.child(
            row()
                .key("join-loop")
                .role("button")
                .label("Bucle unido de los fragmentos marcados")
                .px(9.0)
                .py(4.0)
                .gap(6.0)
                .items_center()
                .radius(7.0)
                .fill(p.accent.alpha(0.2))
                .border(1.0, p.accent.alpha(0.5))
                .hover_fill(p.accent.alpha(0.28))
                .on_press(|s: &mut State| s.play_joined())
                .child(text("▶").font(type_::MONO_CAPTION).color(p.accent))
                .child(
                    text(format!(
                        "Bucle unido ({}) · {}–{}",
                        s.join_sel.len(),
                        timecode(a),
                        timecode(b)
                    ))
                    .font(type_::MONO_CAPTION)
                    .color(p.text),
                ),
        );
    }

    // one chip per tag the song uses, plus the one that clears the filter
    let mut chips = vec![
        tag_chip(p, "frag-filter-all", "Todas", s.frag_filter.is_none())
            .on_press(|s: &mut State| s.frag_filter = None),
    ];
    for (i, tag) in s.fragment_tags().iter().enumerate() {
        let tag = tag.clone();
        let on = s.frag_filter.as_deref() == Some(tag.as_str());
        chips.push(
            tag_chip(p, format!("frag-filter-{i}"), &tag, on).on_press(move |s: &mut State| {
                s.frag_filter = if s.frag_filter.as_deref() == Some(tag.as_str()) {
                    None
                } else {
                    Some(tag.clone())
                };
            }),
        );
    }

    col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .justify_between()
                .flex_wrap()
                .child(head)
                .child(row().gap(6.0).items_center().children(chips)),
        )
        .child(body)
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
                    el()
                        .key(format!("bind-{action}"))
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
                        .child(
                            text(shown)
                                .font(type_::MONO_CAPTION)
                                .color(if capturing { Color::WHITE } else { p.text }),
                        ),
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
