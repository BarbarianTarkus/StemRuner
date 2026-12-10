use super::*;

/// The shortcut groups, in the order the dialog shows them.
const KEY_GROUPS: [(&str, &[&str]); 3] = [
    ("Reproducción", &["play", "back", "forward", "metro"]),
    ("Selección", &["clear"]),
    ("Ventanas", &["settings"]),
];

pub(crate) fn settings_panel(s: &State, p: &Pal, dark: bool, win_w: f32, win_h: f32) -> El {
    let body = match s.settings_tab {
        SettingsTab::Keys => keys_tab(s, p),
        SettingsTab::Interface => interface_tab(s, p, dark),
        SettingsTab::Ytdlp => ytdlp_tab(s, p),
    };
    // The body scrolls on its own: the header and the footer never leave the card.
    let body_h = (win_h - 155.0).max(150.0);
    let mut footer = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .px(20.0)
        .py(14.0)
        .child(el().grow(1.0));
    if s.settings_tab == SettingsTab::Keys {
        footer = footer.child(
            outlined(p, "bind-reset", t!("Restablecer"))
                .on_press(|s: &mut State| s.settings.reset()),
        );
    }
    let header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .px(20.0)
        .py(14.0)
        .child(
            text(t!("Ajustes"))
                .font(p.t(type_::TITLE))
                .color(p.text)
                .grow(1.0),
        )
        .child(icon(p, "settings-x", "×", t!("Cerrar")).on_press(close_settings));
    let content = col()
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .max_h(body_h)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .padding(18.0)
                .gap(10.0)
                .child(
                    text(t!(s.settings_tab.label()))
                        .font(p.t(type_::SECTION))
                        .color(p.text),
                )
                .child(
                    text(tab_description(s.settings_tab))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .wrap(),
                )
                .child(body.key(format!("settings-body-{}", s.settings_tab.key()))),
        );
    el().key("settings-overlay")
        .role("dialog")
        .label(t!("Ajustes"))
        .modal(true, close_settings)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w((win_w - 48.0).clamp(360.0, 680.0))
                .max_h((win_h - 32.0).max(160.0))
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(header)
                .child(
                    row()
                        .w_full()
                        .child(nav(s, p, body_h))
                        .child(el().w(1.0).h(body_h).fill(p.line))
                        .child(content),
                )
                .child(footer.child(
                    primary(p, "settings-close", t!("Cerrar")).on_press(close_settings),
                )),
        )
}

fn close_settings(s: &mut State) {
    s.show_settings = false;
    s.capturing = None;
}

/// One line under the tab title, saying what the tab holds.
fn tab_description(tab: SettingsTab) -> String {
    match tab {
        SettingsTab::Interface => t!("Idioma, tema y tamaño del texto.").to_string(),
        SettingsTab::Keys => t!("Pulsa un atajo y luego la tecla nueva. Esc cancela. Los atajos no actúan mientras escribes en un campo de texto.").to_string(),
        SettingsTab::Ytdlp => t!("Detección, comprobación y carpeta de descargas.").to_string(),
    }
}

/// The vertical list of tabs on the left of the dialog.
fn nav(s: &State, p: &Pal, height: f32) -> El {
    let mut col = col().w(150.0).h(height).padding(10.0).gap(2.0);
    for which in SettingsTab::ALL {
        let label = t!(which.label()).to_string();
        let on = s.settings_tab == which;
        col = col.child(
            el().key(which.key())
                .role("tab")
                .label(label.clone())
                .checked(on)
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(8.0)
                .fill(if on {
                    p.text.alpha(0.10)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(p.group)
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
    col
}

/// A captioned group of rows, with a hairline between them.
fn section(p: &Pal, title: &str, rows: Vec<El>) -> El {
    let mut body = col().w_full().gap(0.0);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            body = body.child(el().w_full().h(1.0).fill(p.line));
        }
        body = body.child(row);
    }
    col()
        .w_full()
        .gap(6.0)
        .child(
            text(title.to_uppercase())
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .px(10.0)
                .py(2.0),
        )
        .child(body)
}

/// Label, optional hint and a control on the right.
fn setting_row(p: &Pal, label: String, hint: Option<String>, control: El) -> El {
    let mut left = col()
        .gap(2.0)
        .grow(1.0)
        .min_w(0.0)
        .child(text(label).font(p.t(type_::LABEL)).color(p.text));
    if let Some(hint) = hint {
        left = left.child(
            text(hint)
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .truncate(),
        );
    }
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .px(10.0)
        .py(7.0)
        .radius(8.0)
        .hover_fill(p.group)
        .child(left)
        .child(control)
}

/// A status row with its coloured dot, for yt-dlp and ffmpeg.
fn status_row(
    p: &Pal,
    key: &str,
    ok: bool,
    label: String,
    hint: Option<String>,
    control: El,
) -> El {
    let mut text_col = col()
        .gap(2.0)
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(label)
                .key(key)
                .font(p.t(type_::LABEL))
                .color(if ok { p.text } else { p.muted }),
        );
    if let Some(hint) = hint {
        text_col = text_col.child(
            text(hint)
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .truncate(),
        );
    }
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .px(10.0)
        .py(7.0)
        .radius(8.0)
        .hover_fill(p.group)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(dot(if ok { p.teal } else { p.subtle }))
                .child(text_col)
                .child(control),
        )
}

/// A muted note under a section.
fn note(p: &Pal, message: String) -> El {
    text(message)
        .font(p.t(type_::MONO_CAPTION))
        .color(p.muted)
        .wrap()
}

/// The shortcuts: each action, grouped, with its key and a per-row reset.
fn keys_tab(s: &State, p: &Pal) -> El {
    let mut tab = col().w_full().gap(12.0);
    for (title, ids) in KEY_GROUPS {
        let rows: Vec<El> = ids
            .iter()
            .filter_map(|id| {
                settings::ACTIONS
                    .iter()
                    .find(|(action, _, _)| action == id)
            })
            .map(|(action, label, _)| key_row(s, p, action, label))
            .collect();
        tab = tab.child(section(p, t!(title).as_ref(), rows));
    }
    tab
}

fn key_row(s: &State, p: &Pal, action: &'static str, label: &'static str) -> El {
    let capturing = s.capturing.as_deref() == Some(action);
    let shown = if capturing {
        t!("Pulsa una tecla…").to_string()
    } else {
        settings::key_label(&s.settings.binding(action))
    };
    let chip = el()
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
                .font(p.t(type_::MONO_CAPTION))
                .color(if capturing { Color::WHITE } else { p.text }),
        );
    let mut control = row().gap(4.0).items_center().child(chip);
    if s.settings.is_custom(action) {
        control = control.child(
            icon(p, format!("bind-reset-{action}"), "↺", t!("Restablecer atajo"))
                .on_press(move |s: &mut State| s.settings.reset_one(action)),
        );
    }
    setting_row(p, t!(label).to_string(), None, control)
}

/// Language, theme, text size and the OLED switch.
fn interface_tab(s: &State, p: &Pal, dark: bool) -> El {
    let mut appearance = vec![theme_row(s, p)];
    if dark {
        appearance.push(oled_row(s, p));
    }
    col()
        .w_full()
        .gap(12.0)
        .child(section(p, t!("Apariencia").as_ref(), appearance))
        .child(section(
            p,
            t!("Texto").as_ref(),
            vec![zoom_row(s, p), text_size_row(s, p)],
        ))
        .child(section(
            p,
            t!("Idioma").as_ref(),
            vec![language_row(s, p)],
        ))
}

/// "Tema: Sistema | Claro | Oscuro", applied and saved on click.
fn theme_row(s: &State, p: &Pal) -> El {
    let chip = |key: &'static str, label: String, theme: settings::Theme| {
        tag_chip(p, key, &label, s.settings.theme == theme).on_press(move |s: &mut State| {
            s.settings.theme = theme;
            s.settings.save();
        })
    };
    setting_row(
        p,
        t!("Tema").to_string(),
        None,
        row()
            .gap(4.0)
            .items_center()
            .child(chip("theme-system", t!("Sistema").to_string(), settings::Theme::System))
            .child(chip("theme-light", t!("Claro").to_string(), settings::Theme::Light))
            .child(chip("theme-dark", t!("Oscuro").to_string(), settings::Theme::Dark)),
    )
}

/// The OLED switch; only drawn while the palette is dark.
fn oled_row(s: &State, p: &Pal) -> El {
    setting_row(
        p,
        t!("Modo OLED").to_string(),
        Some(t!("Fondos negros con el tema oscuro.").to_string()),
        tick(p, "theme-oled", s.settings.oled, t!("Modo OLED")).on_press(|s: &mut State| {
            s.settings.oled = !s.settings.oled;
            s.settings.save();
        }),
    )
}

/// The interface zoom, with the shortcuts as its hint.
fn zoom_row(s: &State, p: &Pal) -> El {
    let zoom = format!("{:.0} %", s.settings.ui_scale * 100.0);
    setting_row(
        p,
        t!("Tamaño").to_string(),
        Some(t!("Ctrl + / −: interfaz · Ctrl+0: 100 % · Alt + / −: onda").to_string()),
        row()
            .gap(4.0)
            .items_center()
            .child(flat(p, "ui-zoom-out", "−").on_press(|s: &mut State| s.settings.zoom_step(false)))
            .child(text(zoom).font(p.t(type_::MONO_CAPTION)).color(p.text))
            .child(flat(p, "ui-zoom-in", "+").on_press(|s: &mut State| s.settings.zoom_step(true))),
    )
}

/// The text size; `Automático` follows the system's own text size.
fn text_size_row(s: &State, p: &Pal) -> El {
    let mut chips = row()
        .gap(4.0)
        .items_center()
        .flex_wrap()
        .justify_end()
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
        chips = chips.child(
            tag_chip(p, key, format!("{:.0} %", scale * 100.0), on).on_press(move |s: &mut State| {
                s.settings.text_scale = Some(scale);
                s.settings.save();
            }),
        );
    }
    setting_row(p, t!("Texto").to_string(), None, chips)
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
    setting_row(
        p,
        t!("Idioma").to_string(),
        None,
        row()
            .gap(4.0)
            .items_center()
            .flex_wrap()
            .justify_end()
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
            )),
    )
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
        .filter(|path| !path.is_empty());
    let dir = s.ytdlp.dir.display().to_string();
    let has_ffmpeg = s.ytdlp.ffmpeg.is_some();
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
    let mut tab = col()
        .w_full()
        .gap(12.0)
        .child(section(
            p,
            t!("Estado").as_ref(),
            vec![
                status_row(p, "ytdlp-status", found, status, path, check),
                status_row(
                    p,
                    "ytdlp-ffmpeg",
                    has_ffmpeg,
                    match &s.ytdlp.ffmpeg_version {
                        Some(version) => format!("ffmpeg {version}"),
                        None => t!("ffmpeg no está en el PATH.").to_string(),
                    },
                    None,
                    el(),
                ),
            ],
        ))
        .child(note(
            p,
            t!("yt-dlp debe estar instalado y en el PATH. Descárgalo de yt-dlp.github.io y vuelve a comprobarlo.").to_string(),
        ))
        .child(section(
            p,
            t!("Descarga").as_ref(),
            vec![
                setting_row(
                    p,
                    t!("Formato").to_string(),
                    None,
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(
                            tag_chip(p, "ytdlp-mode-audio", t!("Solo audio"), !video_on).on_press(
                                |s: &mut State| {
                                    s.settings.download_video = false;
                                    s.settings.save();
                                },
                            ),
                        )
                        .child(video),
                ),
                setting_row(
                    p,
                    t!("Carpeta de descargas").to_string(),
                    Some(dir.clone()),
                    row()
                        .gap(6.0)
                        .items_center()
                        .flex_wrap()
                        .justify_end()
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
                            outlined(p, "ytdlp-dir-open", t!("Abrir la carpeta")).on_press(
                                |s: &mut State| {
                                    let _ = std::fs::create_dir_all(&s.ytdlp.dir);
                                    crate::reveal(&s.ytdlp.dir, false);
                                },
                            ),
                        ),
                ),
            ],
        ))
        .child(note(
            p,
            t!("Vídeo en MP4: H.264 o, si no hay, AV1/VP9; sin el códec de Windows el panel puede quedar en negro.").to_string(),
        ));
    if !has_ffmpeg {
        tab = tab.child(
            note(
                p,
                t!("El vídeo necesita ffmpeg en el PATH; instálalo y vuelve a comprobarlo.").to_string(),
            )
            .key("ytdlp-no-ffmpeg"),
        );
    }
    tab
}