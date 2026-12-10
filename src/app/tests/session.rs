use super::*;
use crate::session::Session;

#[test]
fn a_saved_session_puts_the_song_back_where_it_was() {
    let mut s = demo_state();
    s.apply_session(&Session {
        playhead: 8.0,
        speed: 1.25,
        zoom: 4.0,
        view0: 5.0,
        a: Some(6.0),
        b: Some(11.5),
        looping: true,
        bpm: 96.0,
        beat: 3,
        ..Session::default()
    });
    assert_eq!(s.playhead, 8.0);
    assert_eq!(s.speed, 1.25);
    assert_eq!(s.zoom, 4.0);
    assert!((s.view_range().0 - 5.0).abs() < 1e-9);
    assert_eq!((s.a, s.b), (Some(6.0), Some(11.5)));
    assert!(s.looping);
    assert_eq!((s.bpm, s.beat), (96.0, 3));
}

#[test]
fn a_session_outside_the_song_is_dropped() {
    let mut s = demo_state();
    s.apply_session(&Session {
        playhead: 999.0,
        speed: 0.0,
        zoom: 0.0,
        a: Some(9.0),
        b: Some(3.0),
        looping: true,
        ..Session::default()
    });
    assert_eq!(s.playhead, 24.0, "the playhead stops at the end");
    assert_eq!(s.speed, 1.0);
    assert_eq!(s.zoom, 1.0);
    assert_eq!((s.a, s.b), (None, None), "B before A is not a loop");
    assert!(!s.looping);
}

#[test]
fn with_no_song_open_a_session_changes_nothing() {
    let mut s = State::default();
    s.apply_session(&Session {
        playhead: 5.0,
        a: Some(1.0),
        b: Some(2.0),
        ..Session::default()
    });
    assert_eq!(s.playhead, 0.0);
    assert_eq!((s.a, s.b), (None, None));
}
