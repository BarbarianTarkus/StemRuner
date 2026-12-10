use super::*;

/// The download dialog: a URL, the detected yt-dlp and its progress.
pub(crate) fn download_panel(s: &State, p: &Pal, win_w: f32, win_h: f32) -> El {
    let found = s.ytdlp.exe.is_some();
    let video = s.settings.download_video;
    let has_ffmpeg = s.ytdlp.ffmpeg.is_some();
    let status = if s.ytdlp.finding {
        t!("Comprobando yt-dlp…").to_string()
    } else if let Some(version) = &s.ytdlp.version {
        format!("yt-dlp {version}")
    } else {
        t!("yt-dlp no está en el PATH.").to_string()
    };
    let can_start =
        found && !s.ytdlp.finding && !s.ytdlp.busy && !(video && !has_ffmpeg);
    let mut start = primary(p, "ytdlp-start", t!("Descargar"));
    if can_start {
        start = start.on_press(|s: &mut State| s.ytdlp.start(s.settings.download_video));
    } else {
        start = start.disabled(true);
    }
    let mut actions = row().gap(8.0).items_center();
    if s.ytdlp.busy {
        actions = actions.child(
            outlined(p, "ytdlp-cancel", t!("Cancelar"))
                .on_press(|s: &mut State| s.ytdlp.cancel()),
        );
    } else {
        actions = actions.child(start);
    }
    let progress = if s.ytdlp.busy || s.ytdlp.pct > 0.0 {
        col()
            .key("ytdlp-progress")
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(text(t!("Progreso")).font(p.t(type_::LABEL)).color(p.muted))
                    .child(el().grow(1.0))
                    .child(
                        text(format!("{:.0}%", s.ytdlp.pct * 100.0))
                            .font(p.t(type_::MONO_CAPTION))
                            .color(p.text),
                    ),
            )
            .child(progress_bar(p, s.ytdlp.pct, 6.0))
            .child(
                text(s.ytdlp.note.clone())
                    .key("ytdlp-note")
                    .role("status")
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.muted)
                    .truncate(),
            )
    } else {
        el()
    };
    el().key("ytdlp-overlay")
        .role("dialog")
        .label(t!("Descargar una canción"))
        .modal(true, |s: &mut State| s.ytdlp.close())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .key("ytdlp-card")
                .w((win_w - 48.0).clamp(360.0, 460.0))
                .max_h((win_h - 32.0).max(180.0))
                .scroll(ScrollSpec::default())
                .padding(18.0)
                .gap(12.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(
                    text(t!("Descargar una canción"))
                        .font(p.t(type_::TITLE))
                        .color(p.text),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(dot(if found { p.teal } else { p.subtle }))
                        .child(
                            text(status)
                                .key("ytdlp-status")
                                .font(p.t(type_::MONO_CAPTION))
                                .color(if found { p.text } else { p.muted })
                                .truncate(),
                        )
                        .child(el().grow(1.0)),
                )
                .child(
                    text_input(&s.ytdlp.url, type_::BODY)
                        .key("ytdlp-url")
                        .label(t!("URL de la canción o del vídeo"))
                        .single_line()
                        .w_full()
                        .px(10.0)
                        .py(7.0)
                        .radius(8.0)
                        .fill(p.group)
                        .border(1.0, p.line)
                        .color(p.text)
                        .placeholder("https://…", p.muted)
                        .on_edit(|s: &mut State| &mut s.ytdlp.url),
                )
                .child({
                    let mut video_chip = tag_chip(p, "ytdlp-panel-video", t!("Vídeo MP4"), video);
                    if has_ffmpeg {
                        video_chip = video_chip.on_press(|s: &mut State| {
                            s.settings.download_video = true;
                            s.settings.save();
                        });
                    } else {
                        video_chip = video_chip.disabled(true);
                    }
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            text(t!("Descargar"))
                                .font(p.t(type_::LABEL))
                                .color(p.text),
                        )
                        .child(
                            tag_chip(p, "ytdlp-panel-audio", t!("Solo audio"), !video).on_press(
                                |s: &mut State| {
                                    s.settings.download_video = false;
                                    s.settings.save();
                                },
                            ),
                        )
                        .child(video_chip)
                        .child(el().grow(1.0))
                })
                .child(
                    text(if video {
                        t!("Se descargará vídeo y audio en MP4.")
                    } else {
                        t!("Se descargará solo audio (m4a, mp3 o flac).")
                    })
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.subtle)
                    .truncate(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(t!("Se guarda en %{dir}", dir = s.ytdlp.dir.display()))
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.subtle)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .child(
                            flat(p, "ytdlp-settings", t!("Ajustes YT-DLP")).on_press(
                                |s: &mut State| {
                                    s.ytdlp.close();
                                    s.settings_tab = SettingsTab::Ytdlp;
                                    s.show_settings = true;
                                },
                            ),
                        )
                        .child(
                            flat(p, "ytdlp-show-folder", t!("Abrir la carpeta")).on_press(
                                |s: &mut State| {
                                    let _ = std::fs::create_dir_all(&s.ytdlp.dir);
                                    crate::reveal(&s.ytdlp.dir, false);
                                },
                            ),
                        ),
                )
                .children(if found {
                    Vec::new()
                } else {
                    vec![
                        text(t!("yt-dlp debe estar instalado y en el PATH. Descárgalo de yt-dlp.github.io y vuelve a comprobarlo."))
                            .key("ytdlp-missing")
                            .font(p.t(type_::MONO_CAPTION))
                            .color(p.muted)
                            .wrap(),
                    ]
                })
                .children(if video && !has_ffmpeg {
                    vec![
                        text(t!("El vídeo necesita ffmpeg en el PATH; instálalo y vuelve a comprobarlo."))
                            .key("ytdlp-no-ffmpeg-panel")
                            .font(p.t(type_::MONO_CAPTION))
                            .color(c("#F87171"))
                            .wrap(),
                    ]
                } else {
                    Vec::new()
                })
                .child(progress)
                .children(s.ytdlp.error.as_ref().map_or_else(Vec::new, |error| {
                    vec![
                        text(error.clone())
                            .key("ytdlp-error")
                            .font(p.t(type_::MONO_CAPTION))
                            .color(c("#F87171"))
                            .wrap(),
                    ]
                }))
                .child(
                    row()
                        .key("ytdlp-footer")
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(t!("Una URL por descarga."))
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.muted)
                                .truncate(),
                        )
                        .child(el().grow(1.0))
                        .child(
                            outlined(p, "ytdlp-close", t!("Cerrar"))
                                .on_press(|s: &mut State| s.ytdlp.close()),
                        )
                        .child(actions),
                ),
        )
}