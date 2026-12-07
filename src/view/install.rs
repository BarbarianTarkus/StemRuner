use super::*;

pub(crate) fn settings_panel(s: &State, p: &Pal, win_w: f32, win_h: f32) -> El {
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

    el()
        .key("settings-overlay")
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
                .child(
                    text(t!("Pulsa un atajo y luego la tecla nueva. Esc cancela. Los atajos no actúan mientras escribes en un campo de texto."))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .wrap(),
                )
                .child(language_row(s, p))
                .child(interface_rows(s, p))
                .children(rows)
                .child(el().h(2.0))
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .items_center()
                        .child(el().grow(1.0))
                        .child(
                            outlined(p, "bind-reset", t!("Restablecer"))
                                .on_press(|s: &mut State| s.settings.reset()),
                        )
                        .child(
                            primary(p, "settings-close", t!("Cerrar")).on_press(|s: &mut State| {
                                s.show_settings = false;
                                s.capturing = None;
                            }),
                        ),
                ),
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
        .child(
            text(t!("Texto"))
                .font(p.t(type_::LABEL))
                .color(p.text),
        )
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
            tag_chip(p, key, &format!("{:.0} %", scale * 100.0), on).on_press(move |s: &mut State| {
                s.settings.text_scale = Some(scale);
                s.settings.save();
            }),
        );
    }
    col()
        .w_full()
        .gap(6.0)
        .child(
            text(t!("Interfaz"))
                .font(p.t(type_::SECTION))
                .color(p.muted),
        )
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

pub(crate) fn install_stage(s: &State) -> usize {
    if s.stems.installed() {
        4
    } else if s.stems.busy {
        match s.stems.step {
            0 | 1 => 0,
            2 => 1,
            3 => 2,
            _ => 3,
        }
    } else {
        0
    }
}

pub(crate) fn install_step(
    s: &State,
    p: &Pal,
    i: usize,
    title: impl Into<String>,
    sub: impl Into<String>,
) -> El {
    let (title, sub) = (title.into(), sub.into());
    let stage = install_stage(s);
    let done = stage > i;
    let active = s.stems.busy && stage == i;
    let circle = el()
        .w(16.0)
        .h(16.0)
        .radius(8.0)
        .fill(if done {
            p.teal
        } else if active {
            p.accent
        } else {
            p.card
        })
        .center()
        .child(
            text(if done {
                "✓".to_string()
            } else {
                format!("{}", i + 1)
            })
            .font(p.t(type_::MONO_CAPTION))
            .color(if done || active {
                Color::WHITE
            } else {
                p.muted
            }),
        );
    col()
        .w_frac(0.235)
        .grow(1.0)
        .min_h(0.0)
        .gap(5.0)
        .padding(10.0)
        .radius(9.0)
        .fill(if active {
            p.accent.alpha(0.08)
        } else {
            p.group
        })
        .border(1.0, if active { p.accent.alpha(0.45) } else { p.line })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(circle)
                .child(text(title).font(p.t(type_::LABEL)).color(p.text).truncate()),
        )
        .child(
            text(sub)
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .truncate(),
        )
}

pub(crate) fn install_panel(s: &State, p: &Pal, win_w: f32, win_h: f32) -> El {
    let info = install_info(s, p);
    el().key("stems-install-overlay")
        .role("dialog")
        .label(t!("Configurar motor de separación de stems"))
        .modal(true, |s: &mut State| s.stems.show_install = false)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w((win_w - 48.0).clamp(560.0, 720.0))
                .max_h((win_h - 32.0).max(160.0))
                .scroll(ScrollSpec::default())
                .padding(18.0)
                .gap(12.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(install_header(p, &info))
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(t!("StemRuner instalará un Python 3.11 portable y un entorno aislado con python-audio-separator."))
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.muted)
                                .wrap(),
                        )
                        .child(
                            text(t!("No modifica tu sistema ni requiere abrir una consola."))
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.muted),
                        ),
                )
                .child(install_specs(s, p, &info))
                .child(install_steps(s, p))
                .child(install_existing(p))
                .child(el().h(2.0))
                .child(install_actions(s, p)),
        )
}

/// Values the install dialog shows, worked out once per frame.
pub(crate) struct InstallInfo {
    label: String,
    color: Color,
    space: String,
    tight: bool,
    note: String,
    note_color: Color,
}

pub(crate) fn install_info(s: &State, p: &Pal) -> InstallInfo {
    let hw = &s.stems.hw;
    let ready = s.stems.installed();
    let busy = s.stems.busy;
    let space = if hw.free_gb > 0.0 {
        t!(
            "~%{need} GB · %{free} GB libres",
            need = stems::NEEDED_GB,
            free = hw.free_gb
        )
        .to_string()
    } else {
        t!("~%{need} GB · espacio desconocido", need = stems::NEEDED_GB).to_string()
    };
    let note_color = if s.stems.error.is_some() {
        c("#F87171")
    } else {
        p.muted
    };
    let note = s.stems.error.clone().unwrap_or_else(|| {
        if ready {
            t!("Entorno listo en %{path}", path = s.stems.base.display()).to_string()
        } else {
            s.stems.note.clone()
        }
    });
    InstallInfo {
        label: if ready {
            t!("Listo")
        } else if busy {
            t!("Instalando")
        } else {
            t!("Pendiente")
        }
        .to_string(),
        color: if ready {
            p.teal
        } else if busy {
            p.accent
        } else {
            p.muted
        },
        space,
        tight: hw.free_gb > 0.0 && hw.free_gb < stems::NEEDED_GB,
        note,
        note_color,
    }
}

pub(crate) fn install_header(p: &Pal, info: &InstallInfo) -> El {
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(t!("Configurar motor de separación de stems"))
                .font(p.t(type_::TITLE))
                .color(p.text),
        )
        .child(badge(p, t!("1 sola vez"), p.muted))
        .child(el().grow(1.0))
        .child(badge(p, info.label.clone(), info.color))
}

/// Hardware, space and the progress bar of the install.
pub(crate) fn install_specs(s: &State, p: &Pal, info: &InstallInfo) -> El {
    let hw = &s.stems.hw;
    let ready = s.stems.installed();
    let amber = c("#F59E0B");
    col()
        .w_full()
        .gap(7.0)
        .padding(12.0)
        .radius(10.0)
        .fill(p.group)
        .child(spec_row(
            p,
            t!("Hardware"),
            format!("{} · {}", hw.ram_label(), hw.gpu_label()),
            p.text,
        ))
        .child(spec_row(p, t!("Aceleración"), hw.accel_label(), p.text))
        .child(spec_row(
            p,
            t!("Espacio"),
            info.space.clone(),
            if info.tight { amber } else { p.text },
        ))
        .child(
            text(t!("Aceleración automática solo con DirectML (experimental). ROCm exige un PyTorch ROCm instalado a mano."))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    text(info.note.clone())
                        .font(p.t(type_::MONO_CAPTION))
                        .color(info.note_color)
                        .truncate(),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!("{:.0}%", if ready { 100.0 } else { s.stems.pct }))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(if ready { p.teal } else { p.text }),
                ),
        )
        .child(progress_bar(
            p,
            if ready { 1.0 } else { s.stems.pct / 100.0 },
            6.0,
        ))
}

pub(crate) fn install_steps(s: &State, p: &Pal) -> El {
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(install_step(s, p, 0, "Python 3.11", t!("Portable · ~42 MB")))
        .child(install_step(
            s,
            p,
            1,
            t!("venv aislado"),
            t!("Sin tocar el sistema"),
        ))
        .child(install_step(
            s,
            p,
            2,
            "audio-separator",
            t!("Con PyTorch y ONNX"),
        ))
        .child(install_step(
            s,
            p,
            3,
            t!("Catálogo JSON"),
            t!("Modelos disponibles"),
        ))
}

/// Shortcut for people who already have a ROCm audio-separator venv.
pub(crate) fn install_existing(p: &Pal) -> El {
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            outlined(p, "stems-existing", t!("Usar entorno existente…")).on_press_tx(
                |s: &mut State, tx: &mut Tx| {
                    let options = FileDialogOptions {
                        title: t!("Carpeta del venv con audio-separator").to_string(),
                        directory: Some(s.stems.base.clone()),
                        file_name: None,
                        filters: Vec::new(),
                        add_to_recent: true,
                        allow_directories: false,
                        filter_label: None,
                    };
                    tx.open_folder(options, |s: &mut State, result, _tx| match result {
                        Ok(Some(path)) => {
                            if s.stems.adopt(path.clone()) {
                                s.settings.stem_env = Some(path);
                                s.settings.save();
                                s.stems.open();
                            }
                        }
                        Ok(None) => {}
                        Err(e) => s.stems.error = Some(t!("Diálogo: %{e}", e = e).to_string()),
                    });
                },
            ),
        )
        .child(
            text(t!("¿Ya instalaste audio-separator con ROCm? Elige su venv."))
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle)
                .grow(1.0)
                .truncate(),
        )
}

/// Cache folder, cancel and the install/close button.
pub(crate) fn install_actions(s: &State, p: &Pal) -> El {
    let ready = s.stems.installed();
    let busy = s.stems.busy;
    let folder = el()
        .key("stems-folder")
        .role("button")
        .label(t!("Elegir carpeta de caché…"))
        .px(12.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .on_press_tx(|s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: t!("Carpeta del entorno de separación").to_string(),
                directory: Some(s.stems.base.clone()),
                file_name: None,
                filters: Vec::new(),
                add_to_recent: true,
                allow_directories: false,
                filter_label: None,
            };
            tx.open_folder(options, |s: &mut State, result, _tx| match result {
                Ok(Some(path)) => {
                    s.settings.stem_dir = Some(path.clone());
                    s.settings.save();
                    s.stems.set_base(path);
                }
                Ok(None) => {}
                Err(e) => s.stems.error = Some(t!("Diálogo: %{e}", e = e).to_string()),
            });
        })
        .child(
            text(t!("Elegir carpeta de caché…"))
                .font(p.t(type_::BODY))
                .color(p.text),
        );
    let primary_button = if ready {
        primary(p, "stems-install-close", t!("Cerrar")).on_press(|s: &mut State| s.stems.close())
    } else if busy {
        primary(p, "stems-install-busy", t!("Instalando…")).disabled(true)
    } else {
        primary(p, "stems-install", t!("Instalar entorno automáticamente"))
            .on_press(|s: &mut State| s.stems.install())
    };
    let secondary = if busy {
        outlined(p, "stems-install-cancel", t!("Cancelar")).on_press(|s: &mut State| s.stems.cancel())
    } else {
        outlined(p, "stems-install-later", t!("Ahora no")).on_press(|s: &mut State| s.stems.close())
    };
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(folder)
        .child(el().grow(1.0))
        .child(secondary)
        .child(primary_button)
}

/// Catalog stem names come lowercase from the CLI; the design capitalizes them.
pub(crate) fn cap_first(name: &str) -> String {
    let mut c = name.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub(crate) fn model_load_color(p: &Pal, load: &str) -> Color {
    match load {
        "Óptimo" | "Ligero" => p.teal,
        "Ajustado" => c("#F59E0B"),
        _ => p.accent,
    }
}

pub(crate) fn model_desc(model: &stems::Model) -> String {
    let what = if model.filename.contains("htdemucs_6s") {
        t!("Añade Guitar y Piano separados").to_string()
    } else if model.filename.contains("htdemucs") {
        "Vocals, Drums, Bass, Other".to_string()
    } else if model.filename.contains("roformer") {
        t!("BS-Roformer · Máxima fidelidad vocal").to_string()
    } else if model.filename.contains("mdx23c") {
        t!("MDX23C · Voz e instrumental de alta fidelidad").to_string()
    } else {
        t!("Vocals + Instrumental limpio y rápido").to_string()
    };
    what.to_string()
}

pub(crate) fn model_row(s: &State, p: &Pal, model: &stems::Model) -> El {
    let on = s.stems.selected.as_deref() == Some(model.filename.as_str());
    let (vram, ram, load) = stems::estimate(&model.filename);
    let runtime = s.stems.runtime_label(model);
    let accelerated = s.stems.accelerated(model);
    let tint = if accelerated {
        model_load_color(p, load)
    } else {
        p.muted
    };
    let cached = s.stems.cached(model);
    let first = s
        .stems
        .models
        .first()
        .is_some_and(|m| m.filename == model.filename);
    let label = if first {
        t!("Recomendado").to_string()
    } else if load == "Ajustado" {
        t!("Alta carga").to_string()
    } else {
        t!("%{n} stems", n = model.stems.len()).to_string()
    };
    let mut badges = row()
        .gap(6.0)
        .items_center()
        .child(badge(p, &label, if first { p.accent } else { p.muted }));
    if s.stems.gpu().is_some() && !accelerated {
        badges = badges.child(badge(p, t!("Solo CPU"), p.muted));
    }
    let radio = el()
        .w(15.0)
        .h(15.0)
        .radius(7.5)
        .border(1.5, if on { p.accent } else { p.subtle })
        .center();
    let radio = if on {
        radio.child(el().w(7.0).h(7.0).radius(3.5).fill(p.accent))
    } else {
        radio
    };
    let filename = model.filename.clone();
    el().key(format!("model-{}", model.filename))
        .role("radio")
        .label(model.filename.clone())
        .checked(on)
        .w_full()
        .gap(10.0)
        .padding(10.0)
        .radius(9.0)
        .fill(if on { p.accent.alpha(0.10) } else { p.group })
        .border(1.0, if on { p.accent.alpha(0.50) } else { p.line })
        .hover_fill(p.card)
        .on_press(move |s: &mut State| s.stems.selected = Some(filename.clone()))
        .child(radio)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .gap(3.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(model.filename.clone())
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.text)
                                .truncate(),
                        )
                        .child(badges),
                )
                .child(
                    text(model_desc(model))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .truncate(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(dot(tint))
                        .child(
                            text(if accelerated {
                                t!("%{load} · GPU · %{vram} GB VRAM", load = load, vram = format!("{vram:.1}"))
                            } else {
                                t!("%{load} · %{runtime}", load = load, runtime = runtime)
                            })
                            .font(p.t(type_::MONO_CAPTION))
                            .color(tint),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(t!("%{ram} GB RAM", ram = format!("{ram:.1}")))
                                .font(p.t(type_::MONO_CAPTION))
                                .color(p.muted),
                        )
                        .child(badge(p, 
                            if cached {
                                t!("Descargado")
                            } else {
                                t!("Sin descargar")
                            },
                            if cached { p.teal } else { p.muted },
                        )),
                ),
        )
}

pub(crate) fn stem_state_label(state: StemState) -> &'static str {
    match state {
        StemState::Queued => "En cola",
        StemState::Working => "Procesando…",
        StemState::Done => "Listo",
    }
}
