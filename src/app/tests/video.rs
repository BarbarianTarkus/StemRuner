use super::*;

/// The demo song's file turned into a video container: the clip is already in memory.
fn video_rt() -> Runtime<State> {
    let mut state = demo_state();
    state.lib.songs[0].path = PathBuf::from("clip.mp4");
    state.load_video();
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

#[test]
fn a_video_song_gets_the_panel_and_its_header_button() {
    let mut rt = video_rt();
    rt.frame(0.0);
    assert!(rt.state.video_on, "the panel opens with the song");
    assert!(rt.find("video-panel").is_some(), "the pictures are docked above the tracks");
    assert!(rt.find("video-splitter").is_some(), "and can be resized");
    assert!(rt.find("video-toggle").is_some(), "the header offers the toggle");
    assert!(rt.find("video-float").is_none());
}

#[test]
fn an_audio_song_has_no_video_controls() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    assert!(!rt.state.video_on);
    assert!(rt.find("video-toggle").is_none(), "nothing to show for a wav");
    assert!(rt.find("video-panel").is_none());
}

#[test]
fn the_video_buttons_wait_for_the_pointer() {
    let mut rt = video_rt();
    rt.frame(0.0);
    assert!(!rt.state.video_hover);
    assert!(
        rt.find("video-buttons").is_none(),
        "the buttons rest until the pointer is over the video"
    );
    rt.state.video_hover = true;
    rt.frame(0.016);
    assert!(rt.find("video-detach").is_some());
    assert!(rt.find("video-close").is_some());
}

#[test]
fn the_panel_detaches_into_a_floating_window_and_docks_back() {
    let mut rt = video_rt();
    rt.frame(0.0);
    rt.state.set_video_float(true);
    rt.frame(0.016);
    assert!(rt.state.video_float);
    assert!(rt.find("video-float").is_some(), "the pictures float over the workbench");
    assert!(
        rt.find("video-panel").is_none(),
        "and leave the tracks behind"
    );
    rt.state.set_video_float(false);
    rt.frame(0.016);
    assert!(rt.find("video-panel").is_some());
    assert!(rt.find("video-float").is_none());
}

#[test]
fn closing_the_panel_keeps_the_pictures_for_reopening() {
    let mut rt = video_rt();
    rt.frame(0.0);
    rt.state.set_video_on(false);
    rt.frame(0.016);
    assert!(rt.find("video-panel").is_none());
    assert!(rt.state.video.is_some(), "the player is still there");
    rt.state.set_video_on(true);
    rt.frame(0.016);
    assert!(rt.find("video-panel").is_some());
}

#[test]
fn the_floating_window_minimizes_to_its_bar_and_maximizes_to_fill() {
    let mut rt = video_rt();
    rt.frame(0.0);
    rt.state.set_video_float(true);
    rt.frame(0.016);
    assert!(rt.find("video-float").is_some());
    assert!(rt.find("video-float-grip").is_some(), "the corner resizes it");

    rt.state.set_video_min(true);
    rt.frame(0.016);
    assert!(rt.state.video_min);
    assert!(rt.find("video-float").is_some(), "the title bar stays reachable");
    assert!(
        rt.find("video-float-grip").is_none(),
        "a minimized window cannot be resized"
    );

    rt.state.set_video_min(false);
    rt.state.set_video_max(true);
    rt.frame(0.016);
    assert!(rt.state.video_max && !rt.state.video_min);
    assert!(
        rt.find("video-float-grip").is_none(),
        "a maximized window is not resized by hand"
    );
    assert!(
        rt.find("video-min").is_some(),
        "and the bar still offers minimize and restore"
    );
}
