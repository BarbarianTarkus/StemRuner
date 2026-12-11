use super::*;

/// The shortcut groups, in the order the dialog shows them.
const KEY_GROUPS: [(&str, &[&str]); 3] = [
    ("Reproducción", &["play", "back", "forward", "metro"]),
    ("Selección", &["clear"]),
    ("Ventanas", &["settings"]),
];

const ICON_GEAR: &str = "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z";
const ICON_INTERFACE: &str = "M3 3h18v18H3zM3 9h18M9 21V9";
const ICON_KEYS: &str = "M2 6h20v12H2zM6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8";
const ICON_DOWNLOAD: &str = "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3";

// The mock's type scale, in points before the text-size setting scales it.
const HEADLINE: TextStyle = TextStyle::new(14.0, 600.0);
const TAB: TextStyle = TextStyle::new(12.5, 500.0);
const TAB_ON: TextStyle = TextStyle::new(12.5, 600.0);
const ROW_LABEL: TextStyle = TextStyle::new(12.5, 500.0);
const ROW_HINT: TextStyle = TextStyle::new(11.5, 400.0);
const CAPTION: TextStyle = TextStyle::new(10.5, 600.0);
const PILL: TextStyle = TextStyle::new(11.5, 500.0);
const PILL_ON: TextStyle = TextStyle::new(11.5, 600.0);
const BUTTON: TextStyle = TextStyle::new(12.0, 500.0);
const BUTTON_ON: TextStyle = TextStyle::new(12.0, 600.0);
const KEY: TextStyle = TextStyle::new(11.5, 600.0);

pub(crate) fn settings_panel(s: &State, p: &Pal, dark: bool, win_w: f32, win_h: f32) -> El {
    let body = match s.settings_tab {
        SettingsTab::Keys => keys_tab(s, p),
        SettingsTab::Interface => interface_tab(s, p, dark),
        SettingsTab::Ytdlp => ytdlp_tab(s, p),
    };
    // The mock's 780x610 card, shrunk to fit small windows; the body scrolls alone.
    let card_h = (win_h - 32.0).min(610.0).max(320.0);
    let body_h = (card_h - 106.0).max(160.0);
    let header = row()
        .w_full()
        .h(48.0)
        .gap(8.0)
        .items_center()
        .px(20.0)
        .fill(p.panel)
        .child(line_icon(p.accent, ICON_GEAR))
        .child(
            text(t!("Ajustes"))
                .font(p.t(HEADLINE))
                .color(p.text)
                .grow(1.0),
        )
        .child(
            el().key("settings-x")
                .role("button")
                .label(t!("Cerrar"))
                .w(28.0)
                .h(28.0)
                .center()
                .radius(6.0)
                .hover_fill(p.text.alpha(0.10))
                .on_press(close_settings)
                .child(line_icon(p.muted, ICON_X)),
        );
    let content = col()
        .w_full()
        .h(body_h)
        .grow(1.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(24.0)
                .py(20.0)
                .gap(16.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(t!(s.settings_tab.label()))
                                .font(p.t(HEADLINE))
                                .color(p.text),
                        )
                        .child(
                            text(tab_description(s.settings_tab))
                                .font(p.t(ROW_HINT))
                                .color(p.muted)
                                .wrap(),
                        ),
                )
                .child(body.key(format!("settings-body-{}", s.settings_tab.key()))),
        );
    let mut actions = row().gap(8.0).items_center();
    if s.settings_tab == SettingsTab::Keys {
        actions = actions.child(
            quiet_button(p, "bind-reset", t!("Restablecer"))
                .on_press(|s: &mut State| s.settings.reset()),
        );
    }
    let footer = row()
        .w_full()
        .h(56.0)
        .gap(8.0)
        .items_center()
        .px(24.0)
        .fill(p.panel)
        .child(el().grow(1.0))
        .child(actions)
        .child(
            filled_button(p, "settings-close", t!("Cerrar")).on_press(close_settings),
        );
    el().key("settings-overlay")
        .role("dialog")
        .label(t!("Ajustes"))
        .modal(true, close_settings)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.70))
        .center()
        .child(
            col()
                .w((win_w - 48.0).clamp(360.0, 780.0))
                .h(card_h)
                .radius(12.0)
                .fill(p.bg)
                .border(1.0, p.text.alpha(0.15))
                .child(header)
                .child(el().w_full().h(1.0).fill(p.line))
                .child(
                    row()
                        .w_full()
                        .h(body_h)
                        .child(nav(s, p, body_h))
                        .child(el().w(1.0).h(body_h).fill(p.line))
                        .child(content),
                )
                .child(el().w_full().h(1.0).fill(p.line))
                .child(footer),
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

/// The left rail: one icon and label per tab, the active one tinted blue.
fn nav(s: &State, p: &Pal, height: f32) -> El {
    let mut col = col()
        .w(186.0)
        .h(height)
        .padding(12.0)
        .gap(6.0)
        .fill(p.panel);
    for which in SettingsTab::ALL {
        let label = t!(which.label()).to_string();
        let on = s.settings_tab == which;
        let icon = match which {
            SettingsTab::Interface => ICON_INTERFACE,
            SettingsTab::Keys => ICON_KEYS,
            SettingsTab::Ytdlp => ICON_DOWNLOAD,
        };
        col = col.child(
            el().key(which.key())
                .role("tab")
                .label(label.clone())
                .checked(on)
                .w_full()
                .h(36.0)
                .px(12.0)
                .radius(8.0)
                .fill(if on {
                    p.accent.alpha(0.15)
                } else {
                    Color::TRANSPARENT
                })
                .border(1.0, if on { p.accent.alpha(0.40) } else { Color::TRANSPARENT })
                .hover_fill(if on {
                    p.accent.alpha(0.15)
                } else {
                    p.text.alpha(0.05)
                })
                .on_press(move |s: &mut State| {
                    s.settings_tab = which;
                    if which == SettingsTab::Ytdlp && s.ytdlp.version.is_none() {
                        s.ytdlp.check();
                    }
                })
                .child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .child(line_icon(if on { p.accent } else { p.subtle }, icon))
                        .child(
                            text(label)
                                .font(p.t(if on { TAB_ON } else { TAB }))
                                .color(if on { p.text } else { p.muted }),
                        ),
                ),
        );
    }
    col
}

/// A captioned card of rows, with hairlines between them.
fn section(p: &Pal, title: &str, rows: Vec<El>) -> El {
    let mut card = col().w_full().px(16.0).radius(12.0).fill(p.card).border(1.0, p.line);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(el().w_full().h(1.0).fill(p.text.alpha(0.06)));
        }
        card = card.child(row);
    }
    col()
        .w_full()
        .gap(6.0)
        .child(
            text(title.to_uppercase())
                .font(p.t(CAPTION).tracking(0.08))
                .color(p.subtle)
                .px(2.0),
        )
        .child(card)
}

/// Label, optional hint and a control on the right.
fn setting_row(p: &Pal, label: String, hint: Option<String>, control: El) -> El {
    let mut left = col()
        .gap(2.0)
        .grow(1.0)
        .min_w(0.0)
        .child(text(label).font(p.t(ROW_LABEL)).color(p.text));
    if let Some(hint) = hint {
        left = left.child(
            text(hint)
                .font(p.t(ROW_HINT))
                .color(p.muted)
                .truncate(),
        );
    }
    row()
        .w_full()
        .gap(16.0)
        .items_center()
        .py(11.0)
        .child(left)
        .child(control)
}

/// A status row with its coloured dot and an OK badge, for yt-dlp and ffmpeg.
fn status_row(
    p: &Pal,
    key: &str,
    ok: bool,
    label: String,
    hint: Option<String>,
    control: El,
) -> El {
    let mut details = col()
        .gap(2.0)
        .min_w(0.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    text(label)
                        .key(key)
                        .font(p.t(ROW_LABEL))
                        .color(p.text),
                )
                .children(if ok {
                    vec![el()
                        .px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(p.teal.alpha(0.15))
                        .child(text("OK").font(p.t(CAPTION)).color(p.teal))]
                } else {
                    Vec::new()
                }),
        );
    if let Some(hint) = hint {
        details = details.child(
            text(hint)
                .font(p.t(ROW_HINT).mono())
                .color(p.muted)
                .truncate(),
        );
    }
    row()
        .w_full()
        .gap(16.0)
        .items_center()
        .py(11.0)
        .child(
            row()
                .gap(10.0)
                .items_center()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    el().w(8.0)
                        .h(8.0)
                        .radius(4.0)
                        .fill(if ok { p.teal } else { p.subtle }),
                )
                .child(details),
        )
        .child(control)
}

/// Muted text under a section card.
fn note(p: &Pal, message: String) -> El {
    text(message)
        .font(p.t(ROW_HINT))
        .color(p.muted)
        .wrap()
        .px(2.0)
}

/// A pill inside a group: blue and bold when chosen.
fn pill(p: &Pal, key: impl Into<String>, label: impl Into<String>, on: bool) -> El {
    let label = label.into();
    el().key(key)
        .role("radio")
        .label(label.clone())
        .checked(on)
        .h(24.0)
        .px(if on { 10.0 } else { 8.0 })
        .center()
        .radius(6.0)
        .fill(if on { p.accent } else { Color::TRANSPARENT })
        .hover_fill(if on {
            p.accent.alpha(0.88)
        } else {
            p.text.alpha(0.06)
        })
        .child(
            text(label)
                .font(p.t(if on { PILL_ON } else { PILL }))
                .color(if on { Color::WHITE } else { p.text }),
        )
}

/// The dark bezel that holds a group of pills.
fn pills(p: &Pal, kids: Vec<El>) -> El {
    row()
        .gap(4.0)
        .padding(4.0)
        .radius(8.0)
        .fill(p.deep)
        .border(1.0, p.line)
        .items_center()
        .children(kids)
}

/// A blue switch with a white thumb, as in the mock's OLED row.
fn switch(p: &Pal, key: &str, on: bool, label: String) -> El {
    let track = if on { row().justify_end() } else { row() };
    track
        .key(key)
        .role("switch")
        .label(label)
        .checked(on)
        .w(36.0)
        .h(20.0)
        .padding(3.0)
        .radius(10.0)
        .items_center()
        .fill(if on { p.accent } else { p.text.alpha(0.22) })
        .on_press(move |s: &mut State| {
            s.settings.oled = !s.settings.oled;
            s.settings.save();
        })
        .child(el().w(14.0).h(14.0).radius(7.0).fill(Color::WHITE))
}

/// A bordered action on the card's own surface.
fn quiet_button(p: &Pal, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .h(32.0)
        .px(12.0)
        .center()
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.text.alpha(0.15))
        .hover_fill(p.text.alpha(0.06))
        .child(text(label).font(p.t(BUTTON)).color(p.text))
}

/// The one filled action, "Cerrar".
fn filled_button(p: &Pal, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label.clone())
        .h(32.0)
        .px(16.0)
        .center()
        .radius(8.0)
        .fill(p.accent)
        .hover_fill(p.accent.alpha(0.88))
        .child(text(label).font(p.t(BUTTON_ON)).color(Color::WHITE))
}

/// The shortcuts: each action, grouped, with its key and a per-row reset.
fn keys_tab(s: &State, p: &Pal) -> El {
    let mut tab = col().w_full().gap(16.0);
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
        .min_w(40.0)
        .h(28.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if capturing { p.accent } else { p.deep })
        .border(1.0, if capturing { p.accent } else { p.text.alpha(0.15) })
        .hover_fill(if capturing {
            p.accent
        } else {
            p.text.alpha(0.08)
        })
        .on_press(move |s: &mut State| {
            s.capturing = Some(action.to_string());
        })
        .child(
            text(shown)
                .font(p.t(KEY).mono())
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
        .gap(16.0)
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
        pill(p, key, &label, s.settings.theme == theme).on_press(move |s: &mut State| {
            s.settings.theme = theme;
            s.settings.save();
        })
    };
    setting_row(
        p,
        t!("Tema").to_string(),
        None,
        pills(
            p,
            vec![
                chip("theme-system", t!("Sistema").to_string(), settings::Theme::System),
                chip("theme-light", t!("Claro").to_string(), settings::Theme::Light),
                chip("theme-dark", t!("Oscuro").to_string(), settings::Theme::Dark),
            ],
        ),
    )
}

/// The OLED switch; only drawn while the palette is dark.
fn oled_row(s: &State, p: &Pal) -> El {
    setting_row(
        p,
        t!("Modo OLED").to_string(),
        Some(t!("Fondos negros con el tema oscuro.").to_string()),
        switch(p, "theme-oled", s.settings.oled, t!("Modo OLED").to_string()),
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
            .gap(0.0)
            .padding(2.0)
            .radius(8.0)
            .fill(p.deep)
            .border(1.0, p.line)
            .items_center()
            .child(
                el().key("ui-zoom-out")
                    .role("button")
                    .label(t!("Alejar la onda"))
                    .w(28.0)
                    .h(24.0)
                    .center()
                    .radius(6.0)
                    .hover_fill(p.text.alpha(0.10))
                    .on_press(|s: &mut State| s.settings.zoom_step(false))
                    .child(text("−").font(p.t(BUTTON)).color(p.text)),
            )
            .child(
                el().w(48.0)
                    .h(24.0)
                    .center()
                    .child(
                        text(zoom)
                            .font(p.t(KEY).mono())
                            .color(p.text),
                    ),
            )
            .child(
                el().key("ui-zoom-in")
                    .role("button")
                    .label(t!("Acercar la onda"))
                    .w(28.0)
                    .h(24.0)
                    .center()
                    .radius(6.0)
                    .hover_fill(p.text.alpha(0.10))
                    .on_press(|s: &mut State| s.settings.zoom_step(true))
                    .child(text("+").font(p.t(BUTTON)).color(p.text)),
            ),
    )
}

/// The text size; `Automático` follows the system's own text size.
fn text_size_row(s: &State, p: &Pal) -> El {
    let mut chips = vec![
        pill(p, "text-auto", t!("Automático"), s.settings.text_scale.is_none()).on_press(
            |s: &mut State| {
                s.settings.text_scale = None;
                s.settings.save();
            },
        ),
    ];
    let keys = ["text-100", "text-112", "text-125", "text-150"];
    for (key, scale) in keys.into_iter().zip(settings::TEXT_SCALES) {
        let on = s
            .settings
            .text_scale
            .is_some_and(|k| (k - scale).abs() < 0.001);
        chips.push(
            pill(p, key, format!("{:.0} %", scale * 100.0), on).on_press(
                move |s: &mut State| {
                    s.settings.text_scale = Some(scale);
                    s.settings.save();
                },
            ),
        );
    }
    setting_row(p, t!("Texto").to_string(), None, pills(p, chips))
}

/// "Idioma: Sistema | Español | English", applied and saved on click.
fn language_row(s: &State, p: &Pal) -> El {
    let chip = |key: &'static str, label: String, chosen: Option<&'static str>, on: bool| {
        pill(p, key, label, on).on_press(move |s: &mut State| {
            s.settings.lang = chosen.map(str::to_string);
            s.settings.save();
            crate::i18n::apply(&s.settings);
        })
    };
    setting_row(
        p,
        t!("Idioma").to_string(),
        None,
        pills(
            p,
            vec![
                chip(
                    "lang-system",
                    t!("Sistema").to_string(),
                    None,
                    s.settings.lang.is_none(),
                ),
                chip(
                    "lang-es",
                    "Español".to_string(),
                    Some("es"),
                    s.settings.lang.as_deref() == Some("es"),
                ),
                chip(
                    "lang-en",
                    "English".to_string(),
                    Some("en"),
                    s.settings.lang.as_deref() == Some("en"),
                ),
            ],
        ),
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
    let mut check = quiet_button(p, "ytdlp-check", t!("Comprobar de nuevo"))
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
    let mut video = pill(p, "ytdlp-mode-video", t!("Vídeo MP4"), video_on);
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
        .gap(16.0)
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
        ));
    if !found && !s.ytdlp.finding {
        tab = tab.child(install_card(s, p));
    }
    tab = tab
        .child(note(
            p,
            t!("yt-dlp debe estar instalado y en el PATH, o puedes usar la copia portátil de StemRuner.").to_string(),
        ))
        .child(section(
            p,
            t!("Descarga").as_ref(),
            vec![
                setting_row(
                    p,
                    t!("Formato").to_string(),
                    None,
                    pills(
                        p,
                        vec![
                            pill(p, "ytdlp-mode-audio", t!("Solo audio"), !video_on).on_press(
                                |s: &mut State| {
                                    s.settings.download_video = false;
                                    s.settings.save();
                                },
                            ),
                            video,
                        ],
                    ),
                ),
                setting_row(
                    p,
                    t!("Carpeta de descargas").to_string(),
                    Some(dir.clone()),
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(
                            quiet_button(p, "ytdlp-dir", t!("Cambiar…")).on_press(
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
                            quiet_button(p, "ytdlp-dir-open", t!("Abrir la carpeta")).on_press(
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

/// The portable install of yt-dlp, shown only while none is found.
fn install_card(s: &State, p: &Pal) -> El {
    let mut rows = vec![note(
        p,
        t!("StemRuner descarga el yt-dlp.exe oficial de la última versión en su propia carpeta; no toca el PATH ni el resto del sistema.").to_string(),
    )];
    if s.ytdlp.installing {
        rows.push(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(progress_bar(p, s.ytdlp.install_pct, 6.0))
                .child(
                    text(format!("{:.0}%", s.ytdlp.install_pct * 100.0))
                        .font(p.t(CAPTION))
                        .color(p.muted),
                ),
        );
        if !s.ytdlp.install_note.is_empty() {
            rows.push(note(p, s.ytdlp.install_note.clone()).key("ytdlp-install-note"));
        }
    } else {
        rows.push(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child({
                    let label = t!("Repositorio Oficial").to_string();
                    row()
                        .key("ytdlp-repo")
                        .role("button")
                        .label(label.clone())
                        .gap(7.0)
                        .items_center()
                        .px(9.0)
                        .py(4.0)
                        .radius(6.0)
                        .hover_fill(p.line)
                        .press_fill(p.line)
                        .on_press(|_s: &mut State, tx: &mut Tx| {
                            let _ = tx.open_url(crate::ytdlp::REPO_URL);
                        })
                        .child(github_mark(14.0, p.text))
                        .child(text(label).font(p.t(type_::BODY)).color(p.text))
                })
                .child(el().grow(1.0))
                .child(
                    filled_button(p, "ytdlp-install", t!("Instalar yt-dlp"))
                        .on_press(|s: &mut State| s.ytdlp.install()),
                ),
        );
    }
    if let Some(error) = &s.ytdlp.install_error {
        rows.push(note(p, error.clone()).key("ytdlp-install-error"));
    }
    section(
        p,
        t!("Instalar yt-dlp").as_ref(),
        vec![col().w_full().gap(8.0).py(11.0).children(rows)],
    )
}