use super::*;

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
    assert!(
        (rt.state.settings.ui_scale - 1.1).abs() < 1e-3,
        "ctrl+plus enlarges the interface: {}",
        rt.state.settings.ui_scale
    );
    press(&mut rt, "+", ctrl);
    press(&mut rt, "-", ctrl);
    press(&mut rt, "-", ctrl);
    assert!(
        (rt.state.settings.ui_scale - 1.0).abs() < 1e-3,
        "ctrl+minus shrinks it back: {}",
        rt.state.settings.ui_scale
    );
    press(&mut rt, "+", ctrl);
    press(&mut rt, "0", ctrl);
    assert!(
        (rt.state.settings.ui_scale - 1.0).abs() < 1e-3,
        "ctrl+0 resets the interface: {}",
        rt.state.settings.ui_scale
    );
    let mut alt = rune::Mods::default();
    alt.alt = true;
    press(&mut rt, "+", alt);
    assert!(rt.state.zoom > 1.2, "alt+plus zooms the wave: {}", rt.state.zoom);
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
fn focused_key(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(rune::KeyEvent {
        key,
        mods: rune::Mods::default(),
    });
    rt.frame(0.016);
}

#[test]
fn tab_walks_the_controls_and_enter_presses_the_focused_one() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    key(&mut rt, Key::Tab);
    let first = focused_key(&rt).expect("Tab focuses a control");
    key(&mut rt, Key::Tab);
    let second = focused_key(&rt).expect("Tab moves on");
    assert_ne!(first, second, "Tab reaches the next control");
    key(&mut rt, Key::Tab);
    assert!(focused_key(&rt).is_some(), "focus keeps moving forward");
}

#[test]
fn enter_activates_the_control_that_was_clicked() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    let mut ctrl = rune::Mods::default();
    ctrl.ctrl = true;
    press(&mut rt, "k", ctrl);
    rt.frame(0.4);
    click(&mut rt, "settings-tab-interface");
    click(&mut rt, "ui-zoom-in");
    assert!((rt.state.settings.ui_scale - 1.1).abs() < 1e-3);
    key(&mut rt, Key::Enter);
    assert!(
        (rt.state.settings.ui_scale - 1.25).abs() < 1e-3,
        "Enter repeats the focused zoom button: {}",
        rt.state.settings.ui_scale
    );
}

#[test]
fn space_pauses_in_every_view() {
    let mut rt = demo_app_rt();
    rt.frame(0.0);
    rt.state.playing = true;
    key(&mut rt, Key::Text(" ".into()));
    assert!(!rt.state.playing, "space pauses the single song");
    rt.state.multi = true;
    rt.state.lanes = vec![Lane::full("Vocals".into(), audio::Clip::synthetic(0.2))];
    rt.state.playing = true;
    key(&mut rt, Key::Text(" ".into()));
    assert!(!rt.state.playing, "space pauses the multitrack");
}

#[test]
fn space_is_recorded_while_its_row_has_focus() {
    let mut rt = demo_app_rt();
    rt.frame(0.0);
    let mut ctrl = rune::Mods::default();
    ctrl.ctrl = true;
    press(&mut rt, "k", ctrl);
    rt.frame(0.4);
    click(&mut rt, "settings-tab-keys");
    click(&mut rt, "bind-metro");
    assert_eq!(rt.state.capturing.as_deref(), Some("metro"));
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.settings.binding("metro"), "Espacio");
    assert!(rt.state.capturing.is_none(), "the shortcut was recorded");
}

#[test]
fn space_stops_transporting_once_play_answers_to_another_key() {
    let mut rt = demo_app_rt();
    rt.frame(0.0);
    rt.state.settings.set("play", "P");
    rt.state.playing = true;
    key(&mut rt, Key::Text(" ".into()));
    assert!(rt.state.playing, "space leaves the rebuilt play key alone");
}

#[test]
fn space_is_the_transport_even_with_a_control_focused() {
    let mut rt = demo_app_rt();
    rt.frame(0.0);
    rt.state.multi = true;
    rt.state.lanes = vec![Lane::full("Vocals".into(), audio::Clip::synthetic(0.2))];
    rt.frame(0.016);
    click(&mut rt, "lane-mute-0");
    assert!(rt.state.lanes[0].muted, "the mute button took the click");
    rt.state.playing = true;
    key(&mut rt, Key::Text(" ".into()));
    assert!(
        rt.state.lanes[0].muted,
        "space leaves the focused button alone"
    );
    assert!(!rt.state.playing, "space pauses the multitrack");
}

#[test]
fn escape_closes_the_settings_modal() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    let mut ctrl = rune::Mods::default();
    ctrl.ctrl = true;
    press(&mut rt, "k", ctrl);
    rt.frame(0.4);
    assert!(rt.state.show_settings);
    key(&mut rt, Key::Escape);
    assert!(!rt.state.show_settings, "Escape dismisses the modal");
}