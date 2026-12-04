#![forbid(unsafe_code)]
// No console window next to the app in a release build (Windows).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod library;
mod metronome;
mod settings;
mod stems;
mod tempo;
mod view;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use rune::{AppSpec, FileDialogOptions, Key, KeyEvent, TextEdit, Tx};

use library::Library;

/// A lane of the current mix (a stem, or one channel of the file), with its own
/// mute, solo and volume.
pub struct Lane {
    pub name: String,
    pub clip: audio::Clip,
    pub volume: f32,
    pub muted: bool,
    pub solo: bool,
    /// Play only this channel of `clip`, duplicated to both sides (the L and R lanes).
    pub pick: Option<usize>,
    /// Stereo placement: multiplies the left and right outputs.
    pub pan: [f32; 2],
}

impl Lane {
    /// A lane that plays the whole clip, centred.
    pub fn full(name: String, clip: audio::Clip) -> Self {
        Self {
            name,
            clip,
            volume: 1.0,
            muted: false,
            solo: false,
            pick: None,
            pan: [1.0, 1.0],
        }
    }
}

pub struct State {
    pub lib: Library,
    pub clip: Option<audio::Clip>,
    pub index: Option<usize>,
    pub engine: Option<audio::Engine>,
    pub engine_song: Option<usize>,
    /// Whether the open engine is the multitrack mix, to rebuild it when the mode changes.
    pub engine_multi: bool,
    pub speed: f32,
    /// Selection start/end in seconds.
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub looping: bool,
    pub playhead: f64,
    pub playing: bool,
    /// Start of the waveform drag in seconds, while a selection is being made.
    pub drag_from: Option<f64>,
    /// While dragging an edge of the selection: `true` for B, `false` for A.
    pub drag_edge: Option<bool>,
    /// The saved fragment being edited in place, if any.
    pub editing: Option<usize>,
    pub edit: TextEdit,
    /// The tags typed for the fragment being saved, separated by commas.
    pub tag_edit: TextEdit,
    /// Saved fragments picked for the joined loop, in the order they were picked.
    pub join_sel: Vec<usize>,
    /// The tag the strip filters by; `None` shows them all.
    pub frag_filter: Option<String>,
    /// Fragment search inside the Fragments tab.
    pub frag_query: TextEdit,
    pub status: String,
    /// A file drag from another app is over the window.
    pub drop_hot: bool,
    /// The middle button is dragging the waveform sideways.
    pub panning: bool,
    /// The sidebar's search box and filter chips.
    pub query: TextEdit,
    pub filter: Filter,
    /// Waveform zoom (1 = the whole song) and where the visible window starts.
    pub zoom: f64,
    pub view0: f64,
    /// Width of the waveform in points, as last laid out; labels and the pointer map into it.
    pub wave_w: f32,
    /// Seconds from the view start to the point grabbed on the navigator.
    pub nav_off: Option<f64>,
    pub settings: settings::Settings,
    /// The action waiting for its new key, while the settings panel listens.
    pub capturing: Option<String>,
    pub show_settings: bool,
    pub metro: Option<metronome::Metronome>,
    pub metro_on: bool,
    /// Beats per minute of the click, and beats in a bar.
    pub bpm: f32,
    pub beat: u32,
    /// Seconds of silence before the A-B loop starts again.
    pub gap: f32,
    /// The separation environment and a running separation, if any.
    pub stems: stems::Stems,
    /// Tempo and meter found in the selected song, and whether the user set
    /// either by hand.
    pub detected_bpm: Option<f32>,
    pub user_bpm: bool,
    pub detected_beats: Option<u32>,
    pub user_beats: bool,
    /// The background tempo detector's answer, drained in `poll`.
    pub tempo_rx: Option<Receiver<tempo::Tempo>>,
    /// Multitrack playback: the mode, the decoded lanes, and its lazy loader.
    pub multi: bool,
    pub lanes: Vec<Lane>,
    /// The Normal mode lanes: one per channel of the open file.
    pub chans: Vec<Lane>,
    /// Whether the open engine mixes the channel lanes instead of one stereo voice.
    pub engine_chan_mix: bool,
    /// The Normal view mixes the file's real channels instead of its stereo downmix.
    pub layout_51: bool,
    /// The right sidebar, its tab, and the rows marked for bulk actions.
    pub sidebar_open: bool,
    pub side_tab: SideTab,
    pub song_sel: Vec<usize>,
    pub frag_sel: Vec<usize>,
    /// The fragment whose ⋮ menu is open.
    pub frag_menu: Option<usize>,
    /// Stems found on disk for the selected song, drawn in the mode switch.
    pub stem_count: usize,
    pub stems_loading: bool,
    pub stems_rx: Option<Receiver<(String, audio::Clip)>>,
    /// The song whose right-click menu is open, as a library index.
    pub song_menu: Option<usize>,
}

/// Which songs the sidebar lists, and in what order.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Filter {
    #[default]
    All,
    Fragments,
    HasStems,
    NoStems,
}

/// The two lists the right sidebar shows.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum SideTab {
    #[default]
    Songs,
    Fragments,
}

impl Filter {
    pub const ALL: [Self; 4] = [Self::All, Self::Fragments, Self::HasStems, Self::NoStems];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "filter-all",
            Self::Fragments => "filter-fragments",
            Self::HasStems => "filter-stems",
            Self::NoStems => "filter-no-stems",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::Fragments => "Con frag.",
            Self::HasStems => "Con stems",
            Self::NoStems => "Sin stems",
        }
    }
}

impl Default for State {
    fn default() -> Self {
        let settings = settings::Settings::load();
        let mut stems = stems::Stems::default();
        if let Some(dir) = &settings.stem_dir {
            stems.set_base(dir.clone());
        }
        let mut s = Self {
            lib: Library::load(),
            clip: None,
            index: None,
            engine: None,
            engine_song: None,
            engine_multi: false,
            speed: 1.0,
            drop_hot: false,
            panning: false,
            query: TextEdit::new(""),
            filter: Filter::default(),
            a: None,
            b: None,
            looping: false,
            playhead: 0.0,
            playing: false,
            drag_from: None,
            drag_edge: None,
            editing: None,
            edit: TextEdit::new(""),
            tag_edit: TextEdit::new(""),
            join_sel: Vec::new(),
            frag_filter: None,
            frag_query: TextEdit::new(""),
            status: String::new(),
            zoom: 1.0,
            view0: 0.0,
            wave_w: 0.0,
            nav_off: None,
            settings,
            capturing: None,
            show_settings: false,
            metro: None,
            metro_on: false,
            bpm: 120.0,
            beat: 4,
            gap: 0.0,
            stems,
            detected_bpm: None,
            user_bpm: false,
            detected_beats: None,
            user_beats: false,
            tempo_rx: None,
            multi: false,
            lanes: Vec::new(),
            chans: Vec::new(),
            engine_chan_mix: false,
            layout_51: false,
            sidebar_open: true,
            side_tab: SideTab::Songs,
            song_sel: Vec::new(),
            frag_sel: Vec::new(),
            frag_menu: None,
            stem_count: 0,
            stems_loading: false,
            stems_rx: None,
            song_menu: None,
        };
        s.gap = s.settings.gap;
        s
    }
}

impl State {
    pub fn duration(&self) -> f64 {
        self.clip.as_ref().map_or(0.0, audio::Clip::secs)
    }

    pub fn song(&self) -> Option<&library::Song> {
        self.index.and_then(|i| self.lib.songs.get(i))
    }

    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
    }

    /// Song indexes the sidebar shows, filtered by the search text and the chip.
    pub fn visible(&self) -> Vec<usize> {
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

    pub fn select(&mut self, i: usize) {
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
                self.status = format!("No se pudo cargar {}: {e}", path.display());
            }
        }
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
    fn detect_tempo(&mut self, path: &std::path::Path, clip: &audio::Clip) {
        self.tempo_rx = Some(self.tempo_probe(path, clip.samples.clone(), clip.sample_rate));
    }

    fn tempo_probe(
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

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut last = None;
        for p in paths {
            last = Some(self.lib.add(p));
        }
        if let Some(i) = last {
            self.select(i);
        }
    }

    /// Drops the song from the library; the file and its stems stay on disk.
    pub fn remove_song(&mut self, i: usize) {
        if i >= self.lib.songs.len() {
            return;
        }
        let selected = self.index == Some(i);
        self.lib.songs.remove(i);
        self.lib.save();
        self.song_menu = None;
        self.status = "Canción quitada de la biblioteca; el archivo sigue en disco.".into();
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
    fn clear_song(&mut self) {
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
    }

    fn ensure_metro(&mut self) {
        if self.metro.is_some() {
            return;
        }
        match metronome::Metronome::open(self.bpm, self.beat) {
            Ok(m) => self.metro = Some(m),
            Err(e) => self.status = format!("Sin metrónomo: {e}"),
        }
    }

    /// Starting a metronome stream costs a device open, so only while it is on.
    fn sync_metro(&mut self) {
        if let Some(m) = &self.metro {
            m.align(self.playhead);
            // the click follows the song's beat at the practice speed, not wall time
            m.bpm(self.click_bpm());
            m.beats(self.beat);
            m.play(self.metro_on && self.playing);
        }
    }

    pub fn toggle_metro(&mut self) {
        self.metro_on = !self.metro_on;
        if self.metro_on {
            self.ensure_metro();
        }
        self.sync_metro();
    }

    /// Seconds of silence between loop passes, kept in the settings file.
    pub fn set_gap(&mut self, secs: f32) {
        self.gap = ((secs.clamp(0.0, 10.0) * 2.0).round() / 2.0).max(0.0);
        self.settings.gap = self.gap;
        self.settings.save();
        if let Some(e) = &self.engine {
            e.gap(self.gap);
        }
    }

    pub fn set_bpm(&mut self, bpm: f32) {
        self.user_bpm = true;
        self.bpm = bpm.clamp(40.0, 240.0).round();
        self.sync_metro();
    }

    /// Adopts the detected tempo and meter without counting as a manual change,
    /// so the detector still refines them after a separation.
    pub fn apply_detected_tempo(&mut self) {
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
    pub fn click_bpm(&self) -> f32 {
        self.bpm * self.speed
    }

    /// Cycles 2, 3, 4, 5, 6 and 7 beats per bar.
    pub fn cycle_beat(&mut self) {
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

    /// Sets the beats per bar from the pulse dots.
    pub fn set_beats(&mut self, beats: u32) {
        self.beat = beats.clamp(2, 7);
        self.user_beats = true;
        self.sync_metro();
    }

    /// Puts every lane of the current mode back at full level with no mute or solo.
    pub fn clear_lane_mix(&mut self) {
        for lane in self.active_lanes_mut() {
            lane.volume = 1.0;
            lane.muted = false;
            lane.solo = false;
        }
        self.lane_changed();
    }

    /// Seconds visible in the waveform.
    pub fn span(&self) -> f64 {
        let d = self.duration();
        if d <= 0.0 {
            return 0.0;
        }
        (d / self.zoom.max(1.0)).max(0.5)
    }

    /// The visible window as (start, length) seconds, kept inside the song.
    pub fn view_range(&self) -> (f64, f64) {
        let span = self.span();
        (
            self.view0.clamp(0.0, (self.duration() - span).max(0.0)),
            span,
        )
    }

    /// Zooms by `factor`, keeping the second `at` where it is on screen.
    pub fn zoom_at(&mut self, factor: f64, at: f64) {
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

    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.view0 = 0.0;
    }

    pub fn pan(&mut self, secs: f64) {
        let span = self.span();
        self.view0 = (self.view0 + secs).clamp(0.0, (self.duration() - span).max(0.0));
    }

    /// Puts `at` (seconds) `off` seconds into the view, e.g. where the navigator was grabbed.
    pub fn goto_view(&mut self, at: f64, off: f64) {
        let span = self.span();
        self.view0 = (at - off).clamp(0.0, (self.duration() - span).max(0.0));
    }

    /// Shows just `a`..`b`, with a little air around it (a fragment picked from the strip).
    pub fn focus_range(&mut self, a: f64, b: f64) {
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

    /// The A-B region the engine should loop, when looping is on.
    pub fn region(&self) -> Option<(f64, f64)> {
        match (self.a, self.b) {
            (Some(a), Some(b)) if self.looping && b > a => Some((a, b)),
            _ => None,
        }
    }

    pub fn sync_engine(&mut self) {
        if let Some(e) = &self.engine {
            e.speed(self.speed);
            e.region(self.region());
            e.gap(self.gap);
        }
    }

    /// Multitrack only once its lanes are decoded; until then the plain mix plays.
    fn multi_active(&self) -> bool {
        self.multi && !self.lanes.is_empty()
    }

    /// Stems already on disk for the selected song, decoded off the UI thread.
    fn load_stems(&mut self) {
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
    fn refresh_stems(&mut self) {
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
    pub fn set_multi(&mut self, on: bool) {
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
    fn rebuild_engine(&mut self) {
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
    fn build_chans(&mut self) {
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
    pub fn set_layout_51(&mut self, on: bool) {
        if self.layout_51 == on {
            return;
        }
        self.layout_51 = on;
        self.build_chans();
        self.rebuild_engine();
    }

    /// The lanes the current mode lets you mix.
    pub fn active_lanes(&self) -> &[Lane] {
        if self.multi { &self.lanes } else { &self.chans }
    }

    fn active_lanes_mut(&mut self) -> &mut Vec<Lane> {
        if self.multi {
            &mut self.lanes
        } else {
            &mut self.chans
        }
    }

    /// True when playback must mix the channel lanes instead of one stereo voice:
    /// a surround file in its 5.1 layout, or any lane control moved from neutral.
    pub fn channels_mixed(&self) -> bool {
        if self.layout_51 && self.clip.as_ref().is_some_and(|c| c.source_channels > 2) {
            return true;
        }
        self.chans
            .iter()
            .any(|lane| lane.volume < 0.999 || lane.muted || lane.solo)
    }

    /// What each lane plays at, after a solo hides the rest or a mute hides one.
    pub fn lane_gains(&self) -> Vec<f32> {
        Self::gains_of(self.active_lanes())
    }

    fn gains_of(lanes: &[Lane]) -> Vec<f32> {
        let volumes: Vec<f32> = lanes.iter().map(|lane| lane.volume).collect();
        let mutes: Vec<bool> = lanes.iter().map(|lane| lane.muted).collect();
        let solos: Vec<bool> = lanes.iter().map(|lane| lane.solo).collect();
        audio::mix_gains(&volumes, &mutes, &solos)
    }

    /// Levels in voice order: the silent clock first, then each lane.
    fn apply_gains(&mut self) {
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
    fn lane_changed(&mut self) {
        let mixed = !self.multi_active() && self.channels_mixed();
        if self.engine.is_some() && self.engine_chan_mix != mixed && !self.engine_multi {
            self.rebuild_engine();
        } else {
            self.apply_gains();
        }
    }

    pub fn set_lane_volume(&mut self, i: usize, volume: f32) {
        if let Some(lane) = self.active_lanes_mut().get_mut(i) {
            lane.volume = (volume.clamp(0.0, 1.0) * 20.0).round() / 20.0;
        }
        self.lane_changed();
    }

    pub fn toggle_mute(&mut self, i: usize) {
        if let Some(lane) = self.active_lanes_mut().get_mut(i) {
            lane.muted = !lane.muted;
        }
        self.lane_changed();
    }

    pub fn toggle_solo(&mut self, i: usize) {
        if let Some(lane) = self.active_lanes_mut().get_mut(i) {
            lane.solo = !lane.solo;
        }
        self.lane_changed();
    }

    pub fn ensure_engine(&mut self) {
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

    fn specs(lanes: &[Lane]) -> Vec<audio::VoiceSpec> {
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

    pub fn play_pause(&mut self) {
        if self.clip.is_none() {
            return;
        }
        if self.playing {
            if let Some(e) = &self.engine {
                e.play(false);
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
        self.sync_metro();
    }

    pub fn seek(&mut self, t: f64) {
        let t = t.clamp(0.0, self.duration());
        self.playhead = t;
        if let Some(e) = &self.engine {
            e.seek(t);
        }
        self.sync_metro();
    }

    pub fn set_speed(&mut self, v: f32) {
        self.speed = (v.clamp(0.25, 2.0) * 100.0).round() / 100.0;
        if let Some(e) = &self.engine {
            e.speed(self.speed);
        }
        self.sync_metro();
    }

    /// Sets one end of the A-B loop at the playhead, exactly where the cursor is.
    pub fn mark_a(&mut self) {
        self.a = Some(self.playhead);
        self.order_marks();
        self.sync_engine();
    }

    pub fn mark_b(&mut self) {
        self.b = Some(self.playhead);
        self.order_marks();
        self.sync_engine();
    }

    /// Keeps A before B when the two marks cross, so the region is always the span between them.
    fn order_marks(&mut self) {
        if let (Some(a), Some(b)) = (self.a, self.b)
            && b < a
        {
            self.a = Some(b);
            self.b = Some(a);
        }
    }

    pub fn skip(&mut self, dt: f64) {
        let t = (self.playhead + dt).clamp(0.0, self.duration());
        self.seek(t);
    }

    pub fn toggle_loop(&mut self) {
        self.looping = !self.looping;
        self.sync_engine();
    }

    pub fn save_fragment(&mut self) {
        let (Some(i), Some(a), Some(b)) = (self.index, self.a, self.b) else {
            return;
        };
        if b - a < 0.05 {
            return;
        }
        let typed = self.edit.text.trim().to_string();
        let Some(song) = self.lib.songs.get_mut(i) else {
            return;
        };
        let name = if typed.is_empty() {
            format!("Fragmento {}", song.fragments.len() + 1)
        } else {
            typed
        };
        let fragment = library::Fragment {
            name,
            a,
            b,
            speed: self.speed,
            tags: library::parse_tags(&self.tag_edit.text),
        };
        match self.editing {
            Some(e) if e < song.fragments.len() => {
                song.fragments[e] = fragment;
                self.status = "Fragmento actualizado.".into();
            }
            _ => {
                song.fragments.push(fragment);
                self.status = "Fragmento guardado.".into();
            }
        }
        self.lib.save();
        self.editing = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
    }

    /// Loads a saved fragment into the selection, to change its A-B, speed or name and update it.
    pub fn edit_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else {
            return;
        };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.focus_range(f.a, f.b);
        self.editing = Some(i);
        self.edit.text = f.name;
        self.tag_edit.text = f.tags.join(", ");
        self.sync_engine();
        self.status =
            "Editando: mueve A o B, cambia el nombre o la velocidad y pulsa Actualizar.".into();
    }

    pub fn cancel_edit(&mut self) {
        self.editing = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
        self.status.clear();
    }

    pub fn use_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else {
            return;
        };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.focus_range(f.a, f.b);
        self.seek(f.a);
        self.ensure_engine();
        self.sync_engine();
        if let Some(e) = &self.engine {
            e.play(true);
            self.playing = true;
        }
    }

    pub fn remove_fragment(&mut self, i: usize) {
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else {
            return;
        };
        if i < song.fragments.len() {
            song.fragments.remove(i);
            self.lib.save();
        }
        match self.editing {
            Some(e) if e == i => self.cancel_edit(),
            Some(e) if e > i => self.editing = Some(e - 1),
            _ => {}
        }
        self.frag_sel.retain(|&j| j != i);
    }

    /// Marks or unmarks a library row for the bulk actions.
    pub fn toggle_song_sel(&mut self, i: usize) {
        toggle_in(&mut self.song_sel, i);
    }

    /// Marks or unmarks a fragment row for the bulk actions.
    pub fn toggle_frag_sel(&mut self, i: usize) {
        toggle_in(&mut self.frag_sel, i);
    }

    /// Drops every marked song from the library in one go.
    pub fn bulk_remove_songs(&mut self) {
        let mut ids = self.song_sel.clone();
        self.song_sel.clear();
        ids.sort_unstable();
        ids.dedup();
        for i in ids.into_iter().rev() {
            self.remove_song(i);
        }
    }

    /// Deletes the marked fragments.
    pub fn bulk_remove_fragments(&mut self) {
        let mut ids = self.frag_sel.clone();
        self.frag_sel.clear();
        ids.sort_unstable();
        ids.dedup();
        for i in ids.into_iter().rev() {
            self.remove_fragment(i);
        }
    }

    /// Deletes the marked fragments and keeps one that runs from the first A to the last B.
    pub fn bulk_merge_fragments(&mut self) {
        let ids = self.frag_sel.clone();
        self.frag_sel.clear();
        self.merge_fragments(&ids);
    }

    /// Joins fragments into the first one, spanning all of them.
    pub fn merge_fragments(&mut self, ids: &[usize]) {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else {
            return;
        };
        let parts: Vec<_> = ids
            .iter()
            .filter_map(|&i| song.fragments.get(i).cloned())
            .collect();
        if parts.len() < 2 || parts.len() != ids.len() {
            return;
        }
        let mut merged = parts[0].clone();
        merged.a = parts.iter().map(|f| f.a).fold(f64::MAX, f64::min);
        merged.b = parts.iter().map(|f| f.b).fold(f64::MIN, f64::max);
        for f in &parts[1..] {
            for tag in &f.tags {
                if !merged.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    merged.tags.push(tag.clone());
                }
            }
        }
        let keep = ids[0];
        for &i in ids.iter().rev() {
            if i < song.fragments.len() {
                song.fragments.remove(i);
            }
        }
        let at = keep.min(song.fragments.len());
        song.fragments.insert(at, merged);
        self.lib.save();
        self.join_sel.clear();
        self.editing = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
        let secs = self
            .song()
            .and_then(|s| s.fragments.get(at))
            .map_or(0.0, |f| f.b - f.a);
        self.status = format!("{} fragmentos unidos en uno de {:.1} s.", ids.len(), secs);
    }

    /// The saved fragment the cursor is inside, if any.
    pub fn fragment_at_cursor(&self) -> Option<usize> {
        let t = self.playhead;
        self.song()
            .and_then(|s| s.fragments.iter().position(|f| f.a < t && t < f.b))
    }

    /// Cuts the fragment under the cursor in two, at the cursor.
    pub fn cut_at_cursor(&mut self) {
        match self.fragment_at_cursor() {
            Some(i) => self.split_fragment(i, self.playhead),
            None => self.status = "Pon el cursor dentro de un fragmento para cortarlo.".into(),
        }
    }

    /// Breaks fragment `i` in two at `at`; both halves keep the name, tags and speed.
    pub fn split_fragment(&mut self, i: usize, at: f64) {
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else {
            return;
        };
        let Some(f) = song.fragments.get(i).cloned() else {
            return;
        };
        if at <= f.a + 0.05 || at >= f.b - 0.05 {
            self.status = "El cursor debe quedar dentro del fragmento.".into();
            return;
        }
        // "riff" becomes "riff · parte 1 / parte 2"; cutting a half moves on to parte 3
        let (base, half) = match f.name.rsplit_once(" · parte ") {
            Some((base, n)) => (base.to_string(), n.parse::<u32>().unwrap_or(1)),
            None => (f.name.clone(), 0),
        };
        let (left_name, right_name) = if half == 0 {
            (format!("{base} · parte 1"), format!("{base} · parte 2"))
        } else {
            (f.name.clone(), format!("{base} · parte {}", half + 1))
        };
        let left = library::Fragment {
            name: left_name,
            b: at,
            ..f.clone()
        };
        let right = library::Fragment {
            name: right_name,
            a: at,
            ..f.clone()
        };
        song.fragments[i] = left;
        song.fragments.insert(i + 1, right);
        // the strip's marks and the fragment being edited follow their fragment
        for j in self.join_sel.iter_mut() {
            if *j > i {
                *j += 1;
            }
        }
        if let Some(e) = self.editing
            && e > i
        {
            self.editing = Some(e + 1);
        }
        self.lib.save();
        self.status = format!("Fragmento partido en {:.1} s.", at);
    }

    /// Marks or unmarks a fragment for the joined loop.
    pub fn toggle_join(&mut self, i: usize) {
        match self.join_sel.iter().position(|&j| j == i) {
            Some(pos) => {
                self.join_sel.remove(pos);
            }
            None => self.join_sel.push(i),
        }
    }

    /// From the first marked fragment's A to the last one's B.
    pub fn join_span(&self) -> Option<(f64, f64)> {
        let song = self.song()?;
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        for &i in &self.join_sel {
            if let Some(f) = song.fragments.get(i) {
                lo = lo.min(f.a);
                hi = hi.max(f.b);
            }
        }
        (hi > lo).then_some((lo, hi))
    }

    /// Loops the marked fragments as one stretch, from the first A to the last B.
    pub fn play_joined(&mut self) {
        let Some((a, b)) = self.join_span() else {
            return;
        };
        self.a = Some(a);
        self.b = Some(b);
        self.looping = true;
        self.focus_range(a, b);
        self.seek(a);
        self.sync_engine();
        if !self.playing {
            self.play_pause();
        }
    }

    /// The distinct tags of the song's fragments, in the order they appear.
    pub fn fragment_tags(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(song) = self.song() {
            for f in &song.fragments {
                for tag in &f.tags {
                    if !out.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                        out.push(tag.clone());
                    }
                }
            }
        }
        out
    }

    /// In-memory song so `--scene demo` and the headless tests never need a file or a device.
    pub fn load_demo(&mut self) {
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
        self.status = "Canción de demostración (en memoria).".into();
    }
}

/// Marks or unmarks `i` in a selection list.
fn toggle_in(list: &mut Vec<usize>, i: usize) {
    match list.iter().position(|&j| j == i) {
        Some(pos) => {
            list.remove(pos);
        }
        None => list.push(i),
    }
}

/// Opens the file's folder in Explorer, or the file selected in it.
pub fn reveal(path: &std::path::Path, select: bool) {
    let mut cmd = std::process::Command::new("explorer");
    if select {
        cmd.arg(format!("/select,{}", path.display()));
    } else if path.is_dir() {
        cmd.arg(path);
    } else {
        cmd.arg(path.parent().unwrap_or(path));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
}

fn add_files(_s: &mut State, tx: &mut Tx) {
    tx.open_files(
        FileDialogOptions {
            title: "Añadir canciones".into(),
            directory: None,
            file_name: None,
            filters: vec![(
                "Audio".into(),
                vec!["mp3".into(), "flac".into(), "wav".into()],
            )],
            add_to_recent: true,
        },
        |s: &mut State, result, _tx| match result {
            Ok(Some(paths)) => s.add_paths(paths),
            Ok(None) => {}
            Err(e) => s.status = format!("Diálogo: {e}"),
        },
    );
}

pub fn open_dialog(s: &mut State, tx: &mut Tx) {
    add_files(s, tx);
}

fn poll(s: &mut State, _dt: f64, tx: &mut Tx) -> bool {
    let mut dirty = s.stems.poll(tx);
    // a finished separation leaves new stems on disk for the selected song
    if dirty && !s.stems.separating {
        s.refresh_stems();
    }
    if let Some(rx) = s.stems_rx.take() {
        let mut loaded = false;
        loop {
            match rx.try_recv() {
                Ok((name, clip)) => {
                    s.lanes.push(Lane {
                        volume: 0.7,
                        ..Lane::full(name, clip)
                    });
                    loaded = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // a stem that failed to decode is skipped, the others still play
                    s.stems_loading = false;
                    dirty = true;
                    if loaded {
                        s.rebuild_engine();
                    }
                    break;
                }
            }
        }
        if s.stems_loading {
            s.stems_rx = Some(rx);
            tx.wake_after(Duration::from_millis(120));
        }
    }
    if let Some(rx) = s.tempo_rx.take() {
        match rx.try_recv() {
            Ok(t) => {
                s.detected_bpm = Some(t.bpm);
                s.detected_beats = t.beats;
                if !s.user_bpm {
                    s.bpm = t.bpm.clamp(40.0, 240.0).round();
                }
                if !s.user_beats {
                    if let Some(beats) = t.beats {
                        s.beat = beats;
                    }
                }
                s.sync_metro();
                dirty = true;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => s.tempo_rx = Some(rx),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
        }
    }
    if s.tempo_rx.is_some() {
        tx.wake_after(Duration::from_millis(150));
    }
    let Some(e) = &s.engine else { return dirty };
    let pos = e.pos_secs();
    let ended = e.ended();
    let engine_playing = e.playing();
    // the song stops by itself at the end; every other stop comes from the buttons
    if ended && s.playing {
        s.playing = false;
        e.play(false);
        s.sync_metro();
    }
    // keep the frames coming from the intent, not from what the audio thread has caught up
    // with yet, or a click that starts playback leaves the UI frozen at "Reproducir"
    if s.playing {
        tx.wake_after(Duration::from_millis(33));
    }
    let changed = (pos - s.playhead).abs() > 5e-4 || engine_playing != s.playing;
    s.playhead = pos;
    // a zoomed waveform scrolls with the playhead instead of losing it
    let (start, span) = s.view_range();
    // while a selection is being drawn the view stays put, or the drag would slide under it
    let drawing = s.drag_from.is_some() || s.drag_edge.is_some();
    if s.playing && !drawing && (pos < start || pos > start + span) {
        s.view0 = (pos - span * 0.1).max(0.0);
        return true;
    }
    changed || dirty
}

fn on_key(s: &mut State, event: &KeyEvent, _tx: &mut Tx) -> bool {
    handle_key(s, &event.key, &event.mods)
}

/// The shortcut logic, without a `Tx`, so the tests can drive it directly.
fn handle_key(s: &mut State, key: &Key, mods: &rune::Mods) -> bool {
    let Some(name) = settings::key_name(key) else {
        return false;
    };
    if capture_key(s, key, &name) {
        return true;
    }
    if let Some(handled) = modal_key(s, key) {
        return handled;
    }
    if zoom_chord(s, key, mods) || speed_key(s, key) {
        return true;
    }
    run_action(s, &name)
}

/// The settings panel takes the next key as the new shortcut.
fn capture_key(s: &mut State, key: &Key, name: &str) -> bool {
    let Some(action) = s.capturing.take() else {
        return false;
    };
    if *key != Key::Escape {
        let taken = s.settings.holder(&action, name).map(str::to_string);
        s.settings.set(&action, name);
        s.settings.save();
        if taken.is_some() {
            s.status =
                format!("{name} también era el atajo de otra acción; ahora es el de {action}.");
        }
    }
    true
}

/// Overlays, the song menu and the settings panel swallow every key but Escape.
fn modal_key(s: &mut State, key: &Key) -> Option<bool> {
    if s.stems.show_install || s.stems.show_separate {
        if *key == Key::Escape {
            s.stems.close();
        }
        return Some(true);
    }
    if s.song_menu.is_some() {
        if *key == Key::Escape {
            s.song_menu = None;
        }
        return Some(true);
    }
    if s.show_settings && *key == Key::Escape {
        s.show_settings = false;
        return Some(true);
    }
    None
}

/// Fixed chords: Ctrl/Cmd + and - zoom, Ctrl/Cmd+K opens the shortcuts.
fn zoom_chord(s: &mut State, key: &Key, mods: &rune::Mods) -> bool {
    if !(mods.ctrl || mods.cmd) {
        return false;
    }
    if matches!(key, Key::Text(t) if t.eq_ignore_ascii_case("k")) {
        s.show_settings = !s.show_settings;
        s.capturing = None;
        return true;
    }
    let step = match &key {
        Key::Text(t) if t == "+" || t == "=" => Some(1.6),
        Key::Text(t) if t == "-" || t == "_" => Some(1.0 / 1.6),
        _ => None,
    };
    let Some(step) = step else {
        return false;
    };
    let (start, span) = s.view_range();
    s.zoom_at(step, start + span * 0.5);
    true
}

/// Bare + and - change the practice speed.
fn speed_key(s: &mut State, key: &Key) -> bool {
    match &key {
        Key::Text(t) if t == "+" || t == "=" => s.set_speed(s.speed + 0.05),
        Key::Text(t) if t == "-" || t == "_" => s.set_speed(s.speed - 0.05),
        _ => return false,
    }
    true
}

/// Runs the action bound to `name`; false when nothing is bound.
fn run_action(s: &mut State, name: &str) -> bool {
    let action = settings::ACTIONS
        .iter()
        .map(|(id, _, _)| *id)
        .find(|id| s.settings.binding(id).eq_ignore_ascii_case(name));
    match action {
        Some("play") => s.play_pause(),
        Some("back") => s.seek(s.playhead - 2.0),
        Some("forward") => s.seek(s.playhead + 2.0),
        Some("clear") => {
            s.a = None;
            s.b = None;
            s.sync_engine();
        }
        Some("zoom-in") => {
            let (start, span) = s.view_range();
            s.zoom_at(1.6, start + span * 0.5);
        }
        Some("zoom-out") => {
            let (start, span) = s.view_range();
            s.zoom_at(1.0 / 1.6, start + span * 0.5);
        }
        Some("metro") => s.toggle_metro(),
        Some("settings") => {
            s.show_settings = !s.show_settings;
            s.capturing = None;
        }
        _ => return false,
    }
    true
}

/// Startup state; STEMRUNER_OPEN=<file> opens a song without the file dialog.
/// `--scene multi`: the demo song with fake lanes, to look at the multitrack view.
fn multi_scene(s: &mut State) {
    s.load_demo();
    let Some(secs) = s.clip.as_ref().map(audio::Clip::secs) else {
        return;
    };
    s.multi = true;
    let lanes = ["Vocals", "Drums", "Bass", "Other", "Guitar", "Piano"];
    s.stem_count = lanes.len();
    s.lanes = lanes
        .iter()
        .enumerate()
        .map(|(i, name)| Lane {
            clip: audio::Clip::synthetic(secs),
            volume: 0.8,
            solo: i == 1,
            ..Lane::full(name.to_string(), audio::Clip::synthetic(secs))
        })
        .collect();
}

fn init() -> State {
    let mut s = State::default();
    if let Some(dir) = &s.settings.stem_models {
        s.stems.set_models_dir(dir.clone());
    }
    if let Some(env) = &s.settings.stem_env {
        s.stems.adopt(env.clone());
    }
    if let Some(path) = std::env::var_os("STEMRUNER_OPEN") {
        s.add_paths(vec![PathBuf::from(path)]);
    }
    s
}

fn main() {
    // STEMRUNER_DECODE=<file>: check a song decodes without opening a window
    if let Some(path) = std::env::var_os("STEMRUNER_DECODE").map(PathBuf::from) {
        match audio::load(&path) {
            Ok(clip) => {
                let rms = (clip.samples.iter().map(|v| v * v).sum::<f32>()
                    / clip.samples.len().max(1) as f32)
                    .sqrt();
                println!(
                    "{}: {} Hz, {:.2} s, {} canales, pico {:.2}, rms {:.3}",
                    path.display(),
                    clip.sample_rate,
                    clip.secs(),
                    clip.samples.len() / clip.frames().max(1),
                    clip.peaks.iter().copied().fold(0.0, f32::max),
                    rms
                );
                match audio::Engine::open(clip.samples.clone(), clip.sample_rate, 1.0, None) {
                    Ok(e) => {
                        e.play(false);
                        println!("  altavoz: acepta {} Hz", clip.sample_rate);
                    }
                    Err(e) => println!("  altavoz: {e}"),
                }
            }
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
        return;
    }
    rune::run(AppSpec::<State> {
        scenes: &[
            ("demo", |s: &mut State| s.load_demo()),
            ("multi", multi_scene),
        ],
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some((900.0, 620.0)),
        ..AppSpec::new("StemRuner", (1040.0, 700.0), init, view::view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};
    use std::sync::Arc;

    fn demo_rt() -> Runtime<State> {
        // in-memory library: headless tests never touch the user's file
        let mut state = State {
            lib: library::Library::default(),
            ..State::default()
        };
        state.load_demo();
        state.side_tab = SideTab::Fragments;
        Runtime::new(
            state,
            view::view,
            (1040.0, 700.0),
            Env {
                system_dark: true,
                scale: 2.0,
            },
        )
    }

    /// A 16-bit mono 8 kHz WAV, one second of a 440 Hz tone.
    fn wav_bytes() -> Vec<u8> {
        let rate = 8000u32;
        let frames = 2000usize;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&((36 + frames * 2) as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&rate.to_le_bytes());
        wav.extend_from_slice(&(rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&((frames * 2) as u32).to_le_bytes());
        for i in 0..frames {
            let v = (i as f32 / rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5;
            wav.extend_from_slice(&((v * i16::MAX as f32) as i16).to_le_bytes());
        }
        wav
    }

    #[test]
    fn the_a_and_b_buttons_mark_the_cursor_and_keep_both() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        rt.state.seek(3.0);
        click(&mut rt, "set-a");
        rt.state.seek(8.0);
        click(&mut rt, "set-b");
        assert_eq!((rt.state.a, rt.state.b), (Some(3.0), Some(8.0)));

        // marking A past B keeps both and puts the earlier one first
        rt.state.seek(12.0);
        click(&mut rt, "set-a");
        rt.frame(1.0 / 60.0);
        assert_eq!((rt.state.a, rt.state.b), (Some(8.0), Some(12.0)));

        // and B before A the same way
        rt.state.seek(1.0);
        click(&mut rt, "set-b");
        rt.frame(1.0 / 60.0);
        assert_eq!((rt.state.a, rt.state.b), (Some(1.0), Some(8.0)));
    }

    #[test]
    fn dropping_audio_files_adds_them_to_the_library() {
        let dir = std::env::temp_dir().join("stemruner-drop");
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("suelto.wav");
        std::fs::write(&song, wav_bytes()).unwrap();
        let other = dir.join("notas.txt");
        std::fs::write(&other, b"hola").unwrap();
        let mut rt = Runtime::new(
            State {
                lib: library::Library::default(),
                ..State::default()
            },
            view::view,
            (1040.0, 700.0),
            Env {
                system_dark: true,
                scale: 2.0,
            },
        );
        rt.frame(0.0);
        rt.drag_files(vec![song.clone()], Some((700.0, 300.0)));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.drop_hot, "the window shows it is a drop target");
        rt.drop_files(vec![other], Some((700.0, 300.0)));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.lib.songs.len(), 0, "text files are not music");
        rt.drop_files(vec![song], Some((700.0, 300.0)));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.lib.songs.len(), 1);
        assert_eq!(rt.state.index, Some(0));
        assert!(
            rt.state.clip.is_some(),
            "the dropped song is decoded and loaded"
        );
        assert!(!rt.state.drop_hot);
    }

    #[test]
    fn decodes_wav_to_stereo_with_peaks() {
        let path = std::env::temp_dir().join("stemruner-test.wav");
        std::fs::write(&path, wav_bytes()).unwrap();
        let clip = audio::load(&path).unwrap();
        assert_eq!(clip.sample_rate, 8000);
        assert_eq!(clip.samples.len(), 2000 * 2, "mono is duplicated to stereo");
        assert!(clip.secs() > 0.2 && clip.secs() < 0.3, "{}", clip.secs());
        assert_eq!(clip.peaks.len(), audio::PEAKS);
        assert!(clip.peaks.iter().any(|p| *p > 0.3), "peaks carry the tone");
    }

    #[test]
    fn dragging_the_waveform_selects_a_region() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let (x, y) = rt.find("chan-wave-0").unwrap();
        let ([_, _, w, _], _) = rt.presented("chan-wave-0").unwrap();
        rt.pointer_down(x - w * 0.3, y);
        rt.pointer_move(x - w * 0.1, y);
        rt.pointer_move(x + w * 0.2, y);
        rt.pointer_up(x + w * 0.2, y);
        rt.frame(0.016);
        let (a, b) = (rt.state.a.unwrap(), rt.state.b.unwrap());
        assert!(a < 8.0 && b > 10.0, "selection spans the drag: {a}..{b}");
    }

    #[test]
    fn the_playhead_follows_a_click_and_drags_from_its_handle() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        rt.frame(0.0); // the second pass lays out the wave width and the playhead strip
        let (x, y) = rt.find("chan-wave-0").unwrap();
        let ([_, _, w, _], _) = rt.presented("chan-wave-0").unwrap();
        let dur = rt.state.duration();

        // a plain click jumps even while the song is playing
        rt.state.playing = true;
        rt.pointer_down(x - w * 0.4, y);
        rt.pointer_up(x - w * 0.4, y);
        rt.frame(0.016);
        let clicked = rt.state.playhead;
        assert!(
            clicked > 0.5 && clicked < dur * 0.2,
            "the click moved the playhead: {clicked}"
        );
        assert!(
            rt.state.a.is_none() && rt.state.b.is_none(),
            "no selection left behind"
        );

        // the strip over the cursor drags it
        rt.state.playing = false;
        let (hx, hy) = rt
            .find("playhead-handle")
            .expect("the playhead strip exists");
        rt.pointer_down(hx, hy);
        rt.pointer_move(hx + w * 0.25, hy);
        rt.pointer_up(hx + w * 0.25, hy);
        rt.frame(0.016);
        let dragged = rt.state.playhead;
        assert!(
            dragged > clicked + dur * 0.15,
            "the drag moved it to {dragged}"
        );
    }

    #[test]
    fn saving_a_fragment_puts_it_in_the_strip() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let (x, y) = rt.find("save-fragment").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert_eq!(
            rt.state.song().unwrap().fragments.len(),
            1,
            "fragment saved"
        );
        assert_eq!(rt.state.song().unwrap().fragments[0].name, "Fragmento 1");
        assert!(rt.find("frag-0").is_some(), "strip shows it");
    }

    #[test]
    fn the_mode_switch_shows_a_lane_per_stem_and_m_and_s_change_the_mix() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let lane = |name: &str| Lane {
            volume: 0.8,
            ..Lane::full(name.into(), audio::Clip::synthetic(0.2))
        };
        rt.state.multi = true;
        rt.state.stem_count = 2;
        rt.state.lanes = vec![lane("Vocals"), lane("Drums")];
        rt.invalidate();
        rt.frame(0.0);
        assert!(rt.find("lane-wave-0").is_some(), "one lane per stem");
        assert!(rt.find("lane-wave-1").is_some());
        assert_eq!(rt.state.lane_gains(), vec![0.8, 0.8]);
        // a mute silences a lane, a solo silences the others
        click(&mut rt, "lane-mute-0");
        rt.frame(0.016);
        assert_eq!(rt.state.lane_gains(), vec![0.0, 0.8]);
        click(&mut rt, "lane-solo-1");
        rt.frame(0.016);
        assert_eq!(rt.state.lane_gains(), vec![0.0, 0.8]);
        // the lanes share the selection: a drag on any of their waves marks A-B
        let (x, y) = rt.find("lane-wave-0").unwrap();
        let ([_, _, w, _], _) = rt.presented("lane-wave-0").unwrap();
        rt.pointer_down(x - w * 0.2, y);
        rt.pointer_move(x + w * 0.1, y);
        rt.pointer_up(x + w * 0.1, y);
        rt.frame(0.016);
        let (a, b) = (rt.state.a.unwrap(), rt.state.b.unwrap());
        assert!(
            a > 5.0 && b > a + 3.0,
            "the lane drag moved the selection: {a}..{b}"
        );
        // back to Normal: the lanes are released and the switch shows again
        click(&mut rt, "mode-normal");
        rt.frame(0.016);
        assert!(!rt.state.multi);
        assert!(rt.state.lanes.is_empty());
        assert!(rt.find("mode-multi").is_some());
    }

    #[test]
    fn a_surround_file_opens_six_channel_lanes_and_switches_back_to_stereo() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let frames = 4_410;
        let mono = |level: f32| Arc::new(vec![level; frames]);
        rt.state.clip = Some(audio::Clip {
            samples: Arc::new(vec![0.2; frames * 2]),
            channels: 2,
            source_channels: 6,
            sample_rate: 44_100,
            peaks: vec![0.2; audio::PEAKS],
            gain: 1.0,
            chan_peaks: (0..6).map(|_| vec![0.2; audio::PEAKS]).collect(),
            chan_samples: (0..6).map(|c| mono(0.1 * (c + 1) as f32)).collect(),
        });
        rt.state.layout_51 = true;
        rt.state.build_chans();
        assert_eq!(rt.state.chans.len(), 6, "one lane per source channel");
        assert_eq!(rt.state.chans[3].name, "Graves (LFE)");
        assert_eq!(rt.state.chans[0].pan, [1.0, 0.0]);
        assert_eq!(rt.state.chans[3].pan, [0.5, 0.5]);
        assert!(rt.state.chans[4].pick.is_none());
        assert_eq!(rt.state.chans[4].clip.channels, 1);
        assert!(
            rt.state.channels_mixed(),
            "surround only plays through the lanes"
        );
        rt.state.set_layout_51(false);
        assert_eq!(rt.state.chans.len(), 2, "stereo mode shows L and R");
        assert_eq!(rt.state.chans[1].pick, Some(1));
        assert_eq!(rt.state.chans[1].pan, [0.0, 1.0]);
        assert!(
            !rt.state.channels_mixed(),
            "an untouched stereo pair plays as one voice"
        );
    }

    #[test]
    fn muting_a_stereo_lane_needs_the_channel_mix() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        assert!(!rt.state.channels_mixed());
        click(&mut rt, "chan-mute-0");
        rt.frame(0.016);
        assert!(rt.state.chans[0].muted);
        assert!(
            rt.state.channels_mixed(),
            "a muted channel cannot use the single voice"
        );
        click(&mut rt, "chan-mute-0");
        rt.frame(0.016);
        assert!(!rt.state.chans[0].muted);
        assert!(!rt.state.channels_mixed());
    }

    #[test]
    fn two_selected_fragments_merge_into_one_spanning_both() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let frag = |a: f64, b: f64, name: &str, tags: &[&str]| library::Fragment {
            name: name.into(),
            a,
            b,
            speed: 1.0,
            tags: tags.iter().map(|t| t.to_string()).collect(),
        };
        rt.state.lib.songs[0].fragments = vec![
            frag(2.0, 4.0, "riff", &["intro"]),
            frag(6.0, 9.0, "riff 2", &["solo"]),
        ];
        rt.state.toggle_frag_sel(0);
        rt.state.toggle_frag_sel(1);
        rt.state.bulk_merge_fragments();
        let merged = &rt.state.lib.songs[0].fragments;
        assert_eq!(merged.len(), 1, "the selection becomes one fragment");
        assert_eq!((merged[0].a, merged[0].b), (2.0, 9.0));
        assert_eq!(merged[0].name, "riff");
        assert_eq!(
            merged[0].tags,
            vec!["intro".to_string(), "solo".to_string()]
        );
        assert!(rt.state.frag_sel.is_empty());
    }

    #[test]
    fn the_sidebar_collapses_to_a_rail_and_opens_again() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        assert!(rt.find("side-tab-songs").is_some());
        click(&mut rt, "sidebar-close");
        rt.frame(0.016);
        assert!(!rt.state.sidebar_open);
        assert!(rt.find("side-tab-songs").is_none());
        assert!(rt.find("rail-songs").is_some(), "the rail stays reachable");
        click(&mut rt, "rail-songs");
        rt.frame(0.016);
        assert!(rt.state.sidebar_open);
        assert_eq!(rt.state.side_tab, SideTab::Songs);
        assert!(rt.find("song-0").is_some());
    }

    #[test]
    fn the_mode_switch_without_stems_stays_in_multitrack_and_explains() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "mode-multi");
        rt.frame(0.016);
        assert!(rt.state.multi, "the mode is remembered even with no stems");
        assert!(rt.state.lanes.is_empty());
        assert!(rt.find("lane-wave-0").is_none());
        assert!(rt.state.status.contains("sepáralos"), "{}", rt.state.status);
        click(&mut rt, "mode-normal");
        rt.frame(0.016);
        assert!(!rt.state.multi);
    }

    fn press(rt: &mut Runtime<State>, text: &str, mods: rune::Mods) {
        let key = Key::Text(text.into());
        handle_key(&mut rt.state, &key, &mods);
        rt.frame(0.016);
    }

    #[test]
    fn plus_and_minus_change_the_speed_and_ctrl_zooms() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        press(&mut rt, "+", rune::Mods::default());
        press(&mut rt, "+", rune::Mods::default());
        assert!((rt.state.speed - 1.10).abs() < 1e-3, "{}", rt.state.speed);
        press(&mut rt, "-", rune::Mods::default());
        assert!((rt.state.speed - 1.05).abs() < 1e-3, "{}", rt.state.speed);
        let mut ctrl = rune::Mods::default();
        ctrl.ctrl = true;
        press(&mut rt, "+", ctrl);
        assert!(
            (rt.state.speed - 1.05).abs() < 1e-3,
            "ctrl+plus leaves the speed alone"
        );
        assert!(rt.state.zoom > 1.2, "ctrl+plus zooms in: {}", rt.state.zoom);
        press(&mut rt, "-", ctrl);
        assert!(
            (rt.state.zoom - 1.0).abs() < 1e-3,
            "ctrl+minus zooms back out: {}",
            rt.state.zoom
        );
    }

    #[test]
    fn ctrl_k_opens_and_closes_the_shortcuts() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let mut ctrl = rune::Mods::default();
        ctrl.ctrl = true;
        press(&mut rt, "k", ctrl);
        assert!(rt.state.show_settings, "ctrl+k opens the panel");
        press(&mut rt, "k", ctrl);
        assert!(!rt.state.show_settings, "ctrl+k closes it again");
    }

    #[test]
    fn the_practice_speed_is_kept_across_fragments() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        assert!((rt.state.song().unwrap().fragments[0].speed - 1.0).abs() < 1e-3);
        rt.state.set_speed(0.75);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "frag-0");
        assert!(
            (rt.state.speed - 0.75).abs() < 1e-3,
            "opening a fragment keeps the speed: {}",
            rt.state.speed
        );
    }

    #[test]
    fn the_waveform_selects_while_the_song_plays() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "play");
        assert!(rt.state.playing);
        let (x, y) = rt.find("chan-wave-0").unwrap();
        rt.pointer_down(x - 120.0, y);
        rt.pointer_move(x + 120.0, y);
        rt.pointer_up(x + 120.0, y);
        rt.frame(0.016);
        let (a, b) = (rt.state.a.unwrap(), rt.state.b.unwrap());
        assert!(b - a > 5.0, "the drag marks the selection: {a}-{b}");
        assert!(rt.state.looping, "the new selection loops");
        assert!(rt.state.playing, "playback carries on");
    }

    #[test]
    fn cutting_at_the_cursor_splits_the_fragment_in_two() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        rt.state.seek(8.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "cut");
        let song = rt.state.song().unwrap();
        assert_eq!(song.fragments.len(), 2);
        assert_eq!(song.fragments[0].name, "Fragmento 1 · parte 1");
        assert!((song.fragments[0].b - 8.0).abs() < 1e-6);
        assert_eq!(song.fragments[1].name, "Fragmento 1 · parte 2");
        assert!((song.fragments[1].a - 8.0).abs() < 1e-6);
        assert!((song.fragments[1].b - 11.5).abs() < 1e-6);
    }

    #[test]
    fn cutting_the_same_fragment_twice_keeps_numbering_from_the_base_name() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        rt.state.seek(8.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "cut");
        rt.state.seek(10.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "cut");
        let names: Vec<String> = rt
            .state
            .song()
            .unwrap()
            .fragments
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(
            names,
            [
                "Fragmento 1 · parte 1",
                "Fragmento 1 · parte 2",
                "Fragmento 1 · parte 3"
            ]
        );
    }

    #[test]
    fn the_joined_loop_covers_the_fragments_marked() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        rt.state.a = Some(2.0);
        rt.state.b = Some(4.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "save-fragment");
        click(&mut rt, "frag-more-0");
        click(&mut rt, "frag-menu-join");
        click(&mut rt, "frag-more-1");
        click(&mut rt, "frag-menu-join");
        assert_eq!(rt.state.join_sel, vec![0, 1]);
        assert_eq!(rt.state.join_span(), Some((2.0, 11.5)));
        click(&mut rt, "join-loop");
        assert_eq!((rt.state.a, rt.state.b), (Some(2.0), Some(11.5)));
        assert!(rt.state.looping, "the joined loop is on");
        assert!(rt.state.playing, "and it starts playing");
    }

    #[test]
    fn tags_are_saved_and_filter_the_strip() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        rt.state.tag_edit.text = "intro, Solo, intro".into();
        rt.frame(0.016);
        click(&mut rt, "save-fragment");
        let tags = rt.state.song().unwrap().fragments[0].tags.clone();
        assert_eq!(tags, ["intro", "Solo"], "commas split, repeats drop");
        assert_eq!(
            rt.state.tag_edit.text, "",
            "the tag field clears after saving"
        );
        assert_eq!(rt.state.fragment_tags(), ["intro", "Solo"]);
        rt.state.frag_filter = Some("solo".into());
        rt.invalidate();
        rt.frame(0.016);
        assert!(
            rt.find("frag-0").is_some(),
            "the tag matches regardless of case"
        );
        rt.state.frag_filter = Some("outro".into());
        rt.invalidate();
        rt.frame(0.016);
        assert!(rt.find("frag-0").is_none(), "no fragment carries that tag");
    }
    #[test]
    fn speed_buttons_stay_inside_the_quarter_to_double_range() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        for _ in 0..40 {
            let (x, y) = rt.find("slower").unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.016);
        }
        assert!((rt.state.speed - 0.25).abs() < 1e-3, "{}", rt.state.speed);
        let (x, y) = rt.find("speed").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert!((rt.state.speed - 1.0).abs() < 1e-3);
    }

    #[test]
    fn ctrl_wheel_up_widens_the_view_and_ctrl_wheel_down_zooms_in() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let (x, y) = rt.find("chan-wave-0").unwrap();
        let mut mods = rune::Mods::default();
        mods.ctrl = true;
        for _ in 0..4 {
            rt.wheel_event(rune::WheelEvent::new(0.0, -100.0).mods(mods).at(x, y));
            rt.frame(0.016);
        }
        assert!(
            rt.state.zoom < 1.0 + 1e-9,
            "ctrl+wheel up keeps the whole song: {}",
            rt.state.zoom
        );
        for _ in 0..4 {
            rt.wheel_event(rune::WheelEvent::new(0.0, 100.0).mods(mods).at(x, y));
            rt.frame(0.016);
        }
        assert!(
            rt.state.zoom > 2.0,
            "ctrl+wheel down zooms in: {}",
            rt.state.zoom
        );
    }

    #[test]
    fn the_plain_wheel_scrolls_instead_of_zooming() {
        let mut rt = demo_rt();
        rt.state.zoom = 4.0;
        rt.state.view0 = 10.0;
        rt.frame(0.0);
        let (x, y) = rt.find("chan-wave-0").unwrap();
        rt.wheel_event(rune::WheelEvent::new(0.0, 60.0).at(x, y));
        rt.frame(0.016);
        assert!(
            (rt.state.zoom - 4.0).abs() < 1e-6,
            "the wheel leaves the zoom alone"
        );
        assert!(
            rt.state.view0 > 10.0,
            "the wheel scrolls forward: {}",
            rt.state.view0
        );
    }

    #[test]
    fn shift_wheel_scrolls_the_other_way() {
        let mut rt = demo_rt();
        rt.state.zoom = 4.0;
        rt.state.view0 = 10.0;
        rt.frame(0.0);
        let (x, y) = rt.find("chan-wave-0").unwrap();
        let mut mods = rune::Mods::default();
        mods.shift = true;
        rt.wheel_event(rune::WheelEvent::new(0.0, -100.0).mods(mods).at(x, y));
        rt.frame(0.016);
        let after_up = rt.state.view0;
        assert!(after_up < 10.0, "shift+wheel up scrolls back: {after_up}");
        // a sideways wheel scrolls the other way for the same direction
        rt.wheel_event(rune::WheelEvent::new(100.0, 0.0).at(x, y));
        rt.frame(0.016);
        assert!(
            rt.state.view0 > after_up,
            "a rightward scroll goes forward: {}",
            rt.state.view0
        );
    }

    #[test]
    fn the_middle_button_drags_the_song_sideways() {
        let mut rt = demo_rt();
        rt.state.zoom = 4.0;
        rt.state.view0 = 10.0;
        rt.frame(0.0);
        let (x, y) = rt.find("chan-wave-0").unwrap();
        let span = rt.state.span();
        let ([_, _, width, _], _) = rt.presented("chan-wave-0").unwrap();
        let width = width as f64;
        rt.button_down(x, y, rune::PointerButton::Middle);
        rt.pointer_move(x - 60.0, y);
        rt.frame(0.016);
        rt.button_up(x - 60.0, y, rune::PointerButton::Middle);
        rt.frame(0.016);
        let moved = rt.state.view0 - 10.0;
        let want = 60.0 / width * span;
        assert!(
            (moved - want * 0.4).abs() < want * 0.2,
            "dragging left moved the view {moved} s, wanted about {want}"
        );
        // the demo song starts with A 6.0, B 11.5: a middle drag must leave them alone
        assert_eq!(
            (rt.state.a, rt.state.b),
            (Some(6.0), Some(11.5)),
            "a middle drag does not move A-B"
        );
        assert!(
            !rt.state.panning,
            "letting go of the middle button ends the pan"
        );
    }

    #[test]
    fn dragging_the_navigator_moves_a_zoomed_view() {
        let mut rt = demo_rt();
        rt.state.zoom = 4.0;
        rt.state.view0 = 0.0;
        rt.frame(0.0);
        let (_, y) = rt.find("wave-nav").expect("navigator appears when zoomed");
        let ([wx, _, w, _], _) = rt.presented("wave-nav").unwrap();
        // grab inside the window near its left edge, then pull it to the middle
        let grab = wx + w * 0.1;
        rt.pointer_down(grab, y);
        rt.frame(0.016);
        let first = rt.state.view0;
        rt.pointer_move(wx + w * 0.5, y);
        rt.frame(0.016);
        assert!(
            rt.state.view0 > first,
            "view follows the drag: {first} -> {}",
            rt.state.view0
        );
        assert!(
            (rt.state.view0 - 9.6).abs() < 0.3,
            "the grabbed point stays under the pointer: {}",
            rt.state.view0
        );
        rt.pointer_up(wx + w * 0.5, y);
        rt.frame(0.016);
        assert!(rt.state.nav_off.is_none());
    }

    #[test]
    fn the_sidebar_filters_searches_and_sorts_songs() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let push = |rt: &mut Runtime<State>, name: &str, folder: &str, added: u64, frags: usize| {
            let mut song = library::Song {
                path: PathBuf::from(folder).join(format!("{name}.flac")),
                fragments: Vec::new(),
                secs: None,
                added,
            };
            for n in 0..frags {
                song.fragments.push(library::Fragment {
                    name: format!("f{n}"),
                    a: 0.0,
                    b: 1.0,
                    speed: 1.0,
                    tags: Vec::new(),
                });
            }
            rt.state.lib.songs.push(song);
        };
        push(&mut rt, "Neal And Jack", "King Crimson", 300, 2);
        push(&mut rt, "Matte Kudasai", "King Crimson", 200, 0);
        push(&mut rt, "Frame by Frame", "Beat", 100, 1);
        let state = &rt.state;
        assert_eq!(state.lib.songs.len(), 4);
        assert_eq!(state.visible().len(), 4);

        rt.state.query.text = "king".into();
        assert_eq!(rt.state.visible().len(), 2);
        rt.state.query.text.clear();

        rt.state.set_filter(Filter::Fragments);
        assert_eq!(rt.state.visible(), vec![1, 3]);

        let stems = rt.state.stems.base.join("stems").join("Neal And Jack");
        std::fs::create_dir_all(&stems).unwrap();
        std::fs::write(stems.join("Vocals.flac"), b"").unwrap();
        rt.state.set_filter(Filter::HasStems);
        assert_eq!(rt.state.visible(), vec![1]);

        rt.state.set_filter(Filter::NoStems);
        assert_eq!(rt.state.visible(), vec![0, 2, 3]);
        std::fs::remove_dir_all(rt.state.stems.base.join("stems")).ok();
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
    }

    #[test]
    fn dragging_an_end_of_the_selection_moves_only_that_end() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        assert_eq!((rt.state.a, rt.state.b), (Some(6.0), Some(11.5)));
        let ([wx, _, w, _], _) = rt.presented("chan-wave-0").unwrap();
        let (start, span) = rt.state.view_range();
        let (_, y) = rt.find("chan-wave-0").unwrap();
        let x_of = |t: f64| wx + (((t - start) / span) as f32) * w;
        rt.pointer_down(x_of(6.0), y);
        rt.pointer_move(x_of(4.0), y);
        rt.pointer_move(x_of(3.0), y);
        rt.pointer_up(x_of(3.0), y);
        rt.frame(0.016);
        let a = rt.state.a.unwrap();
        assert!((a - 3.0).abs() < 0.2, "A follows the pointer: {a}");
        assert_eq!(rt.state.b, Some(11.5), "B did not move");
    }

    #[test]
    fn editing_a_fragment_updates_it_in_place() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        assert_eq!(rt.state.song().unwrap().fragments.len(), 1);
        click(&mut rt, "frag-more-0");
        click(&mut rt, "frag-menu-edit");
        assert_eq!(rt.state.editing, Some(0));
        assert_eq!(rt.state.edit.text, "Fragmento 1");
        click(&mut rt, "faster");
        click(&mut rt, "faster");
        click(&mut rt, "save-fragment");
        let song = rt.state.song().unwrap();
        assert_eq!(song.fragments.len(), 1, "updated, not appended");
        assert!(
            (song.fragments[0].speed - 1.10).abs() < 1e-3,
            "{}",
            song.fragments[0].speed
        );
        assert_eq!(rt.state.editing, None);
    }

    #[test]
    fn the_detected_tempo_shows_an_auto_chip_and_does_not_lock_the_bpm() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        assert!(rt.find("bpm-auto").is_none(), "no chip without a tempo");
        rt.state.detected_bpm = Some(128.4);
        rt.frame(0.016);
        assert!(
            rt.find("bpm-auto").is_some(),
            "the chip offers the detected tempo"
        );
        click(&mut rt, "bpm-auto");
        assert_eq!(rt.state.bpm, 128.0);
        assert!(!rt.state.user_bpm, "the chip is not a manual change");
        click(&mut rt, "bpm-up");
        assert!(
            rt.state.user_bpm,
            "−/+ stop the detector from overriding the user"
        );
        let bpm = rt.state.bpm;
        rt.state.set_speed(0.5);
        assert_eq!(
            rt.state.click_bpm(),
            bpm * 0.5,
            "the click follows the practice speed"
        );
    }

    #[test]
    fn the_detected_meter_follows_the_song_until_the_user_changes_it() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        rt.state.detected_bpm = Some(120.0);
        rt.state.detected_beats = Some(5);
        rt.frame(0.016);
        click(&mut rt, "bpm-auto");
        assert_eq!(rt.state.beat, 5, "the chip adopts the detected meter");
        assert!(!rt.state.user_beats, "the chip is not a manual change");
        click(&mut rt, "beats");
        assert_eq!(rt.state.beat, 6, "the button cycles to the next meter");
        assert!(rt.state.user_beats, "the detector no longer overrides it");
    }

    #[test]
    fn over_a_selection_edge_the_cursor_says_resize() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let ([wx, _, w, _], _) = rt.presented("chan-wave-0").unwrap();
        let (_, y) = rt.find("chan-wave-0").unwrap();
        let (start, span) = rt.state.view_range();
        let x_b = wx + (((11.5 - start) / span) as f32) * w;
        rt.pointer_move(x_b, y);
        rt.frame(0.016);
        assert_eq!(rt.cursor(), rune::Cursor::ResizeEw, "over B");
        rt.pointer_move(wx + w * 0.5, y);
        rt.frame(0.016);
        assert_ne!(rt.cursor(), rune::Cursor::ResizeEw, "away from the edges");
    }

    #[test]
    fn the_edge_handle_moves_its_own_end() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        // the handle paints nothing of its own, so take its place from the view geometry
        let ([wx, _, w, _], _) = rt.presented("chan-wave-0").unwrap();
        let (_, y) = rt.find("chan-wave-0").unwrap();
        let (start, span) = rt.state.view_range();
        let x = wx + (((11.5 - start) / span) as f32) * w;
        rt.pointer_down(x, y);
        rt.pointer_move(x + 40.0, y);
        rt.pointer_up(x + 40.0, y);
        rt.frame(0.016);
        assert_eq!(rt.state.a, Some(6.0), "A untouched");
        assert!(rt.state.b.unwrap() > 11.6, "B moved: {:?}", rt.state.b);
    }

    fn temp_base(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("stemruner-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    #[test]
    fn the_stems_chip_opens_the_installer_and_escape_closes_it() {
        let mut rt = demo_rt();
        let base = temp_base("install");
        rt.state.stems.set_base(base.clone());
        rt.frame(0.0);
        click(&mut rt, "stems");
        assert!(
            rt.state.stems.show_install,
            "no environment yet: install first"
        );
        assert!(rt.find("stems-install").is_some());
        assert!(rt.find("stems-folder").is_some());
        assert!(rt.find("stems-existing").is_some());
        handle_key(&mut rt.state, &Key::Escape, &rune::Mods::default());
        rt.frame(0.016);
        assert!(!rt.state.stems.show_install);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_separation_panel_lists_the_design_models_and_filters_two_stems() {
        let mut rt = demo_rt();
        let base = temp_base("separate");
        rt.state.stems.set_base(base.clone());
        rt.frame(0.0);
        rt.state.stems.env = Some(stems::EnvInfo {
            variant: "cpu".into(),
            created: 0,
        });
        rt.state.stems.history.push(stems::SepRecord {
            model: "htdemucs_ft.yaml".into(),
            device: "CPU".into(),
            audio_secs: 12.0,
            wall_secs: 36.0,
            at: 0,
        });
        rt.state.stems.show_separate = true;
        rt.frame(0.0);
        assert!(rt.find("model-htdemucs_ft.yaml").is_some());
        assert!(
            rt.find("stems-estimate").is_some(),
            "the timing line is drawn"
        );
        assert!(
            rt.find("stems-open").is_some(),
            "no stems yet: folder button disabled"
        );
        assert!(rt.find("stems-separate-start").is_some());
        click(&mut rt, "stem-filter-2 Stems");
        assert_eq!(rt.state.stems.visible_models().len(), 4);
        assert!(rt.find("model-htdemucs_ft.yaml").is_none(), "filtered out");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn right_click_opens_the_song_menu_and_removal_keeps_the_file() {
        let mut rt = demo_rt();
        rt.state.side_tab = SideTab::Songs;
        rt.invalidate();
        rt.frame(0.0);
        let (x, y) = rt.find("song-0").unwrap();
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        rt.frame(0.016);
        assert_eq!(rt.state.song_menu, Some(0));
        assert!(rt.find("song-menu-remove").is_some());
        assert!(rt.find("song-menu-reveal").is_some());
        let (menu_x, _) = rt.find("song-menu").unwrap();
        assert!(
            menu_x > 260.0,
            "the menu opens beside the sidebar, at {menu_x}"
        );

        handle_key(&mut rt.state, &Key::Escape, &rune::Mods::default());
        rt.frame(0.016);
        assert!(rt.state.song_menu.is_none(), "escape closes the menu");
        assert_eq!(rt.state.lib.songs.len(), 1, "the entry survives");

        rt.state.song_menu = Some(0);
        rt.frame(0.016);
        click(&mut rt, "song-menu-remove");
        assert!(rt.state.lib.songs.is_empty(), "only the library entry goes");
        assert!(rt.state.index.is_none());
        assert!(rt.state.clip.is_none());
        assert!(rt.state.song_menu.is_none());
    }

    #[test]
    fn bulk_removal_deletes_every_marked_row() {
        let mut s = State::default();
        s.lib.songs.clear();
        for name in ["a", "b", "c"] {
            s.lib.songs.push(library::Song {
                path: PathBuf::from(format!("{name}.wav")),
                fragments: Vec::new(),
                secs: None,
                added: 0,
            });
        }
        s.song_sel = vec![2, 0]; // marked out of order, as clicks arrive
        s.bulk_remove_songs();
        let left: Vec<_> = s
            .lib
            .songs
            .iter()
            .map(|x| x.path.display().to_string())
            .collect();
        assert_eq!(left, vec!["b.wav".to_string()]);
    }

    #[test]
    fn bulk_fragment_removal_ignores_click_order() {
        let mut s = State::default();
        s.lib.songs.clear();
        let mut song = library::Song {
            path: PathBuf::from("a.wav"),
            fragments: Vec::new(),
            secs: None,
            added: 0,
        };
        for n in 0..3 {
            song.fragments.push(library::Fragment {
                name: format!("f{n}"),
                a: 0.0,
                b: 1.0,
                speed: 1.0,
                tags: Vec::new(),
            });
        }
        s.lib.songs.push(song);
        s.index = Some(0);
        s.frag_sel = vec![2, 0];
        s.bulk_remove_fragments();
        assert_eq!(s.lib.songs[0].fragments.len(), 1);
        assert_eq!(s.lib.songs[0].fragments[0].name, "f1");
    }

    #[test]
    fn focusing_a_fragment_shorter_than_the_minimum_zoom_does_not_panic() {
        let mut s = State {
            clip: Some(audio::Clip::synthetic(0.3)),
            ..State::default()
        };
        s.focus_range(0.05, 0.25);
        assert!(s.zoom.is_finite() && s.zoom > 0.0);
    }
}
