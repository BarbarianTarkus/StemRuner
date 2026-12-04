use super::*;

impl State {
    pub(crate) fn sync_engine(&mut self) {
        if let Some(e) = &self.engine {
            e.speed(self.speed);
            e.region(self.region());
            e.gap(self.gap);
        }
    }

    /// Multitrack only once its lanes are decoded; until then the plain mix plays.
    pub(crate) fn multi_active(&self) -> bool {
        self.multi && !self.lanes.is_empty()
    }

    /// Stems already on disk for the selected song, decoded off the UI thread.
    pub(crate) fn load_stems(&mut self) {
        let Some(song) = self.song() else { return };
        let files = self.stems.stem_files(&song.path);
        self.stem_count = files.len();
        self.lanes.clear();
        self.stems_rx = None;
        self.stems_loading = false;
        if files.is_empty() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.stems_loading = true;
        self.stems_rx = Some(rx);
        std::thread::spawn(move || {
            for (name, path) in files {
                if let Ok(clip) = audio::load(&path) {
                    let _ = tx.send((name, clip));
                }
            }
        });
    }

    /// New stems on disk (a separation just ended) replace the lanes lazily.
    pub(crate) fn refresh_stems(&mut self) {
        let Some(song) = self.song() else { return };
        let path = song.path.clone();
        let found = self.stems.stem_files(&path).len();
        let grew = found > self.stem_count;
        if found != self.stem_count {
            self.stem_count = found;
            if self.multi {
                self.load_stems();
            }
        }
        // Fresh drums give the detector a cleaner pulse and bar pattern.
        if grew {
            if let Some(clip) = &self.clip {
                self.tempo_rx =
                    Some(self.tempo_probe(&path, clip.samples.clone(), clip.sample_rate));
            }
        }
    }

    /// Switch between the plain mix and the separated lanes.
    pub(crate) fn set_multi(&mut self, on: bool) {
        if self.multi == on {
            return;
        }
        self.multi = on;
        if on {
            self.load_stems();
            if self.stem_count == 0 {
                self.status = "Sin stems para esta canción: sepáralos primero.".into();
            }
        } else {
            self.lanes.clear();
            self.stems_rx = None;
            self.stems_loading = false;
            self.status.clear();
        }
        self.rebuild_engine();
    }

    /// Drops the open stream and opens it again with the current mode, keeping the spot.
    pub(crate) fn rebuild_engine(&mut self) {
        if self.engine.is_none() {
            return;
        }
        let (playing, at) = (self.playing, self.playhead);
        self.engine = None;
        self.ensure_engine();
        if let Some(e) = &self.engine {
            e.seek(at);
            e.play(playing);
        }
        self.sync_engine();
    }

    /// Rebuilds the Normal mode lanes from the open clip and the chosen layout.
    pub(crate) fn build_chans(&mut self) {
        self.chans.clear();
        let Some(clip) = self.clip.as_ref() else {
            return;
        };
        let (rate, surround) = (clip.sample_rate, clip.source_channels > 2);
        if surround && self.layout_51 {
            const NAMES: [&str; 6] = [
                "Izquierdo (L)",
                "Derecho (R)",
                "Central (C)",
                "Graves (LFE)",
                "Izq. trasero (Ls)",
                "Der. trasero (Rs)",
            ];
            const PANS: [[f32; 2]; 6] = [
                [1.0, 0.0],
                [0.0, 1.0],
                [0.707, 0.707],
                [0.5, 0.5],
                [0.707, 0.0],
                [0.0, 0.707],
            ];
            let (samples, peaks) = (clip.chan_samples.clone(), clip.chan_peaks.clone());
            for (c, name) in NAMES.iter().enumerate() {
                let (Some(mono), Some(chan_peaks)) = (samples.get(c), peaks.get(c)) else {
                    continue;
                };
                self.chans.push(Lane {
                    name: name.to_string(),
                    clip: audio::Clip {
                        samples: mono.clone(),
                        channels: 1,
                        source_channels: 1,
                        sample_rate: rate,
                        peaks: chan_peaks.clone(),
                        gain: audio::gain(mono),
                        chan_peaks: Vec::new(),
                        chan_samples: Vec::new(),
                    },
                    volume: 1.0,
                    muted: false,
                    solo: false,
                    pick: None,
                    pan: PANS[c],
                });
            }
            return;
        }
        let stereo = clip.shared();
        if clip.source_channels == 1 {
            self.chans.push(Lane::full("Mono".into(), stereo));
        } else {
            // both lanes read the same stereo buffer, one channel each
            for (c, name) in ["Izquierdo (L)", "Derecho (R)"].into_iter().enumerate() {
                let pan = if c == 0 { [1.0, 0.0] } else { [0.0, 1.0] };
                self.chans.push(Lane {
                    pick: Some(c),
                    pan,
                    ..Lane::full(name.to_string(), stereo.shared())
                });
            }
        }
    }

    /// Shows the file's real channels, or its stereo downmix, in Normal mode.
    pub(crate) fn set_layout_51(&mut self, on: bool) {
        if self.layout_51 == on {
            return;
        }
        self.layout_51 = on;
        self.build_chans();
        self.rebuild_engine();
    }

    pub(crate) fn active_lanes_mut(&mut self) -> &mut Vec<Lane> {
        if self.multi {
            &mut self.lanes
        } else {
            &mut self.chans
        }
    }

    /// True when playback must mix the channel lanes instead of one stereo voice:
    /// a surround file in its 5.1 layout, or any lane control moved from neutral.
    pub(crate) fn channels_mixed(&self) -> bool {
        if self.layout_51 && self.clip.as_ref().is_some_and(|c| c.source_channels > 2) {
            return true;
        }
        self.chans
            .iter()
            .any(|lane| lane.volume < 0.999 || lane.muted || lane.solo)
    }

    /// What each lane plays at, after a solo hides the rest or a mute hides one.
    #[cfg(test)]
    pub(crate) fn lane_gains(&self) -> Vec<f32> {
        let lanes: &[Lane] = if self.multi { &self.lanes } else { &self.chans };
        Self::gains_of(lanes)
    }

    pub(crate) fn gains_of(lanes: &[Lane]) -> Vec<f32> {
        let volumes: Vec<f32> = lanes.iter().map(|lane| lane.volume).collect();
        let mutes: Vec<bool> = lanes.iter().map(|lane| lane.muted).collect();
        let solos: Vec<bool> = lanes.iter().map(|lane| lane.solo).collect();
        audio::mix_gains(&volumes, &mutes, &solos)
    }

    /// Levels in voice order: the silent clock first, then each lane.
    pub(crate) fn apply_gains(&mut self) {
        let Some(e) = &self.engine else { return };
        let gains = if self.engine_multi {
            let mut gains = vec![0.0];
            gains.extend(Self::gains_of(&self.lanes));
            gains
        } else if self.engine_chan_mix {
            let mut gains = vec![0.0];
            gains.extend(Self::gains_of(&self.chans));
            gains
        } else {
            vec![1.0]
        };
        e.gains(&gains);
    }

    /// A lane control only re-opens the stream when it crosses into (or out of) a mix.
    pub(crate) fn lane_changed(&mut self) {
        let mixed = !self.multi_active() && self.channels_mixed();
        if self.engine.is_some() && self.engine_chan_mix != mixed && !self.engine_multi {
            self.rebuild_engine();
        } else {
            self.apply_gains();
        }
    }

    pub(crate) fn set_lane_volume(&mut self, i: usize, volume: f32) {
        if let Some(lane) = self.active_lanes_mut().get_mut(i) {
            lane.volume = (volume.clamp(0.0, 1.0) * 20.0).round() / 20.0;
        }
        self.lane_changed();
    }

    pub(crate) fn toggle_mute(&mut self, i: usize) {
        if let Some(lane) = self.active_lanes_mut().get_mut(i) {
            lane.muted = !lane.muted;
        }
        self.lane_changed();
    }

    pub(crate) fn toggle_solo(&mut self, i: usize) {
        if let Some(lane) = self.active_lanes_mut().get_mut(i) {
            lane.solo = !lane.solo;
        }
        self.lane_changed();
    }

    pub(crate) fn ensure_engine(&mut self) {
        let (Some(clip), Some(i)) = (self.clip.as_ref(), self.index) else {
            return;
        };
        let (samples, rate) = (clip.samples.clone(), clip.sample_rate);
        let multi = self.multi_active();
        let chans = !multi && self.channels_mixed();
        if self.engine_song == Some(i)
            && self.engine.is_some()
            && self.engine_multi == multi
            && self.engine_chan_mix == chans
        {
            return;
        }
        let voices = if multi {
            // the mix is the clock at zero level: the stems already add up to it
            let mut voices = vec![audio::VoiceSpec::stereo(samples, rate, 0.0)];
            voices.extend(Self::specs(&self.lanes));
            voices
        } else if chans {
            let mut voices = vec![audio::VoiceSpec::stereo(samples, rate, 0.0)];
            voices.extend(Self::specs(&self.chans));
            voices
        } else {
            vec![audio::VoiceSpec::stereo(samples, rate, 1.0)]
        };
        // built first, swapped in on success: a failed open keeps the old stream alive
        match audio::Engine::open_mix(voices, rate, self.speed, self.region()) {
            Ok(e) => {
                self.engine = Some(e);
                self.engine_song = Some(i);
                self.engine_multi = multi;
                self.engine_chan_mix = chans;
            }
            Err(err) => self.status = format!("Sin audio: {err}"),
        }
    }

    pub(crate) fn specs(lanes: &[Lane]) -> Vec<audio::VoiceSpec> {
        let gains = Self::gains_of(lanes);
        lanes
            .iter()
            .zip(gains)
            .map(|(lane, gain)| audio::VoiceSpec {
                samples: lane.clip.samples.clone(),
                sample_rate: lane.clip.sample_rate,
                gain,
                channels: lane.clip.channels,
                pick: lane.pick,
                pan: lane.pan,
            })
            .collect()
    }
}
