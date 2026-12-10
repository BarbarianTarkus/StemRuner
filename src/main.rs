#![forbid(unsafe_code)]
// No console window next to the app in a release build (Windows).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
extern crate rust_i18n;

rust_i18n::i18n!("locales", fallback = "en");

mod app;
mod audio;
mod i18n;
mod library;
mod metronome;
mod session;
mod settings;
mod stems;
mod tempo;
mod view;
mod ytdlp;

pub(crate) use app::files::{multi_scene, open_dialog, poll, reveal};
pub(crate) use app::keys::{on_key, on_key_capture};
pub(crate) use app::{Filter, Lane, SettingsTab, SideTab, State, VideoDrag};

use std::path::PathBuf;

use rune::{App, AppSpec};

fn init() -> State {
    let mut s = State::load();
    i18n::apply(&s.settings);
    s.restore_session();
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
                    clip.wave.peak,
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
    // Title bar, taskbar and Alt+Tab show the same art as the MSIX tiles.
    let _ = rune::set_app_icon(include_bytes!("../assets/icon.png").to_vec());
    stem_app().run();
}

/// The app as it ships; the tests build their headless runtime from this too.
fn stem_app() -> App<State> {
    App::new(AppSpec::<State> {
        scenes: &[
            ("demo", |s: &mut State| s.load_demo()),
            ("multi", multi_scene),
        ],
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some((900.0, 620.0)),
        ..AppSpec::new("StemRuner", (1040.0, 700.0), init, view::view)
    })
    .on_key_capture(on_key_capture)
    // the last state must survive the close button and a Windows shutdown
    .on_quit(|s, _| s.save_session())
}
