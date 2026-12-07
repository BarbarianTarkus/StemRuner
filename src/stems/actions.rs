use super::*;

impl Stems {
    pub(crate) fn install(&mut self) {
        if self.busy {
            return;
        }
        let variant = if self.hw.vram_gb >= 2.0 { "dml" } else { "cpu" };
        self.error = None;
        self.busy = true;
        self.step = 0;
        self.pct = 0.0;
        self.note = t!("Preparando la instalación…").to_string();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let base = self.base.clone();
        let models_dir = self.models_dir.clone();
        std::thread::spawn(move || install_worker(base, models_dir, variant, tx, cancel));
    }

    pub(crate) fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if self.busy {
            self.note = t!("Cancelando…").to_string();
        }
    }

    /// Run the separator on `input` with the picked model, writing FLAC stems under
    /// the base folder.
    pub(crate) fn separate(&mut self, input: &Path, audio_secs: f64) {
        if self.separating {
            return;
        }
        let Some(model) = self.model().cloned() else {
            return;
        };
        let Some(exe) = self.exe() else {
            self.show_separate = false;
            self.show_install = true;
            return;
        };
        let use_dml = self.dml() && self.accelerated(&model);
        let out = self
            .base
            .join("stems")
            .join(input.file_stem().unwrap_or_default())
            .join(
                model
                    .filename
                    .trim_end_matches(".yaml")
                    .trim_end_matches(".onnx")
                    .trim_end_matches(".ckpt"),
            );
        self.sep_pct = 0.0;
        self.sep_note = t!("Preparando el modelo…").to_string();
        self.sep_est = self.estimate(audio_secs).map(|e| e.secs);
        self.sep_audio = audio_secs;
        self.sep_model = model.filename.clone();
        self.sep_device = self.device_key().to_string();
        self.sep_started = Some(Instant::now());
        self.outputs.clear();
        self.sep_stems = model
            .stems
            .iter()
            .map(|s| (s.clone(), StemState::Queued))
            .collect();
        self.separating = true;
        self.error = None;
        self.start_usage();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let models_dir = self.models_dir.clone();
        let input = input.to_path_buf();
        std::thread::spawn(move || {
            separate_worker(SepJob {
                models_dir,
                exe,
                use_dml,
                input,
                out,
                model,
                tx,
                cancel,
            })
        });
    }

    /// Start sampling the machine while the picker is open.
    pub(crate) fn start_usage(&mut self) {
        if self.usage_rx.is_some() {
            return;
        }
        let (rx, stop) = usage::start();
        self.usage_rx = Some(rx);
        self.usage_stop = Some(stop);
    }

    pub(crate) fn stop_usage(&mut self) {
        if let Some(stop) = self.usage_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.usage_rx = None;
        self.usage = None;
    }

    /// Drain worker messages; true when the UI has something new to draw.
    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        if let Some(rx) = &self.usage_rx {
            let mut latest = None;
            while let Ok(sample) = rx.try_recv() {
                latest = Some(sample);
            }
            if latest.is_some() {
                self.usage = latest;
            }
            tx.wake_after(Duration::from_millis(250));
        }
        let Some(rx) = &self.rx else { return false };
        let msgs: Vec<Msg> = rx.try_iter().collect();
        if msgs.is_empty() {
            if self.busy || self.separating || self.probing {
                tx.wake_after(Duration::from_millis(120));
                // keep drawing while a separation runs so its clock advances
                return self.separating;
            }
            return false;
        }
        let mut done = false;
        for msg in msgs {
            match msg {
                Msg::Progress(step, pct, note) => {
                    self.step = step;
                    self.pct = pct;
                    self.note = note;
                }
                Msg::Installed(env) => {
                    self.env = Some(env);
                    self.busy = false;
                    self.step = 4;
                    self.pct = 100.0;
                    self.note = t!("Entorno listo.").to_string();
                    done = true;
                }
                Msg::Probed(variant, name) => {
                    self.probing = false;
                    if let Some(env) = &mut self.env {
                        env.variant = variant;
                    }
                    self.device = name;
                    done = true;
                }
                Msg::Catalog(models) => {
                    self.models = curate(models);
                    if self.selected.is_none() {
                        self.selected = self.models.first().map(|m| m.filename.clone());
                    }
                }
                Msg::Sep(pct, note) => {
                    self.sep_pct = pct;
                    self.sep_note = note;
                }
                Msg::SepStems(stems) => self.sep_stems = stems,
                Msg::SepDone(outputs) => {
                    self.sep_pct = 100.0;
                    self.sep_note = t!("%{n} pistas escritas.", n = outputs.len()).to_string();
                    self.sep_stems
                        .iter_mut()
                        .for_each(|(_, st)| *st = StemState::Done);
                    self.outputs = outputs;
                    self.separating = false;
                    self.record_run();
                    done = true;
                }
                Msg::Fail(e) => {
                    if e == crate::stems::install::CANCELLED {
                        self.sep_note = t!("Separación cancelada.").to_string();
                        self.note = t!("Instalación cancelada.").to_string();
                    } else {
                        self.error = Some(e);
                    }
                    self.sep_started = None;
                    self.sep_est = None;
                    self.busy = false;
                    self.separating = false;
                    self.probing = false;
                    done = true;
                }
            }
        }
        if done {
            self.rx = None;
            self.refresh();
        }
        if self.busy || self.separating || self.probing {
            tx.wake_after(Duration::from_millis(120));
        }
        true
    }
}
