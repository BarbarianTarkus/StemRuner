//! A song's pictures: play, pause, seek and speed follow the audio engine, which is the clock.

use super::*;

impl State {
    /// Opens the pictures of the selected song, or leaves the panel closed when it has none.
    pub(crate) fn load_video(&mut self) {
        self.video = None;
        self.video_hover = false;
        self.video_float = false;
        self.video_pos = (320.0, 96.0);
        let Some(song) = self.song().filter(|song| song.has_video()) else {
            self.video_on = false;
            return;
        };
        let player = rune::Player::file(song.path.clone());
        player.set_rate(self.speed);
        player.preload();
        self.video = Some(player);
        self.video_on = true;
    }

    /// The head bar's Vídeo button: hides or brings back the panel.
    pub(crate) fn toggle_video(&mut self) {
        self.set_video_on(!self.video_on);
    }

    pub(crate) fn set_video_on(&mut self, on: bool) {
        let Some(player) = self.video.clone() else { return };
        self.video_on = on;
        self.video_hover = false;
        if !on {
            // hidden: stop decoding, the element is gone until it comes back
            self.video_float = false;
            player.pause();
            return;
        }
        player.seek(self.playhead);
        if self.playing {
            player.play();
        }
    }

    /// Moves the panel between the docked spot above the tracks and the floating window.
    pub(crate) fn set_video_float(&mut self, on: bool) {
        let Some(player) = self.video.clone() else { return };
        self.video_float = on;
        self.video_hover = false;
        // the player keeps running across the move; only its element changes place
        player.seek(self.playhead);
    }

    /// The panels' handles: the splitter under the docked video and the float's title bar.
    /// Travel is measured from the press, so a drag back returns to the starting size and spot.
    pub(crate) fn drag_video(&mut self, d: &mut rune::Drag, splitter: bool) {
        match d.phase {
            rune::Phase::Down => {
                self.video_h0 = self.video_h;
                self.video_pos0 = self.video_pos;
            }
            rune::Phase::Move if splitter => {
                self.video_h = (self.video_h0 + d.dy).clamp(120.0, 340.0);
            }
            rune::Phase::Move => {
                self.video_pos.0 = (self.video_pos0.0 + d.dx).max(8.0);
                self.video_pos.1 = (self.video_pos0.1 + d.dy).max(8.0);
            }
            rune::Phase::Up => {}
        }
    }

    /// Keeps the pictures on the audio clock: a drift past the tolerance is a seek.
    pub(crate) fn sync_video(&mut self) {
        let Some(player) = self.video.as_ref() else { return };
        if !self.video_on || !self.playing {
            return;
        }
        if (player.time() - self.playhead).abs() <= 0.3 {
            return;
        }
        // after the end Rune's play() starts over, so play first and land on the playhead second
        if !player.is_playing() {
            player.play();
        }
        player.seek(self.playhead);
    }
}
