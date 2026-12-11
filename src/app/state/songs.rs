use super::*;

impl State {
    pub(crate) fn duration(&self) -> f64 {
        self.clip.as_ref().map_or(0.0, audio::Clip::secs)
    }

    pub(crate) fn song(&self) -> Option<&library::Song> {
        self.index.and_then(|i| self.lib.songs.get(i))
    }

    pub(crate) fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
    }

    /// Song indexes the sidebar shows, filtered by the search text and the chip.
    pub(crate) fn visible(&self) -> Vec<usize> {
        let needle = self.query.text.trim().to_lowercase();
        (0..self.lib.songs.len())
            .filter(|&i| {
                let song = &self.lib.songs[i];
                let by_chip = match self.filter {
                    Filter::All => true,
                    Filter::Fragments => !song.fragments.is_empty(),
                    Filter::HasStems => self.stems.has_stems(&song.path),
                    Filter::NoStems => !self.stems.has_stems(&song.path),
                };
                by_chip
                    && (needle.is_empty()
                        || song.name().to_lowercase().contains(&needle)
                        || song
                            .folder()
                            .is_some_and(|f| f.to_lowercase().contains(&needle)))
            })
            .collect()
    }

    pub(crate) fn select(&mut self, i: usize) {
        if i >= self.lib.songs.len() {
            return;
        }
        self.engine = None;
        self.engine_song = None;
        self.engine_multi = false;
        self.engine_chan_mix = false;
        self.index = Some(i);
        self.a = None;
        self.b = None;
        self.drag_from = None;
        self.drag_edge = None;
        self.editing = None;
        self.active_frag = None;
        self.draft = None;
        self.renaming = None;
        self.press_seek = false;
        self.tuning = None;
        self.notice = None;
        self.frag_menu_at = None;
        self.join_sel.clear();
        self.frag_filter = None;
        self.tag_edit = TextEdit::new("");
        self.playhead = 0.0;
        self.playing = false;
        self.zoom = 1.0;
        self.view0 = 0.0;
        let path = self.lib.songs[i].path.clone();
        self.detected_bpm = None;
        self.user_bpm = false;
        self.detected_beats = None;
        self.user_beats = false;
        self.tempo_rx = None;
        match audio::load(&path) {
            Ok(clip) => {
                self.lib.songs[i].secs = Some(clip.secs());
                self.detect_tempo(&path, &clip);
                self.clip = Some(clip);
                self.lib.save();
                self.status.clear();
            }
            Err(e) => {
                self.clip = None;
                self.status = t!("No se pudo cargar %{path}: %{e}", path = path.display(), e = e).to_string();
            }
        }
        // a video song shows its pictures; the old player is dropped with the old song
        self.load_video();
        // a new song starts with its own lanes, or none until separation
        self.lanes.clear();
        self.chans.clear();
        self.layout_51 = self.clip.as_ref().is_some_and(|c| c.source_channels > 2);
        self.build_chans();
        self.song_sel.clear();
        self.frag_sel.clear();
        self.frag_menu = None;
        self.stems_rx = None;
        self.stems_loading = false;
        self.stem_count = self.stems.stem_files(&path).len();
        if self.multi {
            self.load_stems();
        }
    }

    /// Looks for the tempo and meter off the UI thread: the drums stem of the
    /// last separation when it left one, otherwise the song itself.
    pub(crate) fn detect_tempo(&mut self, path: &std::path::Path, clip: &audio::Clip) {
        self.tempo_rx = Some(self.tempo_probe(path, clip.samples.clone(), clip.sample_rate));
    }

    pub(crate) fn tempo_probe(
        &self,
        path: &std::path::Path,
        samples: std::sync::Arc<Vec<f32>>,
        rate: u32,
    ) -> Receiver<tempo::Tempo> {
        let drums = self.stems.drums_stem(path);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let found = drums
                .and_then(|p| audio::load(&p).ok())
                .and_then(|c| tempo::analyze(&c.samples, c.sample_rate))
                .or_else(|| tempo::analyze(&samples, rate));
            if let Some(t) = found {
                let _ = tx.send(t);
            }
        });
        rx
    }

    pub(crate) fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut last = None;
        for p in paths {
            last = Some(self.lib.add(p));
        }
        if let Some(i) = last {
            self.select(i);
        }
    }

    /// Drops the song from the library; the file and its stems stay on disk.
    pub(crate) fn remove_song(&mut self, i: usize) {
        if i >= self.lib.songs.len() {
            return;
        }
        let selected = self.index == Some(i);
        self.lib.songs.remove(i);
        self.lib.save();
        self.song_menu = None;
        self.status = t!("Canción quitada de la biblioteca; el archivo sigue en disco.").to_string();
        if selected {
            if self.lib.songs.is_empty() {
                self.clear_song();
            } else {
                self.select(i.min(self.lib.songs.len() - 1));
            }
        } else if self.index.is_some_and(|sel| sel > i) {
            self.index = self.index.map(|sel| sel - 1);
        }
    }

    /// Leaves no song open, e.g. after removing the last one.
    pub(crate) fn clear_song(&mut self) {
        self.engine = None;
        self.engine_song = None;
        self.engine_multi = false;
        self.engine_chan_mix = false;
        self.index = None;
        self.clip = None;
        self.a = None;
        self.b = None;
        self.drag_from = None;
        self.drag_edge = None;
        self.editing = None;
        self.active_frag = None;
        self.draft = None;
        self.renaming = None;
        self.press_seek = false;
        self.tuning = None;
        self.notice = None;
        self.frag_menu_at = None;
        self.join_sel.clear();
        self.frag_filter = None;
        self.playhead = 0.0;
        self.playing = false;
        self.zoom = 1.0;
        self.view0 = 0.0;
        self.detected_bpm = None;
        self.user_bpm = false;
        self.detected_beats = None;
        self.user_beats = false;
        self.tempo_rx = None;
        self.lanes.clear();
        self.chans.clear();
        self.song_sel.clear();
        self.frag_sel.clear();
        self.frag_menu = None;
        self.stems_rx = None;
        self.stems_loading = false;
        self.stem_count = 0;
        self.video = None;
        self.video_on = false;
        self.video_float = false;
        self.video_hover = false;
    }

    /// In-memory song so `--scene demo` and the headless tests never need a file or a device.
    pub(crate) fn load_demo(&mut self) {
        // the demo is in memory: no file, no pictures
        self.video = None;
        self.video_on = false;
        self.video_float = false;
        self.clip = Some(audio::Clip::synthetic(24.0));
        if self.index.is_none() {
            let path = PathBuf::from("demo.wav");
            if let Some(i) = self.lib.songs.iter().position(|s| s.path == path) {
                self.index = Some(i);
            } else {
                self.lib.songs.push(library::Song {
                    path,
                    fragments: Vec::new(),
                    secs: None,
                    added: library::now(),
                });
                self.index = Some(self.lib.songs.len() - 1);
            }
        }
        self.a = Some(6.0);
        self.b = Some(11.5);
        self.looping = true;
        self.playhead = 6.0;
        self.layout_51 = false;
        self.build_chans();
        self.status = t!("Canción de demostración (en memoria).").to_string();
    }
}
