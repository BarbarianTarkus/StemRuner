use super::*;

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
