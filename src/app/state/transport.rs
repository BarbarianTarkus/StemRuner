use super::*;

impl State {
    pub(crate) fn play_pause(&mut self) {
        if self.clip.is_none() {
            return;
        }
        if self.playing {
            if let Some(e) = &self.engine {
                e.play(false);
            }
            if let Some(v) = &self.video {
                v.pause();
            }
            self.playing = false;
            self.sync_metro();
            return;
        }
        self.ensure_engine();
        let end = self.duration();
        if end > 0.0 && self.playhead >= end - 0.05 {
            let from = self.region().map_or(0.0, |r| r.0);
            self.seek(from);
        }
        self.sync_engine();
        let Some(e) = &self.engine else { return };
        e.seek(self.playhead);
        e.play(true);
        self.playing = true;
        if let Some(v) = &self.video {
            v.seek(self.playhead);
            v.play();
        }
        self.sync_metro();
    }

    pub(crate) fn seek(&mut self, t: f64) {
        let t = t.clamp(0.0, self.duration());
        self.playhead = t;
        if let Some(e) = &self.engine {
            e.seek(t);
        }
        if self.video_on
            && let Some(v) = &self.video
        {
            v.seek(t);
        }
        self.sync_metro();
    }

    pub(crate) fn set_speed(&mut self, v: f32) {
        self.speed = (v.clamp(0.25, 2.0) * 100.0).round() / 100.0;
        if let Some(e) = &self.engine {
            e.speed(self.speed);
        }
        if let Some(v) = &self.video {
            v.set_rate(self.speed);
        }
        self.sync_metro();
    }

    /// Sets one end of the A-B loop at the playhead, exactly where the cursor is.
    pub(crate) fn mark_a(&mut self) {
        self.a = Some(self.playhead);
        self.order_marks();
        self.sync_engine();
    }

    pub(crate) fn mark_b(&mut self) {
        self.b = Some(self.playhead);
        self.order_marks();
        self.sync_engine();
        // a finished A-B asks what to call it, unless one is being reshaped
        if self.a.is_some() && self.editing.is_none() {
            self.open_draft();
        }
    }

    /// Keeps A before B when the two marks cross, so the region is always the span between them.
    pub(crate) fn order_marks(&mut self) {
        if let (Some(a), Some(b)) = (self.a, self.b)
            && b < a
        {
            self.a = Some(b);
            self.b = Some(a);
        }
    }

    pub(crate) fn skip(&mut self, dt: f64) {
        let t = (self.playhead + dt).clamp(0.0, self.duration());
        self.seek(t);
    }

    pub(crate) fn toggle_loop(&mut self) {
        self.looping = !self.looping;
        self.sync_engine();
    }
}
