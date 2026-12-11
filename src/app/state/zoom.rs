use super::*;

impl State {
    /// Seconds visible in the waveform.
    pub(crate) fn span(&self) -> f64 {
        let d = self.duration();
        if d <= 0.0 {
            return 0.0;
        }
        (d / self.zoom.max(1.0)).max(0.5)
    }

    /// The visible window as (start, length) seconds, kept inside the song.
    pub(crate) fn view_range(&self) -> (f64, f64) {
        let span = self.span();
        (
            self.view0.clamp(0.0, (self.duration() - span).max(0.0)),
            span,
        )
    }

    /// Zooms by `factor`, keeping the second `at` where it is on screen.
    pub(crate) fn zoom_at(&mut self, factor: f64, at: f64) {
        let d = self.duration();
        if d <= 0.0 || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (start, span) = self.view_range();
        let frac = if span > 0.0 {
            ((at - start) / span).clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.zoom = (self.zoom * factor).clamp(1.0, (d / 0.5).max(1.0));
        if self.zoom <= 1.0 {
            self.zoom = 1.0;
            self.view0 = 0.0;
            return;
        }
        let span = d / self.zoom;
        self.view0 = (at - frac * span).clamp(0.0, (d - span).max(0.0));
    }

    pub(crate) fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.view0 = 0.0;
    }

    /// How the waveform is drawn, kept in the settings file.
    pub(crate) fn set_wave_mode(&mut self, mode: settings::WaveMode) {
        self.wave_mode = mode;
        self.settings.wave_mode = mode;
        self.settings.save();
    }

    pub(crate) fn pan(&mut self, secs: f64) {
        let span = self.span();
        self.view0 = (self.view0 + secs).clamp(0.0, (self.duration() - span).max(0.0));
    }

    /// Puts `at` (seconds) `off` seconds into the view, e.g. where the navigator was grabbed.
    pub(crate) fn goto_view(&mut self, at: f64, off: f64) {
        let span = self.span();
        self.view0 = (at - off).clamp(0.0, (self.duration() - span).max(0.0));
    }

    /// Shows just `a`..`b`, with a little air around it (a fragment picked from the strip).
    pub(crate) fn focus_range(&mut self, a: f64, b: f64) {
        let d = self.duration();
        if d <= 0.0 || b <= a {
            return;
        }
        let span = ((b - a) * 1.12).clamp(0.5_f64.min(d), d);
        self.zoom = (d / span).max(1.0);
        self.view0 = (a - span * 0.06).clamp(0.0, (d - span).max(0.0));
        if self.zoom <= 1.0 {
            self.reset_view();
        }
    }

    /// Scrolls the view (never zooms) so `a`..`b` shows, for naming a fragment chosen elsewhere.
    pub(crate) fn reveal_span(&mut self, a: f64, b: f64) {
        let (start, span) = self.view_range();
        if span >= b - a && a >= start && b <= start + span {
            return;
        }
        self.view0 = (a - span * 0.1).clamp(0.0, (self.duration() - span).max(0.0));
    }

    /// The A-B region the engine should loop, when looping is on.
    pub(crate) fn region(&self) -> Option<(f64, f64)> {
        match (self.a, self.b) {
            (Some(a), Some(b)) if self.looping && b > a => Some((a, b)),
            _ => None,
        }
    }
}
