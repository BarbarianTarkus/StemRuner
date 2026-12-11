use super::*;
use std::time::Duration;

use rune::{FileDialogOptions, Tx};

use crate::audio;

/// Marks or unmarks `i` in a selection list.
pub(crate) fn toggle_in(list: &mut Vec<usize>, i: usize) {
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

pub(crate) fn add_files(_s: &mut State, tx: &mut Tx) {
    tx.open_files(
        FileDialogOptions {
            title: t!("Añadir canciones").to_string(),
            directory: None,
            file_name: None,
            filters: vec![(
                t!("Audio y vídeo").to_string(),
                vec![
                    "mp3".into(),
                    "flac".into(),
                    "wav".into(),
                    "m4a".into(),
                    "mp4".into(),
                    "m4v".into(),
                    "mov".into(),
                ],
            )],
            add_to_recent: true,
            allow_directories: false,
            filter_label: None,
        },
        |s: &mut State, result, _tx| match result {
            Ok(Some(paths)) => s.add_paths(paths),
            Ok(None) => {}
            Err(e) => s.status = t!("Diálogo: %{e}", e = e).to_string(),
        },
    );
}

pub fn open_dialog(s: &mut State, tx: &mut Tx) {
    add_files(s, tx);
}

pub(crate) fn poll(s: &mut State, _dt: f64, tx: &mut Tx) -> bool {
    let mut dirty = false;
    // the window's font slots take the saved family once: AppSpec::families is static
    if !s.font_applied {
        crate::view::apply_font(s, tx);
        s.font_applied = true;
    }
    // the colour fields live in the panel: fill them when it opens, apply what they hold
    if s.show_settings {
        if !s.drafts_seeded {
            s.seed_color_drafts();
        }
        dirty |= s.sync_color_drafts();
    } else {
        s.drafts_seeded = false;
    }
    // a notice lives a few seconds and then goes by itself
    if let Some((_, until)) = &s.notice {
        if *until <= tx.clock() {
            s.notice = None;
            dirty = true;
        } else {
            tx.wake_at(*until);
        }
    }
    dirty |= s.stems.poll(tx);
    if s.ytdlp.poll() {
        dirty = true;
    }
    if let Some(files) = s.ytdlp.done.take() {
        if files.is_empty() {
            s.ytdlp.note = t!("No hay archivos nuevos en la carpeta de descargas.").to_string();
        } else {
            s.ytdlp.open = false;
            s.add_paths(files);
        }
        dirty = true;
    }
    if s.ytdlp.busy || s.ytdlp.finding {
        tx.wake_after(Duration::from_millis(120));
    }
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
    s.sync_video();
    let Some(e) = &s.engine else { return dirty };
    let pos = e.pos_secs();
    let ended = e.ended();
    let engine_playing = e.playing();
    // the song stops by itself at the end; every other stop comes from the buttons
    if ended && s.playing {
        s.playing = false;
        e.play(false);
        if let Some(v) = &s.video {
            v.pause();
        }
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

/// Startup state; STEMRUNER_OPEN=<file> opens a song without the file dialog.
/// `--scene multi`: the demo song with fake lanes, to look at the multitrack view.
pub(crate) fn multi_scene(s: &mut State) {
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
