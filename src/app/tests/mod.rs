use crate::app::keys::handle_key;
use crate::*;
use rune::Key;
use rune::{Env, Runtime};
use std::sync::Arc;

fn demo_rt() -> Runtime<State> {
    demo_rt_sized(1040.0, 700.0)
}

fn demo_state() -> State {
    // the app's source language; tests assert its strings
    rust_i18n::set_locale("es");
    // in-memory library: headless tests never touch the user's file
    let mut state = State {
        lib: library::Library::default(),
        ..State::default()
    };
    state.load_demo();
    state.side_tab = SideTab::Fragments;
    state
}

fn demo_rt_sized(w: f32, h: f32) -> Runtime<State> {
    Runtime::new(
        demo_state(),
        view::view,
        (w, h),
        Env {
            system_dark: true,
            scale: 2.0,
        },
    )
}

/// The app as main() builds it, headless: the key tests need its real key routing.
fn demo_app_rt() -> Runtime<State> {
    crate::stem_app()
        .init(demo_state)
        .headless_runtime(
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

fn press(rt: &mut Runtime<State>, text: &str, mods: rune::Mods) {
    let key = Key::Text(text.into());
    handle_key(&mut rt.state, &key, &mods);
    rt.frame(0.016);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
}

fn temp_base(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("stemruner-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    base
}

mod appearance;
mod canvas;
mod detection;
mod fragments;
mod installer;
mod keys;
mod mixing;
mod session;
mod songs;
mod ytdlp;
mod video;
