use super::*;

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
fn decodes_wav_to_stereo_with_wave() {
    let path = std::env::temp_dir().join("stemruner-test.wav");
    std::fs::write(&path, wav_bytes()).unwrap();
    let clip = audio::load(&path).unwrap();
    assert_eq!(clip.sample_rate, 8000);
    assert_eq!(clip.samples.len(), 2000 * 2, "mono is duplicated to stereo");
    assert!(clip.secs() > 0.2 && clip.secs() < 0.3, "{}", clip.secs());
    assert_eq!(clip.wave.len(), 2000usize.div_ceil(audio::BUCKET));
    assert!(
        (clip.wave.peak - 0.5).abs() < 0.02,
        "peak {}",
        clip.wave.peak
    );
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

    // a temp base: this test deletes the folder it writes, never the real one
    let base = temp_base("has-stems");
    rt.state.stems.base = base.clone();
    let stems = base.join("stems").join("Neal And Jack");
    std::fs::create_dir_all(&stems).unwrap();
    std::fs::write(stems.join("Vocals.flac"), b"").unwrap();
    rt.state.set_filter(Filter::HasStems);
    assert_eq!(rt.state.visible(), vec![1]);

    rt.state.set_filter(Filter::NoStems);
    assert_eq!(rt.state.visible(), vec![0, 2, 3]);
    let _ = std::fs::remove_dir_all(&base);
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
fn a_blank_state_never_writes_the_users_library() {
    // Regression: this test used to wipe %APPDATA%\StemRuner\library.json because
    // State::default() loaded the real file and bulk removal saved over it.
    let mut s = State::default();
    assert!(s.lib.path.is_none(), "a blank state owns no library file");
    for name in ["a", "b"] {
        s.lib.songs.push(library::Song {
            path: PathBuf::from(format!("{name}.wav")),
            fragments: Vec::new(),
            secs: None,
            added: 0,
        });
    }
    s.song_sel = vec![0, 1];
    s.bulk_remove_songs();
    assert!(s.lib.songs.is_empty());
    assert!(s.lib.path.is_none(), "saving a blank state stays in memory");
}
