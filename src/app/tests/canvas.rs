use super::*;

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

#[test]
fn focusing_a_fragment_shorter_than_the_minimum_zoom_does_not_panic() {
    let mut s = State {
        clip: Some(audio::Clip::synthetic(0.3)),
        ..State::default()
    };
    s.focus_range(0.05, 0.25);
    assert!(s.zoom.is_finite() && s.zoom > 0.0);
}

#[test]
fn the_wave_switch_changes_and_keeps_the_mode() {
    use crate::settings::WaveMode;
    let mut rt = demo_rt();
    rt.frame(0.0);
    assert_eq!(
        rt.state.wave_mode,
        WaveMode::Detail,
        "detail is the default"
    );
    assert!(rt.find("wave-switch").is_some(), "the switch is on screen");

    click(&mut rt, "wave-rms");
    assert_eq!(rt.state.wave_mode, WaveMode::Rms);
    assert_eq!(
        rt.state.settings.wave_mode,
        WaveMode::Rms,
        "the choice is saved"
    );
    assert!(rt.find("chan-wave-0").is_some(), "the wave is still drawn");

    click(&mut rt, "wave-peaks");
    assert_eq!(rt.state.wave_mode, WaveMode::Peaks);
    assert_eq!(rt.state.settings.wave_mode, WaveMode::Peaks);

    click(&mut rt, "wave-detail");
    assert_eq!(rt.state.wave_mode, WaveMode::Detail);
}
