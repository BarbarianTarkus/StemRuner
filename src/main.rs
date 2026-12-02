#![forbid(unsafe_code)]
// No console window next to the app in a release build (Windows).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod library;
mod metronome;
mod settings;
mod view;

use std::path::PathBuf;
use std::time::Duration;

use rune::{AppSpec, FileDialogOptions, Key, KeyEvent, TextEdit, Tx};

use library::Library;

pub struct State {
    pub lib: Library,
    pub clip: Option<audio::Clip>,
    pub index: Option<usize>,
    pub engine: Option<audio::Engine>,
    pub engine_song: Option<usize>,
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
}


/// Which songs the sidebar lists, and in what order.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Filter {
    #[default]
    All,
    Fragments,
    Artist,
    Date,
}

impl Filter {
    pub const ALL: [Self; 4] = [Self::All, Self::Fragments, Self::Artist, Self::Date];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "filter-all",
            Self::Fragments => "filter-fragments",
            Self::Artist => "filter-artist",
            Self::Date => "filter-date",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::Fragments => "Con fragmentos",
            Self::Artist => "Artista",
            Self::Date => "Fecha",
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            lib: Library::load(),
            clip: None,
            index: None,
            engine: None,
            engine_song: None,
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
            status: String::new(),
            zoom: 1.0,
            view0: 0.0,
            wave_w: 0.0,
            nav_off: None,
            settings: settings::Settings::load(),
            capturing: None,
            show_settings: false,
            metro: None,
            metro_on: false,
            bpm: 120.0,
            beat: 4,
        }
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

    /// Song indexes the sidebar shows, filtered by the query and ordered by the chip.
    pub fn visible(&self) -> Vec<usize> {
        let needle = self.query.text.trim().to_lowercase();
        let mut out: Vec<usize> = (0..self.lib.songs.len())
            .filter(|&i| {
                let song = &self.lib.songs[i];
                if self.filter == Filter::Fragments && song.fragments.is_empty() {
                    return false;
                }
                needle.is_empty()
                    || song.name().to_lowercase().contains(&needle)
                    || song.folder().is_some_and(|f| f.to_lowercase().contains(&needle))
            })
            .collect();
        match self.filter {
            Filter::Artist => out.sort_by_key(|&i| {
                let song = &self.lib.songs[i];
                (song.folder().unwrap_or_default().to_lowercase(), song.name().to_lowercase())
            }),
            Filter::Date => out.sort_by(|&a, &b| {
                self.lib.songs[b].added.cmp(&self.lib.songs[a].added).then(a.cmp(&b))
            }),
            _ => {}
        }
        out
    }

    pub fn select(&mut self, i: usize) {
        if i >= self.lib.songs.len() {
            return;
        }
        self.engine = None;
        self.engine_song = None;
        self.index = Some(i);
        self.a = None;
        self.b = None;
        self.drag_from = None;
        self.drag_edge = None;
        self.editing = None;
        self.playhead = 0.0;
        self.playing = false;
        self.zoom = 1.0;
        self.view0 = 0.0;
        let path = self.lib.songs[i].path.clone();
        match audio::load(&path) {
            Ok(clip) => {
                self.lib.songs[i].secs = Some(clip.secs());
                self.clip = Some(clip);
                self.lib.save();
                self.status.clear();
            }
            Err(e) => {
                self.clip = None;
                self.status = format!("No se pudo cargar {}: {e}", path.display());
            }
        }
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
            m.bpm(self.bpm);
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

    pub fn set_bpm(&mut self, bpm: f32) {
        self.bpm = bpm.clamp(40.0, 240.0).round();
        self.sync_metro();
    }

    /// Cycles 2, 3, 4, 6 beats per bar.
    pub fn cycle_beat(&mut self) {
        self.beat = match self.beat {
            2 => 3,
            3 => 4,
            4 => 6,
            _ => 2,
        };
        self.sync_metro();
    }

    /// Seconds visible in the waveform.
    pub fn span(&self) -> f64 {
        let d = self.duration();
        if d <= 0.0 { return 0.0 }
        (d / self.zoom.max(1.0)).max(0.5)
    }

    /// The visible window as (start, length) seconds, kept inside the song.
    pub fn view_range(&self) -> (f64, f64) {
        let span = self.span();
        (self.view0.clamp(0.0, (self.duration() - span).max(0.0)), span)
    }

    /// Zooms by `factor`, keeping the second `at` where it is on screen.
    pub fn zoom_at(&mut self, factor: f64, at: f64) {
        let d = self.duration();
        if d <= 0.0 || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (start, span) = self.view_range();
        let frac = if span > 0.0 { ((at - start) / span).clamp(0.0, 1.0) } else { 0.5 };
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
        let span = ((b - a) * 1.12).clamp(0.5, d);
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
        }
    }

    pub fn ensure_engine(&mut self) {
        let (Some(clip), Some(i)) = (self.clip.as_ref(), self.index) else { return };
        if self.engine_song == Some(i) && self.engine.is_some() {
            return;
        }
        self.engine = None;
        self.engine_song = None;
        match audio::Engine::open(clip.samples.clone(), clip.sample_rate, self.speed, self.region()) {
            Ok(e) => {
                self.engine = Some(e);
                self.engine_song = Some(i);
            }
            Err(err) => self.status = format!("Sin audio: {err}"),
        }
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
    }

    pub fn set_speed(&mut self, v: f32) {
        self.speed = (v.clamp(0.25, 2.0) * 100.0).round() / 100.0;
        if let Some(e) = &self.engine {
            e.speed(self.speed);
        }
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
        let (Some(i), Some(a), Some(b)) = (self.index, self.a, self.b) else { return };
        if b - a < 0.05 {
            return;
        }
        let typed = self.edit.text.trim().to_string();
        let Some(song) = self.lib.songs.get_mut(i) else { return };
        let name = if typed.is_empty() {
            format!("Fragmento {}", song.fragments.len() + 1)
        } else {
            typed
        };
        let fragment = library::Fragment { name, a, b, speed: self.speed };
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
    }

    /// Loads a saved fragment into the selection, to change its A-B, speed or name and update it.
    pub fn edit_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else { return };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.set_speed(f.speed);
        self.focus_range(f.a, f.b);
        self.editing = Some(i);
        self.edit.text = f.name;
        self.sync_engine();
        self.status = "Editando: mueve A o B, cambia el nombre o la velocidad y pulsa Actualizar.".into();
    }

    pub fn cancel_edit(&mut self) {
        self.editing = None;
        self.edit = TextEdit::new("");
        self.status.clear();
    }

    pub fn use_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else { return };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.set_speed(f.speed);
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
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else { return };
        if i < song.fragments.len() {
            song.fragments.remove(i);
            self.lib.save();
        }
        match self.editing {
            Some(e) if e == i => self.cancel_edit(),
            Some(e) if e > i => self.editing = Some(e - 1),
            _ => {}
        }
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
        self.status = "Canción de demostración (en memoria).".into();
    }
}

fn add_files(_s: &mut State, tx: &mut Tx) {
    tx.open_files(
        FileDialogOptions {
            title: "Añadir canciones".into(),
            directory: None,
            file_name: None,
            filters: vec![("Audio".into(), vec!["mp3".into(), "flac".into(), "wav".into()])],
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
    let Some(e) = &s.engine else { return false };
    let pos = e.pos_secs();
    let playing = e.playing();
    if playing {
        tx.wake_after(Duration::from_millis(33));
    }
    let changed = (pos - s.playhead).abs() > 5e-4 || playing != s.playing;
    s.playhead = pos;
    s.playing = playing;
    // a zoomed waveform scrolls with the playhead instead of losing it
    let (start, span) = s.view_range();
    if playing && (pos < start || pos > start + span) {
        s.view0 = (pos - span * 0.1).max(0.0);
        return true;
    }
    changed
}

fn on_key(s: &mut State, event: &KeyEvent, _tx: &mut Tx) -> bool {
    let Some(name) = settings::key_name(&event.key) else { return false };
    // the settings panel takes the next key as the new shortcut
    if let Some(action) = s.capturing.take() {
        if event.key != Key::Escape {
            let taken = s.settings.holder(&action, &name).map(str::to_string);
            s.settings.set(&action, &name);
            s.settings.save();
            if let Some(_other) = taken {
                s.status = format!("{name} también era el atajo de otra acción; ahora es el de {action}.");
            }
        }
        return true;
    }
    if s.show_settings && event.key == Key::Escape {
        s.show_settings = false;
        return true;
    }
    let action = settings::ACTIONS
        .iter()
        .map(|(id, _, _)| *id)
        .find(|id| s.settings.binding(id).eq_ignore_ascii_case(&name));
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
fn init() -> State {
    let mut s = State::default();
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
        scenes: &[("demo", |s: &mut State| s.load_demo())],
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

    fn demo_rt() -> Runtime<State> {
        // in-memory library: headless tests never touch the user's file
        let mut state = State { lib: library::Library::default(), ..State::default() };
        state.load_demo();
        Runtime::new(state, view::view, (1040.0, 700.0), Env { system_dark: true, scale: 2.0 })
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
            State { lib: library::Library::default(), ..State::default() },
            view::view,
            (1040.0, 700.0),
            Env { system_dark: true, scale: 2.0 },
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
        assert!(rt.state.clip.is_some(), "the dropped song is decoded and loaded");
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
        let (x, y) = rt.find("waveform").unwrap();
        let ([_, _, w, _], _) = rt.presented("waveform").unwrap();
        rt.pointer_down(x - w * 0.3, y);
        rt.pointer_move(x - w * 0.1, y);
        rt.pointer_move(x + w * 0.2, y);
        rt.pointer_up(x + w * 0.2, y);
        rt.frame(0.016);
        let (a, b) = (rt.state.a.unwrap(), rt.state.b.unwrap());
        assert!(a < 8.0 && b > 10.0, "selection spans the drag: {a}..{b}");
    }

    #[test]
    fn saving_a_fragment_puts_it_in_the_strip() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let (x, y) = rt.find("save-fragment").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert_eq!(rt.state.song().unwrap().fragments.len(), 1, "fragment saved");
        assert_eq!(rt.state.song().unwrap().fragments[0].name, "Fragmento 1");
        assert!(rt.find("frag-0").is_some(), "strip shows it");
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
    fn wheel_up_widens_the_view_and_wheel_down_zooms_in() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let (x, y) = rt.find("waveform").unwrap();
        for _ in 0..4 {
            rt.wheel_event(rune::WheelEvent::new(0.0, -100.0).at(x, y));
            rt.frame(0.016);
        }
        assert!(rt.state.zoom < 1.0 + 1e-9, "wheel up keeps the whole song: {}", rt.state.zoom);
        for _ in 0..4 {
            rt.wheel_event(rune::WheelEvent::new(0.0, 100.0).at(x, y));
            rt.frame(0.016);
        }
        assert!(rt.state.zoom > 2.0, "wheel down zooms in: {}", rt.state.zoom);
    }

    #[test]
    fn shift_wheel_moves_the_view_the_way_the_mouse_turns() {
        let mut rt = demo_rt();
        rt.state.zoom = 4.0;
        rt.state.view0 = 10.0;
        rt.frame(0.0);
        let (x, y) = rt.find("waveform").unwrap();
        let mut mods = rune::Mods::default();
        mods.shift = true;
        rt.wheel_event(rune::WheelEvent::new(0.0, -100.0).mods(mods).at(x, y));
        rt.frame(0.016);
        let after_up = rt.state.view0;
        assert!(after_up > 10.0, "shift+wheel up scrolls forward: {after_up}");
        // a sideways wheel scrolls the other way for the same direction
        rt.wheel_event(rune::WheelEvent::new(100.0, 0.0).at(x, y));
        rt.frame(0.016);
        assert!(rt.state.view0 < after_up, "a rightward scroll goes back: {}", rt.state.view0);
    }

    #[test]
    fn the_middle_button_drags_the_song_sideways() {
        let mut rt = demo_rt();
        rt.state.zoom = 4.0;
        rt.state.view0 = 10.0;
        rt.frame(0.0);
        let (x, y) = rt.find("waveform").unwrap();
        let span = rt.state.span();
        let ([_, _, width, _], _) = rt.presented("waveform").unwrap();
        let width = width as f64;
        rt.button_down(x, y, rune::PointerButton::Middle);
        rt.pointer_move(x - 60.0, y);
        rt.frame(0.016);
        rt.button_up(x - 60.0, y, rune::PointerButton::Middle);
        rt.frame(0.016);
        let moved = rt.state.view0 - 10.0;
        let want = 60.0 / width * span;
        assert!(
            (moved - want).abs() < want * 0.35,
            "dragging left moved the view {moved} s, wanted about {want}"
        );
        // the demo song starts with A 6.0, B 11.5: a middle drag must leave them alone
        assert_eq!((rt.state.a, rt.state.b), (Some(6.0), Some(11.5)), "a middle drag does not move A-B");
        assert!(!rt.state.panning, "letting go of the middle button ends the pan");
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
        assert!(rt.state.view0 > first, "view follows the drag: {first} -> {}", rt.state.view0);
        assert!((rt.state.view0 - 9.6).abs() < 0.3, "the grabbed point stays under the pointer: {}", rt.state.view0);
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
                song.fragments.push(library::Fragment { name: format!("f{n}"), a: 0.0, b: 1.0, speed: 1.0 });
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

        rt.state.lib.songs[0].added = 50;
        rt.state.set_filter(Filter::Date);
        assert_eq!(rt.state.visible(), vec![1, 2, 3, 0]);

        rt.state.set_filter(Filter::Artist);
        let artists: Vec<String> =
            rt.state.visible().iter().map(|&i| rt.state.lib.songs[i].folder().unwrap_or_default()).collect();
        assert_eq!(artists, vec!["", "Beat", "King Crimson", "King Crimson"]);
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
        let ([wx, _, w, _], _) = rt.presented("waveform").unwrap();
        let (start, span) = rt.state.view_range();
        let (_, y) = rt.find("waveform").unwrap();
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
        click(&mut rt, "edit-0");
        assert_eq!(rt.state.editing, Some(0));
        assert_eq!(rt.state.edit.text, "Fragmento 1");
        click(&mut rt, "faster");
        click(&mut rt, "faster");
        click(&mut rt, "save-fragment");
        let song = rt.state.song().unwrap();
        assert_eq!(song.fragments.len(), 1, "updated, not appended");
        assert!((song.fragments[0].speed - 1.10).abs() < 1e-3, "{}", song.fragments[0].speed);
        assert_eq!(rt.state.editing, None);
    }

    #[test]
    fn over_a_selection_edge_the_cursor_says_resize() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let ([wx, _, w, _], _) = rt.presented("waveform").unwrap();
        let (_, y) = rt.find("waveform").unwrap();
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
        let ([wx, _, w, _], _) = rt.presented("waveform").unwrap();
        let (_, y) = rt.find("waveform").unwrap();
        let (start, span) = rt.state.view_range();
        let x = wx + (((11.5 - start) / span) as f32) * w;
        rt.pointer_down(x, y);
        rt.pointer_move(x + 40.0, y);
        rt.pointer_up(x + 40.0, y);
        rt.frame(0.016);
        assert_eq!(rt.state.a, Some(6.0), "A untouched");
        assert!(rt.state.b.unwrap() > 11.6, "B moved: {:?}", rt.state.b);
    }
}
