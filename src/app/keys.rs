use super::*;

use rune::{Key, KeyEvent, Tx};

use crate::settings;

pub(crate) fn on_key(s: &mut State, event: &KeyEvent, _tx: &mut Tx) -> bool {
    handle_key(s, &event.key, &event.mods)
}

/// The transport wins over a focused control: Rune gives every key to the focused control
/// first, so `on_key` never sees it after a click on a button, the sidebar or a track.
pub(crate) fn on_key_capture(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.text_focused() {
        return false;
    }
    // A shortcut being recorded takes every key: the focused row would otherwise press itself.
    if s.capturing.is_some() {
        handle_key(s, &event.key, &event.mods);
        return true;
    }
    // Modals and the song menu keep every key.
    if s.show_settings
        || s.ytdlp.open
        || s.stems.show_install
        || s.stems.show_separate
        || s.song_menu.is_some()
    {
        return false;
    }
    if settings::key_name(&event.key).as_deref() != Some(s.settings.binding("play").as_str()) {
        return false;
    }
    s.play_pause();
    true
}

/// The shortcut logic, without a `Tx`, so the tests can drive it directly.
pub(crate) fn handle_key(s: &mut State, key: &Key, mods: &rune::Mods) -> bool {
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
pub(crate) fn capture_key(s: &mut State, key: &Key, name: &str) -> bool {
    let Some(action) = s.capturing.take() else {
        return false;
    };
    if *key != Key::Escape {
        let taken = s.settings.holder(&action, name).map(str::to_string);
        s.settings.set(&action, name);
        s.settings.save();
        if taken.is_some() {
            let label = crate::settings::ACTIONS
                .iter()
                .find(|(id, ..)| *id == action)
                .map_or(action.as_str(), |a| a.1);
            s.status = t!(
                "%{name} también era el atajo de otra acción; ahora es el de %{action}.",
                name = crate::settings::key_label(name),
                action = t!(label)
            )
            .to_string();
        }
    }
    true
}

/// Overlays, the song menu and the settings panel swallow every key but Escape.
pub(crate) fn modal_key(s: &mut State, key: &Key) -> Option<bool> {
    if s.ytdlp.open {
        if *key == Key::Escape {
            s.ytdlp.close();
        }
        return Some(true);
    }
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
    if s.sidebar_drawer && *key == Key::Escape {
        s.sidebar_drawer = false;
        return Some(true);
    }
    None
}

/// Fixed chords: Ctrl/Cmd +, - and 0 change the interface size, Alt + and - the waveform.
pub(crate) fn zoom_chord(s: &mut State, key: &Key, mods: &rune::Mods) -> bool {
    if mods.ctrl || mods.cmd {
        if matches!(key, Key::Text(t) if t.eq_ignore_ascii_case("k")) {
            s.show_settings = !s.show_settings;
            s.capturing = None;
            return true;
        }
        if matches!(key, Key::Text(t) if t == "0") {
            s.settings.zoom_reset();
            return true;
        }
        let up = match &key {
            Key::Text(t) if t == "+" || t == "=" => Some(true),
            Key::Text(t) if t == "-" || t == "_" => Some(false),
            _ => None,
        };
        if let Some(up) = up {
            s.settings.zoom_step(up);
            return true;
        }
        return false;
    }
    if !mods.alt {
        return false;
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
pub(crate) fn speed_key(s: &mut State, key: &Key) -> bool {
    match &key {
        Key::Text(t) if t == "+" || t == "=" => s.set_speed(s.speed + 0.05),
        Key::Text(t) if t == "-" || t == "_" => s.set_speed(s.speed - 0.05),
        _ => return false,
    }
    true
}

/// Runs the action bound to `name`; false when nothing is bound.
pub(crate) fn run_action(s: &mut State, name: &str) -> bool {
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
            s.close_draft();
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
