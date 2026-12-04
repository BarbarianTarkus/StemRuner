use super::*;

impl State {
    pub(crate) fn ensure_metro(&mut self) {
        if self.metro.is_some() {
            return;
        }
        match metronome::Metronome::open(self.bpm, self.beat) {
            Ok(m) => self.metro = Some(m),
            Err(e) => self.status = format!("Sin metrónomo: {e}"),
        }
    }

    /// Starting a metronome stream costs a device open, so only while it is on.
    pub(crate) fn sync_metro(&mut self) {
        if let Some(m) = &self.metro {
            m.align(self.playhead);
            // the click follows the song's beat at the practice speed, not wall time
            m.bpm(self.click_bpm());
            m.beats(self.beat);
            m.play(self.metro_on && self.playing);
        }
    }

    pub(crate) fn toggle_metro(&mut self) {
        self.metro_on = !self.metro_on;
        if self.metro_on {
            self.ensure_metro();
        }
        self.sync_metro();
    }

    /// Seconds of silence between loop passes, kept in the settings file.
    pub(crate) fn set_gap(&mut self, secs: f32) {
        self.gap = ((secs.clamp(0.0, 10.0) * 2.0).round() / 2.0).max(0.0);
        self.settings.gap = self.gap;
        self.settings.save();
        if let Some(e) = &self.engine {
            e.gap(self.gap);
        }
    }

    pub(crate) fn set_bpm(&mut self, bpm: f32) {
        self.user_bpm = true;
        self.bpm = bpm.clamp(40.0, 240.0).round();
        self.sync_metro();
    }

    /// Adopts the detected tempo and meter without counting as a manual change,
    /// so the detector still refines them after a separation.
    pub(crate) fn apply_detected_tempo(&mut self) {
        if let Some(bpm) = self.detected_bpm {
            self.user_bpm = false;
            self.bpm = bpm.clamp(40.0, 240.0).round();
        }
        if let Some(beats) = self.detected_beats {
            self.user_beats = false;
            self.beat = beats.clamp(2, 7);
        }
        self.sync_metro();
    }

    /// The click's BPM in wall time: at 0.5× a 120 BPM song clicks every 1 s.
    pub(crate) fn click_bpm(&self) -> f32 {
        self.bpm * self.speed
    }

    /// Cycles 2, 3, 4, 5, 6 and 7 beats per bar.
    pub(crate) fn cycle_beat(&mut self) {
        self.beat = match self.beat {
            2 => 3,
            3 => 4,
            4 => 5,
            5 => 6,
            6 => 7,
            _ => 2,
        };
        self.user_beats = true;
        self.sync_metro();
    }

    /// Puts every lane of the current mode back at full level with no mute or solo.
    pub(crate) fn clear_lane_mix(&mut self) {
        for lane in self.active_lanes_mut() {
            lane.volume = 1.0;
            lane.muted = false;
            lane.solo = false;
        }
        self.lane_changed();
    }
}
