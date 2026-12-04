use super::*;

#[test]
fn the_mode_switch_shows_a_lane_per_stem_and_m_and_s_change_the_mix() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    let lane = |name: &str| Lane {
        volume: 0.8,
        ..Lane::full(name.into(), audio::Clip::synthetic(0.2))
    };
    rt.state.multi = true;
    rt.state.stem_count = 2;
    rt.state.lanes = vec![lane("Vocals"), lane("Drums")];
    rt.invalidate();
    rt.frame(0.0);
    assert!(rt.find("lane-wave-0").is_some(), "one lane per stem");
    assert!(rt.find("lane-wave-1").is_some());
    assert_eq!(rt.state.lane_gains(), vec![0.8, 0.8]);
    // a mute silences a lane, a solo silences the others
    click(&mut rt, "lane-mute-0");
    rt.frame(0.016);
    assert_eq!(rt.state.lane_gains(), vec![0.0, 0.8]);
    click(&mut rt, "lane-solo-1");
    rt.frame(0.016);
    assert_eq!(rt.state.lane_gains(), vec![0.0, 0.8]);
    // the lanes share the selection: a drag on any of their waves marks A-B
    let (x, y) = rt.find("lane-wave-0").unwrap();
    let ([_, _, w, _], _) = rt.presented("lane-wave-0").unwrap();
    rt.pointer_down(x - w * 0.2, y);
    rt.pointer_move(x + w * 0.1, y);
    rt.pointer_up(x + w * 0.1, y);
    rt.frame(0.016);
    let (a, b) = (rt.state.a.unwrap(), rt.state.b.unwrap());
    assert!(
        a > 5.0 && b > a + 3.0,
        "the lane drag moved the selection: {a}..{b}"
    );
    // back to Normal: the lanes are released and the switch shows again
    click(&mut rt, "mode-normal");
    rt.frame(0.016);
    assert!(!rt.state.multi);
    assert!(rt.state.lanes.is_empty());
    assert!(rt.find("mode-multi").is_some());
}

#[test]
fn a_surround_file_opens_six_channel_lanes_and_switches_back_to_stereo() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    let frames = 4_410;
    let mono = |level: f32| Arc::new(vec![level; frames]);
    let samples = Arc::new(vec![0.2; frames * 2]);
    let chan_samples: Vec<Arc<Vec<f32>>> = (0..6).map(|c| mono(0.1 * (c + 1) as f32)).collect();
    let chan_waves = chan_samples
        .iter()
        .map(|s| Arc::new(audio::Wave::of(s, 1, None)))
        .collect();
    rt.state.clip = Some(audio::Clip {
        wave: Arc::new(audio::Wave::of(&samples, 2, None)),
        samples,
        channels: 2,
        source_channels: 6,
        sample_rate: 44_100,
        chan_waves,
        chan_samples,
    });
    rt.state.layout_51 = true;
    rt.state.build_chans();
    assert_eq!(rt.state.chans.len(), 6, "one lane per source channel");
    assert_eq!(rt.state.chans[3].name, "Graves (LFE)");
    assert_eq!(rt.state.chans[0].pan, [1.0, 0.0]);
    assert_eq!(rt.state.chans[3].pan, [0.5, 0.5]);
    assert!(rt.state.chans[4].pick.is_none());
    assert_eq!(rt.state.chans[4].clip.channels, 1);
    assert!(
        rt.state.channels_mixed(),
        "surround only plays through the lanes"
    );
    rt.state.set_layout_51(false);
    assert_eq!(rt.state.chans.len(), 2, "stereo mode shows L and R");
    assert_eq!(rt.state.chans[1].pick, Some(1));
    assert_eq!(rt.state.chans[1].pan, [0.0, 1.0]);
    assert!(
        !rt.state.channels_mixed(),
        "an untouched stereo pair plays as one voice"
    );
}

#[test]
fn muting_a_stereo_lane_needs_the_channel_mix() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    assert!(!rt.state.channels_mixed());
    click(&mut rt, "chan-mute-0");
    rt.frame(0.016);
    assert!(rt.state.chans[0].muted);
    assert!(
        rt.state.channels_mixed(),
        "a muted channel cannot use the single voice"
    );
    click(&mut rt, "chan-mute-0");
    rt.frame(0.016);
    assert!(!rt.state.chans[0].muted);
    assert!(!rt.state.channels_mixed());
}

#[test]
fn the_mode_switch_without_stems_stays_in_multitrack_and_explains() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    click(&mut rt, "mode-multi");
    rt.frame(0.016);
    assert!(rt.state.multi, "the mode is remembered even with no stems");
    assert!(rt.state.lanes.is_empty());
    assert!(rt.find("lane-wave-0").is_none());
    assert!(rt.state.status.contains("sepáralos"), "{}", rt.state.status);
    click(&mut rt, "mode-normal");
    rt.frame(0.016);
    assert!(!rt.state.multi);
}
