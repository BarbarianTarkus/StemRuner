use super::*;

pub(crate) fn settings_panel(s: &State, p: &Pal, win_w: f32) -> El {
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
                        .child(text(shown).font(type_::MONO_CAPTION).color(if capturing {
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
        .label("Atajos de teclado")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w((win_w - 48.0).clamp(360.0, 430.0))
                .padding(18.0)
                .gap(10.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(text("Atajos").font(type_::TITLE).color(p.text))
                .child(
                    text("Pulsa un atajo y luego la tecla nueva. Esc cancela. Los atajos no actúan mientras escribes en un campo de texto.")
                        .font(type_::MONO_CAPTION)
                        .color(p.muted)
                        .wrap(),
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

pub(crate) fn install_step(s: &State, p: &Pal, i: usize, title: &str, sub: &str) -> El {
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
            .font(type_::MONO_CAPTION)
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
                .child(text(title).font(type_::LABEL).color(p.text).truncate()),
        )
        .child(
            text(sub)
                .font(type_::MONO_CAPTION)
                .color(p.muted)
                .truncate(),
        )
}

pub(crate) fn install_panel(s: &State, p: &Pal, win_w: f32) -> El {
    let info = install_info(s, p);
    el().key("stems-install-overlay")
        .role("dialog")
        .label("Configurar motor de separación de stems")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .w((win_w - 48.0).clamp(560.0, 720.0))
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
                            text("StemRuner instalará un Python 3.11 portable y un entorno aislado con python-audio-separator.")
                                .font(type_::MONO_CAPTION)
                                .color(p.muted)
                                .wrap(),
                        )
                        .child(
                            text("No modifica tu sistema ni requiere abrir una consola.")
                                .font(type_::MONO_CAPTION)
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
    label: &'static str,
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
        format!("~{:.1} GB · {:.1} GB libres", stems::NEEDED_GB, hw.free_gb)
    } else {
        format!("~{:.1} GB · espacio desconocido", stems::NEEDED_GB)
    };
    let note_color = if s.stems.error.is_some() {
        c("#F87171")
    } else {
        p.muted
    };
    let note = s.stems.error.clone().unwrap_or_else(|| {
        if ready {
            format!("Entorno listo en {}", s.stems.base.display())
        } else {
            s.stems.note.clone()
        }
    });
    InstallInfo {
        label: if ready {
            "Listo"
        } else if busy {
            "Instalando"
        } else {
            "Pendiente"
        },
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
            text("Configurar motor de separación de stems")
                .font(type_::TITLE)
                .color(p.text),
        )
        .child(badge("1 sola vez", p.muted))
        .child(el().grow(1.0))
        .child(badge(info.label, info.color))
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
            "Hardware",
            format!("{} · {}", hw.ram_label(), hw.gpu_label()),
            p.text,
        ))
        .child(spec_row(p, "Aceleración", hw.accel_label(), p.text))
        .child(spec_row(
            p,
            "Espacio",
            info.space.clone(),
            if info.tight { amber } else { p.text },
        ))
        .child(
            text("Aceleración automática solo con DirectML (experimental). ROCm exige un PyTorch ROCm instalado a mano.")
                .font(type_::MONO_CAPTION)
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
                        .font(type_::MONO_CAPTION)
                        .color(info.note_color)
                        .truncate(),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!("{:.0}%", if ready { 100.0 } else { s.stems.pct }))
                        .font(type_::MONO_CAPTION)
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
        .child(install_step(s, p, 0, "Python 3.11", "Portable · ~42 MB"))
        .child(install_step(
            s,
            p,
            1,
            "venv aislado",
            "Sin tocar el sistema",
        ))
        .child(install_step(
            s,
            p,
            2,
            "audio-separator",
            "Con PyTorch y ONNX",
        ))
        .child(install_step(
            s,
            p,
            3,
            "Catálogo JSON",
            "Modelos disponibles",
        ))
}

/// Shortcut for people who already have a ROCm audio-separator venv.
pub(crate) fn install_existing(p: &Pal) -> El {
    row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            outlined(p, "stems-existing", "Usar entorno existente…").on_press_tx(
                |s: &mut State, tx: &mut Tx| {
                    let options = FileDialogOptions {
                        title: "Carpeta del venv con audio-separator".into(),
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
                        Err(e) => s.stems.error = Some(format!("Diálogo: {e}")),
                    });
                },
            ),
        )
        .child(
            text("¿Ya instalaste audio-separator con ROCm? Elige su venv.")
                .font(type_::MONO_CAPTION)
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
        .label("Elegir carpeta de caché…")
        .px(12.0)
        .py(8.0)
        .radius(9.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.group)
        .on_press_tx(|s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "Carpeta del entorno de separación".into(),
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
                Err(e) => s.stems.error = Some(format!("Diálogo: {e}")),
            });
        })
        .child(
            text("Elegir carpeta de caché…")
                .font(type_::BODY)
                .color(p.text),
        );
    let primary_button = if ready {
        primary(p, "stems-install-close", "Cerrar").on_press(|s: &mut State| s.stems.close())
    } else if busy {
        primary(p, "stems-install-busy", "Instalando…").disabled(true)
    } else {
        primary(p, "stems-install", "Instalar entorno automáticamente")
            .on_press(|s: &mut State| s.stems.install())
    };
    let secondary = if busy {
        outlined(p, "stems-install-cancel", "Cancelar").on_press(|s: &mut State| s.stems.cancel())
    } else {
        outlined(p, "stems-install-later", "Ahora no").on_press(|s: &mut State| s.stems.close())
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
        "Añade Guitar y Piano separados"
    } else if model.filename.contains("htdemucs") {
        "Vocals, Drums, Bass, Other"
    } else if model.filename.contains("roformer") {
        "BS-Roformer · Máxima fidelidad vocal"
    } else if model.filename.contains("mdx23c") {
        "MDX23C · Voz e instrumental de alta fidelidad"
    } else {
        "Vocals + Instrumental limpio y rápido"
    };
    what.to_string()
}

pub(crate) fn model_row(s: &State, p: &Pal, model: &stems::Model) -> El {
    let on = s.stems.selected.as_deref() == Some(model.filename.as_str());
    let (vram, ram, load) = stems::estimate(&model.filename);
    let runtime = s.stems.runtime(model);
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
        "Recomendado".to_string()
    } else if load == "Ajustado" {
        "Alta carga".to_string()
    } else {
        format!("{} stems", model.stems.len())
    };
    let mut badges = row()
        .gap(6.0)
        .items_center()
        .child(badge(&label, if first { p.accent } else { p.muted }));
    if s.stems.gpu().is_some() && !accelerated {
        badges = badges.child(badge("Solo CPU", p.muted));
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
                                .font(type_::MONO_CAPTION)
                                .color(p.text)
                                .truncate(),
                        )
                        .child(badges),
                )
                .child(
                    text(model_desc(model))
                        .font(type_::MONO_CAPTION)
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
                                format!("{load} · GPU · {vram:.1} GB VRAM")
                            } else {
                                format!("{load} · {runtime}")
                            })
                            .font(type_::MONO_CAPTION)
                            .color(tint),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(format!("{ram:.1} GB RAM"))
                                .font(type_::MONO_CAPTION)
                                .color(p.muted),
                        )
                        .child(badge(
                            if cached {
                                "Descargado"
                            } else {
                                "Sin descargar"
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
