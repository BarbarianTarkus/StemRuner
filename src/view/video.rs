//! A video song's pictures: docked above the tracks, or as a floating window over them.

use rune::SurfaceFit;

use super::*;

/// The docked panel. The splitter under it sets its height, and the buttons rest on hover.
pub(crate) fn video_dock(s: &State, p: &Pal) -> El {
    let Some(player) = &s.video else { return el() };
    let mut frame = el()
        .aspect_fit(16.0 / 9.0)
        .max_h((s.video_h - 16.0).max(40.0))
        .radius(8.0)
        .clip_rounded(8.0)
        .border(1.0, Color::WHITE.alpha(0.10))
        .fill(p.group)
        .video(player, SurfaceFit::Fit);
    // the buttons rest over the pictures, not beside them
    if s.video_hover {
        frame = frame.child(video_buttons(p));
    }
    el().key("video-panel")
        .role("group")
        .label(t!("Vídeo"))
        .w_full()
        .h(s.video_h)
        .padding(8.0)
        .center()
        .fill(p.deep)
        .on_hover_change(|s: &mut State, over, _tx: &mut Tx| s.video_hover = over)
        .child(frame)
}

/// The bar the pointer reveals over the video: detach it, or hide it.
fn video_buttons(p: &Pal) -> El {
    row()
        .key("video-buttons")
        .absolute(0.0, 0.0)
        .w_full()
        .h(34.0)
        .padding(6.0)
        .gap(4.0)
        .items_center()
        .justify_end()
        .child(video_button(p, "video-detach", t!("Desacoplar").to_string()).on_press(|s: &mut State| {
            s.set_video_float(true)
        }))
        .child(
            el().key("video-close")
                .role("button")
                .label(t!("Ocultar vídeo"))
                .w(24.0)
                .h(24.0)
                .center()
                .radius(6.0)
                .fill(Color::BLACK.alpha(0.65))
                .border(1.0, Color::WHITE.alpha(0.10))
                .hover_fill(p.group)
                .on_press(|s: &mut State| s.set_video_on(false))
                .child(line_icon(p.text, ICON_X)),
        )
}

/// The floating window: a title bar to drag it by, its own size, and the same pictures.
pub(crate) fn video_float(s: &State, p: &Pal, win_w: f32, win_h: f32) -> El {
    let Some(player) = &s.video else { return el() };
    let (w, h, x, y) = if s.video_max {
        (win_w - 16.0, win_h - 16.0, 8.0, 8.0)
    } else {
        let w = s.video_size.0.min((win_w - 16.0).max(240.0));
        let h = if s.video_min {
            30.0
        } else {
            s.video_size.1.min((win_h - 16.0).max(150.0))
        };
        let x = s.video_pos.0.min((win_w - w - 8.0).max(8.0));
        let y = s.video_pos.1.min((win_h - h - 8.0).max(8.0));
        (w, h, x, y)
    };
    let title = s.song().map_or_else(|| t!("Vídeo").to_string(), |song| {
        t!("Vídeo · %{title}", title = song.name()).to_string()
    });
    let (min_glyph, min_label) = if s.video_min {
        (ICON_RESTORE, t!("Restaurar el vídeo"))
    } else {
        (ICON_MIN, t!("Minimizar el vídeo"))
    };
    let (max_glyph, max_label) = if s.video_max {
        (ICON_RESTORE, t!("Restaurar el tamaño del vídeo"))
    } else {
        (ICON_MAX, t!("Maximizar el vídeo"))
    };
    let mut window = col()
        .key("video-float")
        .role("dialog")
        .label(title.clone())
        .absolute(x, y)
        .w(w)
        .h(h)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(p.card)
        .border(1.0, Color::WHITE.alpha(0.15))
        .child(
            row()
                .key("video-float-bar")
                .w_full()
                .h(30.0)
                .px(8.0)
                .gap(4.0)
                .items_center()
                .fill(p.panel)
                .cursor(if s.video_max || s.video_min {
                    Cursor::Default
                } else {
                    Cursor::Grab
                })
                .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
                    s.drag_video(d, VideoDrag::Move)
                })
                .child(line_icon(p.link, ICON_VIDEO))
                .child(
                    text(title.clone())
                        .font(p.t(type_::LABEL))
                        .color(p.text)
                        .truncate()
                        .grow(1.0),
                )
                .child(video_button(p, "video-dock", t!("Acoplar").to_string()).on_press(|s: &mut State| {
                    s.set_video_float(false)
                }))
                .child(bar_button(p, "video-min", min_glyph, min_label.to_string()).on_press(|s: &mut State| {
                    let on = !s.video_min;
                    s.set_video_min(on);
                }))
                .child(bar_button(p, "video-max", max_glyph, max_label.to_string()).on_press(|s: &mut State| {
                    let on = !s.video_max;
                    s.set_video_max(on);
                }))
                .child(
                    el().key("video-float-close")
                        .role("button")
                        .label(t!("Ocultar vídeo"))
                        .w(22.0)
                        .h(22.0)
                        .center()
                        .radius(5.0)
                        .hover_fill(p.group)
                        .on_press(|s: &mut State| s.set_video_on(false))
                        .child(line_icon(p.muted, ICON_X)),
                ),
        );
    if !s.video_min {
        window = window.child(
            el().key("video-float-body")
                .role("img")
                .label(title.clone())
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(p.deep)
                .video(player, SurfaceFit::Fit),
        );
    }
    if !(s.video_max || s.video_min) {
        window = window.child(
            el().key("video-float-grip")
                .absolute((w - 18.0).max(0.0), (h - 18.0).max(0.0))
                .w(18.0)
                .h(18.0)
                .radius(4.0)
                .cursor(Cursor::ResizeNwse)
                .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
                    s.drag_video(d, VideoDrag::Size)
                })
                .child(line_icon(p.muted, ICON_GRIP)),
        );
    }
    window
}

/// A square icon button in the floating title bar.
fn bar_button(p: &Pal, key: &'static str, glyph: &'static str, name: String) -> El {
    el().key(key)
        .role("button")
        .label(name)
        .w(22.0)
        .h(22.0)
        .center()
        .radius(5.0)
        .hover_fill(p.group)
        .child(line_icon(p.muted, glyph))
}

/// A small button over the pictures, dark so it reads on any frame.
fn video_button(p: &Pal, key: &'static str, label: String) -> El {
    el().key(key)
        .role("button")
        .label(label.clone())
        .px(7.0)
        .py(3.0)
        .radius(6.0)
        .fill(Color::BLACK.alpha(0.65))
        .border(1.0, Color::WHITE.alpha(0.10))
        .hover_fill(p.group)
        .child(text(label).font(p.t(type_::SECTION)).color(p.text))
}

/// The splitter between the panel and the tracks: drag it to resize the pictures.
pub(crate) fn video_splitter(p: &Pal) -> El {
    row()
        .key("video-splitter")
        .role("separator")
        .label(t!("Arrastra para ajustar la altura del vídeo"))
        .w_full()
        .h(9.0)
        .center()
        .fill(p.deep)
        .cursor(Cursor::ResizeRow)
        .hover_fill(p.card)
        .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| s.drag_video(d, VideoDrag::Height))
        .child(el().w(36.0).h(3.0).radius(2.0).fill(Color::WHITE.alpha(0.15)))
}
