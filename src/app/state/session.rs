use super::*;
use crate::session::Session;

impl State {
    /// Writes the last state so the next start reopens the song where it was left.
    pub(crate) fn save_session(&self) {
        Session {
            song: self.song().map(|song| song.path.clone()),
            playhead: self.playhead,
            speed: self.speed,
            zoom: self.zoom,
            view0: self.view0,
            a: self.a,
            b: self.b,
            looping: self.looping,
            multi: self.multi,
            bpm: self.bpm,
            beat: self.beat,
            user_bpm: self.user_bpm,
            user_beats: self.user_beats,
            video_on: self.video_on,
            video_float: self.video_float,
            video_pos: self.video_pos,
            video_h: self.video_h,
            video_size: self.video_size,
            video_max: self.video_max,
            video_min: self.video_min,
        }
        .save();
    }

    /// Reopens the last song, paused where the user left it. A song whose file is
    /// gone is reported and nothing opens.
    pub(crate) fn restore_session(&mut self) {
        let saved = Session::load();
        let Some(path) = saved.song.clone() else {
            return;
        };
        if !path.exists() {
            self.status = t!(
                "La última canción ya no está en el disco: %{path}",
                path = path.display()
            )
            .to_string();
            return;
        }
        let Some(i) = self.lib.songs.iter().position(|song| song.path == path) else {
            return;
        };
        self.select(i);
        self.apply_session(&saved);
    }

    /// Puts a saved session back on the open song; values the song cannot hold are dropped.
    pub(crate) fn apply_session(&mut self, saved: &Session) {
        if self.clip.is_none() {
            return;
        }
        let dur = self.duration();
        let speed = if saved.speed.is_finite() && saved.speed > 0.0 {
            saved.speed
        } else {
            1.0
        };
        self.set_speed(speed);
        self.zoom = saved.zoom.clamp(1.0, (dur / 0.5).max(1.0));
        self.view0 = saved.view0.clamp(0.0, (dur - self.span()).max(0.0));
        self.a = None;
        self.b = None;
        if let (Some(a), Some(b)) = (saved.a, saved.b)
            && a >= 0.0
            && a < b
            && b <= dur
        {
            self.a = Some(a);
            self.b = Some(b);
        }
        self.looping = saved.looping && self.a.is_some() && self.b.is_some();
        if saved.multi {
            self.set_multi(true);
        }
        if saved.bpm > 0.0 {
            self.bpm = saved.bpm.clamp(40.0, 240.0);
        }
        if saved.beat > 0 {
            self.beat = saved.beat;
        }
        self.user_bpm = saved.user_bpm;
        self.user_beats = saved.user_beats;
        if self.video.is_some() {
            self.video_pos = saved.video_pos;
            self.video_h = saved.video_h.clamp(120.0, 340.0);
            self.video_size = (saved.video_size.0.max(240.0), saved.video_size.1.max(150.0));
            self.set_video_on(saved.video_on);
            if saved.video_on && saved.video_float {
                self.set_video_float(true);
                self.set_video_max(saved.video_max);
                self.set_video_min(saved.video_min);
            }
        }
        let at = saved.playhead;
        self.seek(at);
    }
}
