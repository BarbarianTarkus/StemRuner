use super::*;

pub(crate) fn separate_panel(s: &State, p: &Pal, win_w: f32, win_h: f32) -> El {
    let v = sep_view(s, p, win_w, win_h);
    let buttons = sep_buttons(s, p, v.done);
    let mut actions = row().gap(10.0).items_center().flex_wrap().justify_end();
    for button in buttons {
        actions = actions.child(button);
    }
    let footer = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            text(v.hint.clone())
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .truncate(),
        )
        .child(el().grow(1.0))
        .child(actions);
    el().key("stems-separate-overlay")
        .role("dialog")
        .label(t!("Separar stems"))
        .modal(true, |s: &mut State| s.stems.close())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.55))
        .center()
        .child(
            col()
                .key("stems-separate-card")
                .w(v.card_w)
                .max_h((win_h - 24.0).max(200.0))
                .scroll(ScrollSpec::default())
                .padding(18.0)
                .gap(12.0)
                .radius(14.0)
                .fill(p.card)
                .border(1.0, p.line)
                .child(sep_head(p, &v))
                .child(
                    text(v.env_line.clone())
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .truncate(),
                )
                .child(if v.stacked {
                    col()
                        .w_full()
                        .gap(12.0)
                        .child(sep_models(p, &v))
                        .child(sep_progress(p, &v))
                } else {
                    row()
                        .w_full()
                        .gap(16.0)
                        .child(sep_models(p, &v))
                        .child(sep_progress(p, &v))
                })
                .child(el().h(2.0))
                .child(footer),
        )
}

/// Everything the separation dialog derives before drawing any of it.
pub(crate) struct SepView {
    song: String,
    badge_label: String,
    ready: bool,
    env_line: String,
    models: Vec<El>,
    filters: Vec<El>,
    have: usize,
    total: usize,
    stem_rows: Vec<El>,
    stems: usize,
    pct: f32,
    progress_note: String,
    err_note: String,
    timing: Option<String>,
    hint: String,
    done: bool,
    usage: Option<Usage>,
    ram_gb: f32,
    vram_gb: f32,
    card_w: f32,
    side_w: f32,
    list_h: f32,
    stems_h: f32,
    stacked: bool,
    busy: bool,
}

pub(crate) fn sep_view(s: &State, p: &Pal, win_w: f32, win_h: f32) -> SepView {
    let stacked = win_w < 760.0;
    let card_w = if stacked {
        (win_w - 24.0).clamp(320.0, 1100.0)
    } else {
        (win_w - 48.0).clamp(660.0, 1100.0)
    };
    let side_w = if stacked {
        card_w - 36.0
    } else {
        (card_w * 0.30).clamp(240.0, 320.0)
    };
    let list_h = if stacked {
        150.0
    } else {
        (win_h - 360.0).clamp(150.0, 330.0)
    };
    let stems_h = if stacked {
        120.0
    } else {
        (win_h - 520.0).clamp(60.0, 160.0)
    };
    let song = s.song().map(library::Song::name).unwrap_or_default();
    let done = s
        .song()
        .is_some_and(|song| !s.stems.separating && s.stems.outputs_for(&song.path));
    let badge_label = s.clip.as_ref().map_or_else(
        || "FLAC".to_string(),
        |clip| format!("{:.1} kHz · FLAC", clip.sample_rate as f32 / 1000.0),
    );
    let models: Vec<El> = s
        .stems
        .visible_models()
        .iter()
        .map(|m| model_row(s, p, m))
        .collect();
    let (have, total) = s.stems.cached_count();
    let filters: Vec<El> = StemFilter::ALL
        .iter()
        .map(|f| {
            let f = *f;
            let on = s.stems.filter == f;
            let mut b = tag_chip(p, format!("stem-filter-{}", f.label()), t!(f.label()), on);
            b = b.on_press(move |s: &mut State| s.stems.filter = f);
            b
        })
        .collect();
    let separator = s
        .stems
        .model()
        .map(|m| m.filename.clone())
        .unwrap_or_else(|| "—".into());
    let stems_list: Vec<(String, StemState)> = if s.stems.separating {
        s.stems.sep_stems.clone()
    } else if done {
        let names: Vec<String> = if s.stems.sep_stems.is_empty() {
            s.stems.model().map(|m| m.stems.clone()).unwrap_or_default()
        } else {
            s.stems.sep_stems.iter().map(|(n, _)| n.clone()).collect()
        };
        names
            .into_iter()
            .map(|n| (n, StemState::Done))
            .collect()
    } else {
        s.stems
            .model()
            .map(|m| {
                m.stems
                    .iter()
                    .map(|n| (n.clone(), StemState::Queued))
                    .collect()
            })
            .unwrap_or_default()
    };
    let stem_rows: Vec<El> = stems_list
        .iter()
        .map(|(name, state)| {
            let color = match state {
                StemState::Done => p.teal,
                StemState::Working => p.accent,
                StemState::Queued => p.muted,
            };
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(dot(color))
                .child(text(cap_first(name)).font(p.t(type_::BODY)).color(p.text))
                .child(el().grow(1.0))
                .child(
                    text(stem_state_label(*state))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(color),
                )
        })
        .collect();
    let progress = if s.stems.separating {
        s.stems.sep_pct
    } else if done {
        100.0
    } else {
        0.0
    };
    let progress_note = if s.stems.sep_note.is_empty() {
        t!("Listo para empezar.").to_string()
    } else {
        s.stems.sep_note.clone()
    };
    let err_note = s.stems.error.clone().unwrap_or_default();
    let timing = if s.stems.separating {
        match (s.stems.sep_elapsed(), s.stems.sep_est) {
            (Some(t), Some(total)) => Some(format!("{} / ~{}", minutes(t), minutes(total))),
            (Some(t), None) => Some(minutes(t)),
            _ => None,
        }
    } else if !done && err_note.is_empty() {
        Some(s.stems.estimate(s.duration()).map_or_else(
            || t!("Primera vez con este modelo").to_string(),
            |e| {
                let runs = if e.runs == 1 {
                    t!("1 ejecución").to_string()
                } else {
                    t!("%{n} ejecuciones", n = e.runs).to_string()
                };
                t!("≈ %{time} · %{runs}", time = minutes(e.secs), runs = runs).to_string()
            },
        ))
    } else {
        None
    };
    let hint = if s.stems.separating {
        t!("Puedes cerrar y seguir practicando.").to_string()
    } else if done {
        t!(
            "Modelo: %{model} · %{n} pistas escritas",
            model = separator,
            n = s.stems.outputs.len()
        )
        .to_string()
    } else {
        t!(
            "Modelo: %{model} · Puedes cerrar y seguir practicando",
            model = separator
        )
        .to_string()
    };
    let env_line = if s.stems.env.is_some() {
        format!(
            "audio-separator · {} / {} ({})",
            s.stems.hw.ram_label(),
            s.stems.hw.gpu_label(),
            s.stems.device_label()
        )
    } else {
        t!("Entorno aún no instalado").to_string()
    };
    SepView {
        song,
        badge_label,
        ready: s.stems.env.is_some(),
        env_line,
        models,
        filters,
        have,
        total,
        stem_rows,
        stems: stems_list.len(),
        pct: progress,
        progress_note,
        err_note,
        timing,
        hint,
        done,
        usage: s.stems.usage,
        ram_gb: s.stems.hw.ram_gb,
        vram_gb: s.stems.hw.vram_gb,
        card_w,
        side_w,
        list_h,
        stems_h,
        stacked,
        busy: s.stems.separating,
    }
}

pub(crate) fn sep_buttons(s: &State, p: &Pal, done: bool) -> Vec<El> {
    let close_label = if s.stems.separating {
        t!("Cancelar")
    } else {
        t!("Cerrar")
    };
    let cancel =
        outlined(p, "stems-separate-cancel", close_label).on_press(|s: &mut State| {
            if s.stems.separating {
                s.stems.cancel();
            } else {
                s.stems.close();
            }
        });
    let open = if s.stems.outputs.is_empty() {
        outlined(p, "stems-open", t!("Abrir carpeta de stems")).disabled(true)
    } else {
        outlined(p, "stems-open", t!("Abrir carpeta de stems")).on_press(|s: &mut State| {
            if let Some(path) = s.stems.outputs.first() {
                crate::reveal(path, false);
            }
        })
    };
    let can_start = !s.stems.separating && s.song().is_some() && s.stems.model().is_some();
    let start_label = if s.stems.separating {
        t!("Separando…")
    } else if done {
        t!("Separar otra vez")
    } else {
        t!("Iniciar separación")
    };
    let start = if can_start {
        let button = if done {
            outlined(p, "stems-separate-start", start_label)
        } else {
            primary(p, "stems-separate-start", start_label)
        };
        button.on_press(|s: &mut State| {
            if let Some(path) = s.song().map(|song| song.path.clone()) {
                s.stems.separate(&path, s.duration());
            }
        })
    } else {
        outlined(p, "stems-separate-start", start_label).disabled(true)
    };
    let mut buttons = vec![cancel, open, start];
    if done {
        buttons.push(
            primary(p, "stems-to-multi", t!("Ir al multitrack")).on_press(|s: &mut State| {
                s.set_multi(true);
                s.stems.close();
            }),
        );
    }
    buttons
}

pub(crate) fn sep_head(p: &Pal, v: &SepView) -> El {
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(t!("Separar Stems · %{song}", song = v.song))
                .font(p.t(type_::TITLE))
                .color(p.text)
                .truncate()
                .max_w(v.card_w - 320.0),
        )
        .child(badge(p, &v.badge_label, p.muted))
        .child(el().grow(1.0))
        .child(dot(if v.ready { p.teal } else { p.muted }))
        .child(
            text(if v.ready {
                t!("Entorno listo")
            } else {
                t!("Entorno sin instalar")
            })
            .font(p.t(type_::MONO_CAPTION))
            .color(if v.ready { p.teal } else { p.muted }),
        )
}

/// Left column: the model catalog, its filters and the folder picker.
pub(crate) fn sep_models(p: &Pal, v: &SepView) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text(t!("MODELOS DISPONIBLES"))
                        .font(p.t(type_::SECTION))
                        .color(p.muted),
                )
                .child(el().grow(1.0))
                .children(if v.card_w < 900.0 {
                    Vec::new()
                } else {
                    vec![
                        text(t!("%{have} de %{total} descargados", have = v.have, total = v.total))
                            .font(p.t(type_::MONO_CAPTION))
                            .color(p.muted)
                            .truncate(),
                    ]
                })
                .child(
                    flat(p, "stems-models", t!("Usar modelos descargados…")).on_press_tx(
                        |s: &mut State, tx: &mut Tx| {
                            let options = FileDialogOptions {
                                title: t!("Elige un modelo ya descargado").to_string(),
                                directory: Some(s.stems.models_dir.clone()),
                                file_name: None,
                                filters: vec![(
                                    "Modelos".into(),
                                    ["ckpt", "onnx", "pth", "yaml", "th"]
                                        .map(String::from)
                                        .to_vec(),
                                )],
                                add_to_recent: true,
                                allow_directories: false,
                                filter_label: None,
                            };
                            tx.open_file(options, |s: &mut State, result, _tx| match result {
                                Ok(Some(file)) => {
                                    if let Some(dir) = file.parent() {
                                        s.settings.stem_models = Some(dir.to_path_buf());
                                        s.settings.save();
                                        s.stems.set_models_dir(dir.to_path_buf());
                                    }
                                }
                                Ok(None) => {}
                                Err(e) => s.stems.error = Some(t!("Diálogo: %{e}", e = e).to_string()),
                            });
                        },
                    ),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .children(v.filters.iter().cloned()),
        )
        .child(
            col()
                .key("stems-model-list")
                .role("radiogroup")
                .label(t!("Modelos disponibles"))
                .w_full()
                .min_w(0.0)
                .min_h(0.0)
                .max_h(v.list_h)
                .gap(6.0)
                .scroll(ScrollSpec::default())
                .children(v.models.iter().cloned()),
        )
}

/// One "RECURSOS" line: label, proportional bar and value.
fn usage_row(p: &Pal, key: &'static str, label: &str, frac: f32, value: String) -> El {
    row()
        .key(key)
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(label)
                .font(p.t(type_::MONO_CAPTION))
                .color(p.subtle)
                .w(38.0),
        )
        .child(
            el()
                .grow(1.0)
                .min_w(0.0)
                .child(progress_bar(p, frac.clamp(0.0, 1.0), 4.0)),
        )
        .child(
            text(value)
                .font(p.t(type_::MONO_CAPTION))
                .color(p.text)
                .truncate(),
        )
}

/// Right column: progress, error, timing and the resulting stems.
pub(crate) fn sep_progress(p: &Pal, v: &SepView) -> El {
    col()
        .key("stems-progress")
        .w(v.side_w)
        .min_h(0.0)
        .gap(9.0)
        .busy(v.busy)
        .padding(12.0)
        .radius(10.0)
        .fill(p.group)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(t!("Progreso")).font(p.t(type_::LABEL)).color(p.muted))
                .child(el().grow(1.0))
                .child(
                    text(format!("{:.0}%", v.pct))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.text),
                ),
        )
        .child(progress_bar(p, v.pct / 100.0, 6.0))
        .child(
            text(v.progress_note.clone())
                .font(p.t(type_::MONO_CAPTION))
                .color(p.muted)
                .truncate(),
        )
        .children(v.timing.as_ref().map_or_else(Vec::new, |t| {
            vec![
                text(t)
                    .key("stems-estimate")
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.subtle)
                    .truncate(),
            ]
        }))
        .children(if v.err_note.is_empty() {
            Vec::new()
        } else {
            vec![
                text(v.err_note.clone())
                    .font(p.t(type_::MONO_CAPTION))
                    .color(c("#F87171")),
            ]
        })
        .children(if v.done {
            vec![col()
                .key("stems-done")
                .role("status")
                .w_full()
                .gap(4.0)
                .padding(9.0)
                .radius(8.0)
                .fill(p.teal.alpha(0.12))
                .border(1.0, p.teal.alpha(0.45))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(dot(p.teal))
                        .child(
                            text(t!("Separación completada"))
                                .font(p.t(type_::LABEL))
                                .color(p.teal),
                        ),
                )
                .child(
                    text(t!("Abre el multitrack para practicar cada pista."))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .wrap(),
                )]
        } else {
            Vec::new()
        })
        .child(el().w_full().h(1.0).fill(p.line))
        .child(text(t!("RECURSOS")).font(p.t(type_::SECTION)).color(p.muted))
        .children(match v.usage {
            None => vec![
                text(t!("Midiendo…"))
                    .key("usage-wait")
                    .font(p.t(type_::MONO_CAPTION))
                    .color(p.subtle),
            ],
            Some(u) => vec![
                usage_row(
                    p,
                    "usage-cpu",
                    "CPU",
                    u.cpu / 100.0,
                    format!("{:.0} %", u.cpu),
                ),
                usage_row(
                    p,
                    "usage-ram",
                    "RAM",
                    u.ram / v.ram_gb.max(1.0),
                    format!("{:.1} / {:.0} GB", u.ram, v.ram_gb),
                ),
                usage_row(
                    p,
                    "usage-gpu",
                    "GPU",
                    u.gpu / 100.0,
                    format!("{:.0} %", u.gpu),
                ),
                usage_row(
                    p,
                    "usage-vram",
                    "VRAM",
                    u.vram / v.vram_gb.max(1.0),
                    format!("{:.1} / {:.0} GB", u.vram, v.vram_gb),
                ),
            ],
        })
        .child(el().w_full().h(1.0).fill(p.line))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text(t!("PISTAS RESULTANTES"))
                        .font(p.t(type_::SECTION))
                        .color(p.muted)
                        .truncate(),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!("{} stems · FLAC", v.stems))
                        .font(p.t(type_::MONO_CAPTION))
                        .color(p.muted)
                        .truncate(),
                ),
        )
        .child(
            col()
                .key("stems-result-list")
                .w_full()
                .min_h(0.0)
                .max_h(v.stems_h)
                .gap(6.0)
                .scroll(ScrollSpec::default())
                .children(v.stem_rows.iter().cloned()),
        )
}

/// Right-click menu on a song row: only the library entry, never the files.
pub(crate) fn song_menu(s: &State, p: &Pal, i: usize) -> El {
    let song = &s.lib.songs[i];
    let path = song.path.clone();
    let stems_dir = s
        .stems
        .stem_files(&path)
        .first()
        .and_then(|(_, file)| file.parent().map(|d| d.to_path_buf()));

    let mut panel = col()
        .key("song-menu")
        .role("menu")
        .label(song.name())
        .anchored(format!("song-{i}"), Side::Left, Align::Start, 6.0)
        .w(248.0)
        .padding(6.0)
        .gap(2.0)
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line)
        .child(
            menuitem(p, "song-menu-remove", t!("Eliminar de la biblioteca"), true)
                .on_press(move |s: &mut State| s.remove_song(i)),
        )
        .child(
            menuitem(
                p,
                "song-menu-reveal",
                t!("Abrir canción en el Explorador"),
                true,
            )
            .on_press(move |s: &mut State| {
                if let Some(song) = s.lib.songs.get(i) {
                    crate::reveal(&song.path, true);
                }
                s.song_menu = None;
            }),
        );
    panel = match stems_dir {
        Some(dir) => panel.child(
            menuitem(p, "song-menu-stems", t!("Abrir carpeta de stems"), true).on_press(
                move |s: &mut State| {
                    crate::reveal(&dir, false);
                    s.song_menu = None;
                },
            ),
        ),
        None => panel.child(menuitem(
            p,
            "song-menu-stems",
            t!("Abrir carpeta de stems"),
            false,
        )),
    };

    el().key("song-menu-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.001))
        .on_press(|s: &mut State| s.song_menu = None)
        .child(panel)
}
