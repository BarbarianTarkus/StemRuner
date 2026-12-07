use super::*;

impl Stems {
    pub(crate) fn model(&self) -> Option<&Model> {
        let filename = self.selected.as_deref()?;
        self.models.iter().find(|m| m.filename == filename)
    }

    pub(crate) fn visible_models(&self) -> Vec<&Model> {
        let n = self.filter.count();
        self.models
            .iter()
            .filter(|m| n.is_none_or(|n| m.stems.len() == n))
            .collect()
    }

    pub(crate) fn cached_count(&self) -> (usize, usize) {
        (
            self.models.iter().filter(|m| self.cached(m)).count(),
            self.models.len(),
        )
    }

    pub(crate) fn cached(&self, model: &Model) -> bool {
        let path = self.models_dir.join(&model.filename);
        if !path.exists() {
            return false;
        }
        // Demucs ships a tiny YAML next to the weights it names; the YAML alone
        // does not mean the model is downloaded.
        if model.filename.ends_with(".yaml") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Some(th) = text
                    .split(|c: char| {
                        !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
                    })
                    .find(|s| s.ends_with(".th"))
                {
                    return self.models_dir.join(th).exists();
                }
            }
        }
        true
    }

    /// The drums stem of `input` from the last separation, when it is still on disk.
    pub(crate) fn drums_stem(&self, input: &Path) -> Option<PathBuf> {
        let song = input.file_stem()?.to_string_lossy().to_string();
        self.outputs
            .iter()
            .find(|p| {
                let file = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                // stems/<song>/<model>/<song> (drums).flac
                let owner = p
                    .ancestors()
                    .nth(2)
                    .and_then(|a| a.file_name())
                    .map(|n| n.to_string_lossy().to_string());
                file.contains("drum") && owner.as_deref() == Some(song.as_str())
            })
            .cloned()
            .or_else(|| {
                // a separation from an earlier session is only on disk
                self.stem_files(input)
                    .into_iter()
                    .find(|(name, _)| name == "Drums")
                    .map(|(_, path)| path)
            })
    }

    /// True when the last separation wrote its stems for `input`; false for the
    /// outputs of a run on another song, so the picker does not show them as done.
    pub(crate) fn outputs_for(&self, input: &Path) -> bool {
        let (Some(first), Some(song)) = (self.outputs.first(), input.file_stem()) else {
            return false;
        };
        first.starts_with(self.base.join("stems").join(song))
    }

    /// Stems already separated for `input`, one per lane, in the usual order
    /// (vocals, drums, bass, other, guitar, piano). With several model folders the
    /// most recently written file of each name wins.
    /// True when some model already wrote a stem file for this song; cheap, safe to call while listing.
    pub(crate) fn has_stems(&self, input: &Path) -> bool {
        let Some(song) = input.file_stem() else {
            return false;
        };
        let Ok(dir) = std::fs::read_dir(self.base.join("stems").join(song)) else {
            return false;
        };
        dir.filter_map(|e| e.ok()).any(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("flac"))
        })
    }

    pub(crate) fn stem_files(&self, input: &Path) -> Vec<(String, PathBuf)> {
        let Some(song) = input.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            return Vec::new();
        };
        let Ok(models) = std::fs::read_dir(self.base.join("stems").join(song)) else {
            return Vec::new();
        };
        let mut found: Vec<(u64, String, PathBuf)> = Vec::new();
        for model in models.flatten() {
            let Ok(files) = std::fs::read_dir(model.path()) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(ext.as_str(), "flac" | "wav" | "mp3" | "m4a") {
                    continue;
                }
                let at = file
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                found.push((at, lane_name(&path), path));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        let mut lanes: Vec<(String, PathBuf)> = Vec::new();
        for (_, name, path) in found {
            if !lanes.iter().any(|(seen, _)| *seen == name) {
                lanes.push((name, path));
            }
        }
        lanes.sort_by_key(|(name, _)| lane_rank(name));
        lanes
    }
}
