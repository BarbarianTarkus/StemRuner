use super::*;

impl Stems {
    pub(crate) fn history_path(&self) -> PathBuf {
        self.base.join("separations.json")
    }

    pub(crate) fn load_history(&mut self) {
        self.history = std::fs::read(self.history_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    }

    pub(crate) fn save_history(&self) {
        if let Ok(bytes) = serde_json::to_vec(&self.history) {
            let _ = std::fs::create_dir_all(&self.base);
            let _ = std::fs::write(self.history_path(), bytes);
        }
    }

    /// How long this song should take with the selected model, from past runs
    /// on the same device: the median pace so one busy-GPU run does not skew it.
    pub(crate) fn estimate(&self, audio_secs: f64) -> Option<Estimate> {
        let model = self.model()?;
        if audio_secs <= 0.0 {
            return None;
        }
        let device = self.device_key();
        let mut rates: Vec<f64> = self
            .history
            .iter()
            .filter(|r| r.model == model.filename && r.device == device && r.audio_secs > 0.0)
            .rev()
            .take(5)
            .map(|r| r.wall_secs / r.audio_secs)
            .collect();
        if rates.is_empty() {
            return None;
        }
        let runs = rates.len();
        rates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some(Estimate {
            secs: audio_secs * rates[runs / 2],
            runs,
        })
    }

    /// Seconds since the running separation started, for the "elapsed / total" line.
    pub(crate) fn sep_elapsed(&self) -> Option<f64> {
        self.sep_started.map(|t| t.elapsed().as_secs_f64())
    }

    pub(crate) fn record_run(&mut self) {
        let Some(started) = self.sep_started.take() else {
            return;
        };
        let wall = started.elapsed().as_secs_f64();
        if wall <= 0.0 || self.sep_audio <= 0.0 {
            return;
        }
        self.history.push(SepRecord {
            model: self.sep_model.clone(),
            device: self.sep_device.clone(),
            audio_secs: self.sep_audio,
            wall_secs: wall,
            at: crate::library::now(),
        });
        let keep = self.history.len().saturating_sub(20);
        self.history.drain(..keep);
        self.save_history();
    }
}
