#[cfg(test)]
mod tests {
    use crate::app::keys::handle_key;
    use crate::*;
    use rune::Key;
    use rune::{Env, Runtime};
    use std::sync::Arc;

    fn demo_rt() -> Runtime<State> {
        // in-memory library: headless tests never touch the user's file
        let mut state = State {
            lib: library::Library::default(),
            ..State::default()
        };
        state.load_demo();
        state.side_tab = SideTab::Fragments;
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
    fn dropping_audio_files_adds_them_to_the_library() {
        let dir = std::env::temp_dir().join("stemruner-drop");
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("suelto.wav");
        std::fs::write(&song, wav_bytes()).unwrap();
        let other = dir.join("notas.txt");
        std::fs::write(&other, b"hola").unwrap();
        let mut rt = Runtime::new(
            State {
                lib: library::Library::default(),
                ..State::default()
            },
            view::view,
            (1040.0, 700.0),
            Env {
                system_dark: true,
                scale: 2.0,
            },
        );
        rt.frame(0.0);
        rt.drag_files(vec![song.clone()], Some((700.0, 300.0)));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.drop_hot, "the window shows it is a drop target");
        rt.drop_files(vec![other], Some((700.0, 300.0)));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.lib.songs.len(), 0, "text files are not music");
        rt.drop_files(vec![song], Some((700.0, 300.0)));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.lib.songs.len(), 1);
        assert_eq!(rt.state.index, Some(0));
        assert!(
            rt.state.clip.is_some(),
            "the dropped song is decoded and loaded"
        );
        assert!(!rt.state.drop_hot);
    }

    #[test]
    fn decodes_wav_to_stereo_with_peaks() {
        let path = std::env::temp_dir().join("stemruner-test.wav");
        std::fs::write(&path, wav_bytes()).unwrap();
        let clip = audio::load(&path).unwrap();
        assert_eq!(clip.sample_rate, 8000);
        assert_eq!(clip.samples.len(), 2000 * 2, "mono is duplicated to stereo");
        assert!(clip.secs() > 0.2 && clip.secs() < 0.3, "{}", clip.secs());
        assert_eq!(clip.peaks.len(), audio::PEAKS);
        assert!(clip.peaks.iter().any(|p| *p > 0.3), "peaks carry the tone");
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
    fn saving_a_fragment_puts_it_in_the_strip() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let (x, y) = rt.find("save-fragment").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
        assert_eq!(
            rt.state.song().unwrap().fragments.len(),
            1,
            "fragment saved"
        );
        assert_eq!(rt.state.song().unwrap().fragments[0].name, "Fragmento 1");
        assert!(rt.find("frag-0").is_some(), "strip shows it");
    }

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
        rt.state.clip = Some(audio::Clip {
            samples: Arc::new(vec![0.2; frames * 2]),
            channels: 2,
            source_channels: 6,
            sample_rate: 44_100,
            peaks: vec![0.2; audio::PEAKS],
            gain: 1.0,
            chan_peaks: (0..6).map(|_| vec![0.2; audio::PEAKS]).collect(),
            chan_samples: (0..6).map(|c| mono(0.1 * (c + 1) as f32)).collect(),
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
    fn two_selected_fragments_merge_into_one_spanning_both() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let frag = |a: f64, b: f64, name: &str, tags: &[&str]| library::Fragment {
            name: name.into(),
            a,
            b,
            speed: 1.0,
            tags: tags.iter().map(|t| t.to_string()).collect(),
        };
        rt.state.lib.songs[0].fragments = vec![
            frag(2.0, 4.0, "riff", &["intro"]),
            frag(6.0, 9.0, "riff 2", &["solo"]),
        ];
        rt.state.toggle_frag_sel(0);
        rt.state.toggle_frag_sel(1);
        rt.state.bulk_merge_fragments();
        let merged = &rt.state.lib.songs[0].fragments;
        assert_eq!(merged.len(), 1, "the selection becomes one fragment");
        assert_eq!((merged[0].a, merged[0].b), (2.0, 9.0));
        assert_eq!(merged[0].name, "riff");
        assert_eq!(
            merged[0].tags,
            vec!["intro".to_string(), "solo".to_string()]
        );
        assert!(rt.state.frag_sel.is_empty());
    }

    #[test]
    fn the_sidebar_collapses_to_a_rail_and_opens_again() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        assert!(rt.find("side-tab-songs").is_some());
        click(&mut rt, "sidebar-close");
        rt.frame(0.016);
        assert!(!rt.state.sidebar_open);
        assert!(rt.find("side-tab-songs").is_none());
        assert!(rt.find("rail-songs").is_some(), "the rail stays reachable");
        click(&mut rt, "rail-songs");
        rt.frame(0.016);
        assert!(rt.state.sidebar_open);
        assert_eq!(rt.state.side_tab, SideTab::Songs);
        assert!(rt.find("song-0").is_some());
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

    fn press(rt: &mut Runtime<State>, text: &str, mods: rune::Mods) {
        let key = Key::Text(text.into());
        handle_key(&mut rt.state, &key, &mods);
        rt.frame(0.016);
    }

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
        assert!(rt.state.zoom > 1.2, "ctrl+plus zooms in: {}", rt.state.zoom);
        press(&mut rt, "-", ctrl);
        assert!(
            (rt.state.zoom - 1.0).abs() < 1e-3,
            "ctrl+minus zooms back out: {}",
            rt.state.zoom
        );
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
    fn the_practice_speed_is_kept_across_fragments() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        assert!((rt.state.song().unwrap().fragments[0].speed - 1.0).abs() < 1e-3);
        rt.state.set_speed(0.75);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "frag-0");
        assert!(
            (rt.state.speed - 0.75).abs() < 1e-3,
            "opening a fragment keeps the speed: {}",
            rt.state.speed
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
    fn cutting_at_the_cursor_splits_the_fragment_in_two() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        rt.state.seek(8.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "cut");
        let song = rt.state.song().unwrap();
        assert_eq!(song.fragments.len(), 2);
        assert_eq!(song.fragments[0].name, "Fragmento 1 · parte 1");
        assert!((song.fragments[0].b - 8.0).abs() < 1e-6);
        assert_eq!(song.fragments[1].name, "Fragmento 1 · parte 2");
        assert!((song.fragments[1].a - 8.0).abs() < 1e-6);
        assert!((song.fragments[1].b - 11.5).abs() < 1e-6);
    }

    #[test]
    fn cutting_the_same_fragment_twice_keeps_numbering_from_the_base_name() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        rt.state.seek(8.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "cut");
        rt.state.seek(10.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "cut");
        let names: Vec<String> = rt
            .state
            .song()
            .unwrap()
            .fragments
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(
            names,
            [
                "Fragmento 1 · parte 1",
                "Fragmento 1 · parte 2",
                "Fragmento 1 · parte 3"
            ]
        );
    }

    #[test]
    fn the_joined_loop_covers_the_fragments_marked() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        rt.state.a = Some(2.0);
        rt.state.b = Some(4.0);
        rt.invalidate();
        rt.frame(0.016);
        click(&mut rt, "save-fragment");
        click(&mut rt, "frag-more-0");
        click(&mut rt, "frag-menu-join");
        click(&mut rt, "frag-more-1");
        click(&mut rt, "frag-menu-join");
        assert_eq!(rt.state.join_sel, vec![0, 1]);
        assert_eq!(rt.state.join_span(), Some((2.0, 11.5)));
        click(&mut rt, "join-loop");
        assert_eq!((rt.state.a, rt.state.b), (Some(2.0), Some(11.5)));
        assert!(rt.state.looping, "the joined loop is on");
        assert!(rt.state.playing, "and it starts playing");
    }

    #[test]
    fn tags_are_saved_and_filter_the_strip() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        rt.state.tag_edit.text = "intro, Solo, intro".into();
        rt.frame(0.016);
        click(&mut rt, "save-fragment");
        let tags = rt.state.song().unwrap().fragments[0].tags.clone();
        assert_eq!(tags, ["intro", "Solo"], "commas split, repeats drop");
        assert_eq!(
            rt.state.tag_edit.text, "",
            "the tag field clears after saving"
        );
        assert_eq!(rt.state.fragment_tags(), ["intro", "Solo"]);
        rt.state.frag_filter = Some("solo".into());
        rt.invalidate();
        rt.frame(0.016);
        assert!(
            rt.find("frag-0").is_some(),
            "the tag matches regardless of case"
        );
        rt.state.frag_filter = Some("outro".into());
        rt.invalidate();
        rt.frame(0.016);
        assert!(rt.find("frag-0").is_none(), "no fragment carries that tag");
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
    fn the_sidebar_filters_searches_and_sorts_songs() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        let push = |rt: &mut Runtime<State>, name: &str, folder: &str, added: u64, frags: usize| {
            let mut song = library::Song {
                path: PathBuf::from(folder).join(format!("{name}.flac")),
                fragments: Vec::new(),
                secs: None,
                added,
            };
            for n in 0..frags {
                song.fragments.push(library::Fragment {
                    name: format!("f{n}"),
                    a: 0.0,
                    b: 1.0,
                    speed: 1.0,
                    tags: Vec::new(),
                });
            }
            rt.state.lib.songs.push(song);
        };
        push(&mut rt, "Neal And Jack", "King Crimson", 300, 2);
        push(&mut rt, "Matte Kudasai", "King Crimson", 200, 0);
        push(&mut rt, "Frame by Frame", "Beat", 100, 1);
        let state = &rt.state;
        assert_eq!(state.lib.songs.len(), 4);
        assert_eq!(state.visible().len(), 4);

        rt.state.query.text = "king".into();
        assert_eq!(rt.state.visible().len(), 2);
        rt.state.query.text.clear();

        rt.state.set_filter(Filter::Fragments);
        assert_eq!(rt.state.visible(), vec![1, 3]);

        let stems = rt.state.stems.base.join("stems").join("Neal And Jack");
        std::fs::create_dir_all(&stems).unwrap();
        std::fs::write(stems.join("Vocals.flac"), b"").unwrap();
        rt.state.set_filter(Filter::HasStems);
        assert_eq!(rt.state.visible(), vec![1]);

        rt.state.set_filter(Filter::NoStems);
        assert_eq!(rt.state.visible(), vec![0, 2, 3]);
        std::fs::remove_dir_all(rt.state.stems.base.join("stems")).ok();
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.016);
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
    fn editing_a_fragment_updates_it_in_place() {
        let mut rt = demo_rt();
        rt.frame(0.0);
        click(&mut rt, "save-fragment");
        assert_eq!(rt.state.song().unwrap().fragments.len(), 1);
        click(&mut rt, "frag-more-0");
        click(&mut rt, "frag-menu-edit");
        assert_eq!(rt.state.editing, Some(0));
        assert_eq!(rt.state.edit.text, "Fragmento 1");
        click(&mut rt, "faster");
        click(&mut rt, "faster");
        click(&mut rt, "save-fragment");
        let song = rt.state.song().unwrap();
        assert_eq!(song.fragments.len(), 1, "updated, not appended");
        assert!(
            (song.fragments[0].speed - 1.10).abs() < 1e-3,
            "{}",
            song.fragments[0].speed
        );
        assert_eq!(rt.state.editing, None);
    }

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

    fn temp_base(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("stemruner-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    #[test]
    fn the_stems_chip_opens_the_installer_and_escape_closes_it() {
        let mut rt = demo_rt();
        let base = temp_base("install");
        rt.state.stems.set_base(base.clone());
        rt.frame(0.0);
        click(&mut rt, "stems");
        assert!(
            rt.state.stems.show_install,
            "no environment yet: install first"
        );
        assert!(rt.find("stems-install").is_some());
        assert!(rt.find("stems-folder").is_some());
        assert!(rt.find("stems-existing").is_some());
        handle_key(&mut rt.state, &Key::Escape, &rune::Mods::default());
        rt.frame(0.016);
        assert!(!rt.state.stems.show_install);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_separation_panel_lists_the_design_models_and_filters_two_stems() {
        let mut rt = demo_rt();
        let base = temp_base("separate");
        rt.state.stems.set_base(base.clone());
        rt.frame(0.0);
        rt.state.stems.env = Some(stems::EnvInfo {
            variant: "cpu".into(),
            created: 0,
        });
        rt.state.stems.history.push(stems::SepRecord {
            model: "htdemucs_ft.yaml".into(),
            device: "CPU".into(),
            audio_secs: 12.0,
            wall_secs: 36.0,
            at: 0,
        });
        rt.state.stems.show_separate = true;
        rt.frame(0.0);
        assert!(rt.find("model-htdemucs_ft.yaml").is_some());
        assert!(
            rt.find("stems-estimate").is_some(),
            "the timing line is drawn"
        );
        assert!(
            rt.find("stems-open").is_some(),
            "no stems yet: folder button disabled"
        );
        assert!(rt.find("stems-separate-start").is_some());
        click(&mut rt, "stem-filter-2 Stems");
        assert_eq!(rt.state.stems.visible_models().len(), 4);
        assert!(rt.find("model-htdemucs_ft.yaml").is_none(), "filtered out");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn right_click_opens_the_song_menu_and_removal_keeps_the_file() {
        let mut rt = demo_rt();
        rt.state.side_tab = SideTab::Songs;
        rt.invalidate();
        rt.frame(0.0);
        let (x, y) = rt.find("song-0").unwrap();
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        rt.frame(0.016);
        assert_eq!(rt.state.song_menu, Some(0));
        assert!(rt.find("song-menu-remove").is_some());
        assert!(rt.find("song-menu-reveal").is_some());
        let (menu_x, _) = rt.find("song-menu").unwrap();
        assert!(
            menu_x > 260.0,
            "the menu opens beside the sidebar, at {menu_x}"
        );

        handle_key(&mut rt.state, &Key::Escape, &rune::Mods::default());
        rt.frame(0.016);
        assert!(rt.state.song_menu.is_none(), "escape closes the menu");
        assert_eq!(rt.state.lib.songs.len(), 1, "the entry survives");

        rt.state.song_menu = Some(0);
        rt.frame(0.016);
        click(&mut rt, "song-menu-remove");
        assert!(rt.state.lib.songs.is_empty(), "only the library entry goes");
        assert!(rt.state.index.is_none());
        assert!(rt.state.clip.is_none());
        assert!(rt.state.song_menu.is_none());
    }

    #[test]
    fn bulk_removal_deletes_every_marked_row() {
        let mut s = State::default();
        s.lib.songs.clear();
        for name in ["a", "b", "c"] {
            s.lib.songs.push(library::Song {
                path: PathBuf::from(format!("{name}.wav")),
                fragments: Vec::new(),
                secs: None,
                added: 0,
            });
        }
        s.song_sel = vec![2, 0]; // marked out of order, as clicks arrive
        s.bulk_remove_songs();
        let left: Vec<_> = s
            .lib
            .songs
            .iter()
            .map(|x| x.path.display().to_string())
            .collect();
        assert_eq!(left, vec!["b.wav".to_string()]);
    }

    #[test]
    fn bulk_fragment_removal_ignores_click_order() {
        let mut s = State::default();
        s.lib.songs.clear();
        let mut song = library::Song {
            path: PathBuf::from("a.wav"),
            fragments: Vec::new(),
            secs: None,
            added: 0,
        };
        for n in 0..3 {
            song.fragments.push(library::Fragment {
                name: format!("f{n}"),
                a: 0.0,
                b: 1.0,
                speed: 1.0,
                tags: Vec::new(),
            });
        }
        s.lib.songs.push(song);
        s.index = Some(0);
        s.frag_sel = vec![2, 0];
        s.bulk_remove_fragments();
        assert_eq!(s.lib.songs[0].fragments.len(), 1);
        assert_eq!(s.lib.songs[0].fragments[0].name, "f1");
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
}
