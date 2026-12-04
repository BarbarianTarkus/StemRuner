use super::*;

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
