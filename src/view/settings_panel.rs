use super::*;

pub(crate) fn settings_panel(s: &State, p: &Pal, dark: bool, win_w: f32, win_h: f32) -> El {
    let body = match s.settings_tab {
        SettingsTab::Keys => keys_tab(s, p),
        SettingsTab::Interface => interface_tab(s, p, dark),
        SettingsTab::Ytdlp => ytdlp_tab(s, p),
    };
    let mut footer = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(el().grow(1.0));
    if s.settings_tab == SettingsTab::Keys {
        footer = footer.child(
            outlined(p, "bind-reset", t!("Restablecer"))
                .on_press(|s: &mut State| s.settings.reset()),
        );
    }
    el().key("settings-overlay")
        .role("dialog")
        .label(t!("Ajustes"))
        .modal(true, |s: &mut State| {
            s.show_settings = false;
            s.capturing = None;
        })
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w((win_w - 48.0).clamp(360.0, 430.0))
                .max_h((win_h - 32.0).max(160.0))
                .scroll(ScrollSpec::default())
                .padding(18.0)
                .gap(10.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(text(t!("Ajustes")).font(p.t(type_::TITLE)).color(p.text))
                .child(tab_row(s, p))
                .child(body.key(format!("settings-body-{}", s.settings_tab.key())))
                .child(el().h(2.0))
                .child(footer.child(
                    primary(p, "settings-close", t!("Cerrar")).on_press(|s: &mut State| {
                        s.show_settings = false;
                        s.capturing = None;
                    }),
                )),
        )
}

/// One tab per field of settings: shortcuts, the interface, yt-dlp.
fn tab_row(s: &State, p: &Pal) -> El {
    let mut row = row().w_full().gap(4.0).items_center();
    for which in SettingsTab::ALL {
        let label = t!(which.label()).to_string();
        let on = s.settings_tab == which;
        row = row.child(
            el().key(which.key())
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
                .on_press(move |s: &mut State| {
                    s.settings_tab = which;
                    if which == SettingsTab::Ytdlp && s.ytdlp.version.is_none() {
                        s.ytdlp.check();
                    }
                })
                .child(
                    text(label)
                        .font(p.t(type_::SECTION))
                        .color(if on { p.text } else { p.muted }),
                ),
        );
    }
    row
}

/// The shortcuts: each action and the key it answers to.
fn keys_tab(s: &State, p: &Pal) -> El {
    let rows: Vec<El> = settings::ACTIONS
        .iter()
        .map(|(id, label, _)| {
            let action = *id;
            let capturing = s.capturing.as_deref() == Some(action);
            let shown = if capturing {
                t!("Pulsa una tecla…").to_string()
            } else {
                settings::key_label(&s.settings.binding(action))
            };
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(text(t!(*label)).font(p.t(type_::LABEL)).color(p.text).grow(1.0))
                .child(
                    el().key(format!("bind-{action}"))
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
                        .child(text(shown).font(p.t(type_::MONO_CAPTION)).color(if capturing {
                            Color::WHITE
                        } else {
                            p.text
                        })),
                )
        })
        .collect();
    col()
        .w_full()
        .gap(10.0)
        .child(
            text(t!("Pulsa un atajo y luego la tecla nueva. Esc cancela. Los atajos no actúan mientras escribes en un campo de texto."))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .wrap(),
        )
        .children(rows)
}

/// Language, theme and text size, applied and saved on click.
fn interface_tab(s: &State, p: &Pal, dark: bool) -> El {
    let mut tab = col()
        .w_full()
        .gap(10.0)
        .child(language_row(s, p))
        .child(theme_row(s, p))
        .child(interface_rows(s, p));
    if dark {
        tab = tab.child(oled_row(s, p));
    }
    tab
}

/// "Tema: Sistema | Claro | Oscuro", applied and saved on click.
fn theme_row(s: &State, p: &Pal) -> El {
    let chip = |key: &'static str, label: String, theme: settings::Theme| {
        tag_chip(p, key, &label, s.settings.theme == theme).on_press(move |s: &mut State| {
            s.settings.theme = theme;
            s.settings.save();
        })
    };
    row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(t!("Tema")).font(p.t(type_::LABEL)).color(p.text).grow(1.0))
        .child(chip("theme-system", t!("Sistema").to_string(), settings::Theme::System))
        .child(chip("theme-light", t!("Claro").to_string(), settings::Theme::Light))
        .child(chip("theme-dark", t!("Oscuro").to_string(), settings::Theme::Dark))
}

/// The OLED switch; only drawn while the palette is dark.
fn oled_row(s: &State, p: &Pal) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(text(t!("Modo OLED")).font(p.t(type_::LABEL)).color(p.text).grow(1.0))
                .child(
                    tick(p, "theme-oled", s.settings.oled, t!("Modo OLED")).on_press(
                        |s: &mut State| {
                            s.settings.oled = !s.settings.oled;
                            s.settings.save();
                        },
                    ),
                ),
        )
        .child(
            text(t!("Fondos negros con el tema oscuro."))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .wrap(),
        )
}

/// The interface zoom and text size, applied and saved on click.
fn interface_rows(s: &State, p: &Pal) -> El {
    let zoom = format!("{:.0} %", s.settings.ui_scale * 100.0);
    let mut text_row = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .child(text(t!("Texto")).font(p.t(type_::LABEL)).color(p.text))
        .child(
            tag_chip(p, "text-auto", t!("Automático"), s.settings.text_scale.is_none())
                .on_press(|s: &mut State| {
                    s.settings.text_scale = None;
                    s.settings.save();
                }),
        );
    let keys = ["text-100", "text-112", "text-125", "text-150"];
    for (key, scale) in keys.into_iter().zip(settings::TEXT_SCALES) {
        let on = s
            .settings
            .text_scale
            .is_some_and(|k| (k - scale).abs() < 0.001);
        text_row = text_row.child(
            tag_chip(p, key, format!("{:.0} %", scale * 100.0), on).on_press(move |s: &mut State| {
                s.settings.text_scale = Some(scale);
                s.settings.save();
            }),
        );
    }
    col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text(t!("Tamaño"))
                        .font(p.t(type_::LABEL))
                        .color(p.text)
                        .grow(1.0),
                )
                .child(flat(p, "ui-zoom-out", "−").on_press(|s: &mut State| s.settings.zoom_step(false)))
                .child(
                    text(zoom)
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.text),
                )
                .child(flat(p, "ui-zoom-in", "+").on_press(|s: &mut State| s.settings.zoom_step(true))),
        )
        .child(text_row)
        .child(
            text(t!("Ctrl + / −: interfaz · Ctrl+0: 100 % · Alt + / −: onda"))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .wrap(),
        )
}

/// "Idioma: Sistema | Español | English", applied and saved on click.
fn language_row(s: &State, p: &Pal) -> El {
    let chip = |key: &'static str, label: String, chosen: Option<&'static str>, on: bool| {
        tag_chip(p, key, &label, on).on_press(move |s: &mut State| {
            s.settings.lang = chosen.map(str::to_string);
            s.settings.save();
            crate::i18n::apply(&s.settings);
        })
    };
    row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(t!("Idioma")).font(p.t(type_::LABEL)).color(p.text).grow(1.0))
        .child(chip(
            "lang-system",
            t!("Sistema").to_string(),
            None,
            s.settings.lang.is_none(),
        ))
        .child(chip(
            "lang-es",
            "Español".to_string(),
            Some("es"),
            s.settings.lang.as_deref() == Some("es"),
        ))
        .child(chip(
            "lang-en",
            "English".to_string(),
            Some("en"),
            s.settings.lang.as_deref() == Some("en"),
        ))
}

/// yt-dlp's detection, the download folder, and what the downloader does.
fn ytdlp_tab(s: &State, p: &Pal) -> El {
    let found = s.ytdlp.exe.is_some();
    let status = if s.ytdlp.finding {
        t!("Comprobando yt-dlp…").to_string()
    } else if let Some(version) = &s.ytdlp.version {
        format!("yt-dlp {version}")
    } else {
        t!("yt-dlp no está en el PATH.").to_string()
    };
    let mut check = outlined(p, "ytdlp-check", t!("Comprobar de nuevo"))
        .on_press(|s: &mut State| s.ytdlp.check());
    if s.ytdlp.finding || s.ytdlp.busy {
        check = check.disabled(true);
    }
    let path = s
        .ytdlp
        .exe
        .as_ref()
        .map(|exe| exe.display().to_string())
        .unwrap_or_default();
    let dir = s.ytdlp.dir.display().to_string();
    let has_ffmpeg = s.ytdlp.ffmpeg.is_some();
    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(dot(if found { p.teal } else { p.subtle }))
                .child(
                    text(status)
                        .key("ytdlp-status")
                        .font(p.t(type_::LABEL))
                        .color(if found { p.text } else { p.muted }),
                )
                .child(el().grow(1.0))
                .child(check),
        )
        .children(if path.is_empty() {
            Vec::new()
        } else {
            vec![
                text(path)
                    .key("ytdlp-path")
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.muted)
                    .truncate(),
            ]
        })
        .child(
            text(t!("yt-dlp debe estar instalado y en el PATH. Descárgalo de yt-dlp.github.io y vuelve a comprobarlo."))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(dot(if has_ffmpeg { p.teal } else { p.subtle }))
                .child(
                    text(match &s.ytdlp.ffmpeg_version {
                        Some(version) => format!("ffmpeg {version}"),
                        None => t!("ffmpeg no está en el PATH.").to_string(),
                    })
                    .key("ytdlp-ffmpeg")
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.muted)
                    .truncate(),
                )
                .child(el().grow(1.0)),
        )
        .child(el().w_full().h(1.0).fill(p.line))
        .child(
            text(t!("Descargar"))
                .font(p.t(type_::SECTION))
                .color(p.muted),
        )
        .child({
            let video_on = s.settings.download_video;
            let mut video = tag_chip(p, "ytdlp-mode-video", t!("Vídeo MP4"), video_on);
            if has_ffmpeg {
                video = video.on_press(|s: &mut State| {
                    s.settings.download_video = true;
                    s.settings.save();
                });
            } else {
                video = video.disabled(true);
            }
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    tag_chip(p, "ytdlp-mode-audio", t!("Solo audio"), !video_on).on_press(
                        |s: &mut State| {
                            s.settings.download_video = false;
                            s.settings.save();
                        },
                    ),
                )
                .child(video)
                .child(el().grow(1.0))
        })
        .child(
            text(t!("Carpeta de descargas"))
                .font(p.t(type_::SECTION))
                .color(p.muted),
        )
        .child(
            text(dir)
                .key("ytdlp-dir-path")
                .font(p.t(type_::MONO_CAPTION))
                .color(p.text)
                .truncate(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    outlined(p, "ytdlp-dir", t!("Cambiar…")).on_press(
                        |s: &mut State, tx: &mut Tx| {
                            let options = FileDialogOptions {
                                title: t!("Carpeta de descargas").to_string(),
                                directory: Some(s.ytdlp.dir.clone()),
                                file_name: None,
                                filters: Vec::new(),
                                add_to_recent: true,
                                allow_directories: true,
                                filter_label: None,
                            };
                            tx.open_folder(options, |s: &mut State, result, _tx| match result {
                                Ok(Some(path)) => {
                                    s.ytdlp.dir = path.clone();
                                    s.settings.downloads = Some(path);
                                    s.settings.save();
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    s.status = t!("Diálogo: %{e}", e = e).to_string();
                                }
                            });
                        },
                    ),
                )
                .child(
                    outlined(p, "ytdlp-dir-open", t!("Abrir la carpeta")).on_press(|s: &mut State| {
                        let _ = std::fs::create_dir_all(&s.ytdlp.dir);
                        crate::reveal(&s.ytdlp.dir, false);
                    }),
                )
                .child(el().grow(1.0)),
        )
        .child(
            text(t!("Vídeo en MP4: H.264 o, si no hay, AV1/VP9; sin el códec de Windows el panel puede quedar en negro."))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .wrap(),
        )
        .children(if has_ffmpeg {
            Vec::new()
        } else {
            vec![
                text(t!("El vídeo necesita ffmpeg en el PATH; instálalo y vuelve a comprobarlo."))
                    .key("ytdlp-no-ffmpeg")
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.muted)
                    .wrap(),
            ]
        })
}
