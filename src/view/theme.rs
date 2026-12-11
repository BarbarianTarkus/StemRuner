use super::*;

/// The mock's 24×24 SVG paths, stroked with `line_icon`.
pub(crate) const ICON_METRONOME: &str = "M12 3v18M12 3l7 18H5L12 3ZM12 11l4-4";
pub(crate) const ICON_REPEAT: &str =
    "M17 2l4 4-4 4M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H3";
pub(crate) const ICON_TRASH: &str =
    "M3 6h18M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6M10 11v6M14 11v6";
pub(crate) const ICON_FOLDER: &str = "M3 7a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z";
pub(crate) const ICON_X: &str = "M6 6l12 12M6 18L18 6";
pub(crate) const ICON_MIN: &str = "M5 12h14";
pub(crate) const ICON_MAX: &str = "M5 5h14v14H5Z";
pub(crate) const ICON_RESTORE: &str = "M8 8h11v11H8ZM5 16V5h11";
pub(crate) const ICON_GRIP: &str = "M16 8l-8 8M20 12l-8 8";
pub(crate) const ICON_VIDEO: &str =
    "M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2ZM16 10l5-3v10l-5-3Z";

/// The one filled button: playing, closing a dialog.
pub(crate) fn primary(p: &Pal, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .px(14.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.accent)
        .hover_fill(p.accent.alpha(0.88))
        .press_fill(p.accent.alpha(0.76))
        .child(text(label).font(p.t(type_::BODY)).color(p.on_accent))
}

/// A button that is a border and a hover, like the mock's secondary actions.
pub(crate) fn outlined(p: &Pal, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .px(12.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .press_fill(p.group)
        .child(text(label).font(p.t(type_::BODY)).color(p.text))
}

/// A button with no background of its own, for inside a group.
pub(crate) fn flat(p: &Pal, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .px(9.0)
        .py(4.0)
        .radius(6.0)
        .hover_fill(p.line)
        .press_fill(p.line)
        .child(text(label).font(p.t(type_::BODY)).color(p.text))
}

/// The pill that holds a minus, a value and a plus, as in the mock.
pub(crate) fn group(p: &Pal, kids: Vec<El>) -> El {
    row()
        .gap(1.0)
        .padding(2.0)
        .radius(10.0)
        .fill(p.group)
        .items_center()
        .children(kids)
}

pub(crate) fn keycap(p: &Pal, label: impl Into<String>) -> El {
    el().px(7.0)
        .py(3.0)
        .radius(5.0)
        .fill(p.group)
        .border(1.0, p.line)
        .child(text(label).font(p.t(type_::MONO_CAPTION)).color(p.muted))
}

pub(crate) fn dot(color: Color) -> El {
    el().w(6.0).h(6.0).radius(3.0).fill(color)
}

pub(crate) fn chip(p: &Pal, filter: Filter, on: bool) -> El {
    el().key(filter.key())
        .role("button")
        .label(t!(filter.label()))
        .checked(on)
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
            text(t!(filter.label()))
                .font(p.t(type_::SECTION))
                .color(if on { p.text } else { p.muted }),
        )
}

pub(crate) fn tag_chip(p: &Pal, key: impl Into<String>, label: impl Into<String>, on: bool) -> El {
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .checked(on)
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
        .child(text(label.to_string()).font(p.t(type_::SECTION)).color(if on {
            p.text
        } else {
            p.muted
        }))
}

/// A two-option switch, e.g. Stereo | 5.1.
pub(crate) fn seg(p: &Pal, key: impl Into<String>, label: impl Into<String>, on: bool, enabled: bool) -> El {
    let label = label.into();
    let color = if on {
        p.accent
    } else if enabled {
        p.muted
    } else {
        p.subtle
    };
    let button = el()
        .key(key)
        .role("radio")
        .label(label.to_string())
        .checked(on)
        .px(7.0)
        .py(2.0)
        .radius(4.0)
        .fill(if on {
            p.accent.alpha(0.18)
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.card)
        .child(text(label.to_string()).font(p.t(type_::SECTION)).color(color));
    if enabled {
        button
    } else {
        button.disabled(true)
    }
}

/// The bar that appears over a list once rows are marked.
pub(crate) fn bulk_bar(p: &Pal, key: &str, label: String, actions: Vec<El>) -> El {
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
        .child(text(label).font(p.t(type_::MONO_CAPTION)).color(p.text))
        .child(el().grow(1.0))
        .children(actions)
}

pub(crate) fn timecode(secs: f64) -> String {
    let secs = secs.max(0.0);
    let m = (secs / 60.0).floor() as u64;
    let s = secs - m as f64 * 60.0;
    format!("{m}:{s:04.1}")
}

/// The short "4:24" the song list shows next to the fragment count.
pub(crate) fn minutes(secs: f64) -> String {
    let m = (secs / 60.0).floor() as u64;
    let s = (secs - m as f64 * 60.0).round() as u64;
    if s >= 60 {
        format!("{}:00", m + 1)
    } else {
        format!("{m}:{s:02}")
    }
}

pub(crate) fn icon(p: &Pal, key: impl Into<String>, glyph: &str, name: impl Into<String>) -> El {
    let name = name.into();
    el().key(key)
        .role("button")
        .label(name.clone())
        .w(26.0)
        .h(26.0)
        .center()
        .radius(6.0)
        .hover_fill(p.line)
        .press_fill(p.line)
        .child(text(glyph).font(p.t(type_::BODY)).color(p.muted))
}

/// A stroked 24×24 line icon, as in the mock's SVGs.
pub(crate) fn line_icon(color: Color, d: &'static str) -> El {
    canvas_with(move |_: [f32; 2], _: f32| {
        Shape::new()
            .stroke_svg(d, 1.8, LineCap::Round, color)
            .view_box(24.0, 24.0)
    })
    .w(14.0)
    .h(14.0)
}

/// The YouTube mark: a red rounded badge with a white play triangle.
pub(crate) fn youtube_mark(size: f32) -> El {
    canvas_with(|_: [f32; 2], _: f32| {
        Shape::new()
            .rounded_rect([2.0, 4.5, 20.0, 15.0], 4.5, c("#FF0000"))
            .fill([[9.5, 8.0], [17.0, 12.0], [9.5, 16.0]], Color::WHITE)
            .view_box(24.0, 24.0)
    })
    .w(size)
    .h(size)
}

/// The GitHub mark, for the official-repository link.
pub(crate) fn github_mark(size: f32, color: Color) -> El {
    const PATH: &str = "M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z";
    canvas_with(move |_: [f32; 2], _: f32| {
        Shape::new().fill_svg(PATH, color).view_box(16.0, 16.0)
    })
    .w(size)
    .h(size)
}

/// A bare icon button for list actions (clear, delete, merge).
pub(crate) fn bulk_icon(p: &Pal, key: impl Into<String>, d: &'static str, name: impl Into<String>) -> El {
    let name = name.into();
    el().key(key)
        .role("button")
        .label(name.clone())
        .w(24.0)
        .h(22.0)
        .center()
        .radius(5.0)
        .hover_fill(p.line)
        .press_fill(p.line)
        .child(line_icon(p.text, d))
}

pub(crate) fn tick(p: &Pal, key: impl Into<String>, on: bool, name: impl Into<String>) -> El {
    let name = name.into();
    el().key(key)
        .role("checkbox")
        .label(name.clone())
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
                .font(p.t(type_::LABEL))
                .color(p.on_accent),
        )
}

pub(crate) fn badge(p: &Pal, label: impl Into<String>, color: Color) -> El {
    let label = label.into();
    el().px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(color.alpha(0.14))
        .border(1.0, color.alpha(0.35))
        .child(text(label.to_string()).font(p.t(type_::SECTION)).color(color))
}

pub(crate) fn progress_bar(p: &Pal, frac: f32, h: f32) -> El {
    let frac = frac.clamp(0.0, 1.0);
    let mut bar = row()
        .role("progressbar")
        .label(t!("Progreso"))
        .range_value(frac as f64, 0.0, 1.0)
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

pub(crate) fn spec_row(p: &Pal, label: impl Into<String>, value: String, color: Color) -> El {
    let label = label.into();
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(text(label).font(p.t(type_::LABEL)).color(p.muted))
        .child(el().grow(1.0))
        .child(
            text(value)
                .font(p.t(type_::MONO_CAPTION))
                .color(color)
                .truncate(),
        )
}

pub(crate) fn menuitem(p: &Pal, key: &str, label: impl Into<String>, enabled: bool) -> El {
    let label = label.into();
    let color = if enabled { p.text } else { p.subtle };
    let item = el()
        .key(key)
        .role("menuitem")
        .label(label.clone())
        .w_full()
        .px(10.0)
        .py(7.0)
        .radius(7.0)
        .child(text(label).font(p.t(type_::BODY)).color(color));
    if enabled {
        item.hover_fill(p.group)
    } else {
        item.disabled(true)
    }
}
