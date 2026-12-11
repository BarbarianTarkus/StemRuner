use super::*;

/// Drags across the first lane's wave, in points from its centre.
fn drag_wave(rt: &mut Runtime<State>, from: f32, to: f32) {
    let (x, y) = rt.find("chan-wave-0").unwrap();
    rt.pointer_down(x + from, y);
    rt.pointer_move(x + from * 0.5, y);
    rt.pointer_move(x + to, y);
    rt.pointer_up(x + to, y);
    rt.frame(0.016);
}

/// Saves the demo A-B (6.0–11.5) as the first fragment.
fn save_demo_fragment(rt: &mut Runtime<State>) {
    rt.frame(0.0);
    click(rt, "save-fragment");
    rt.invalidate();
    rt.frame(0.016);
}

#[test]
fn a_drag_asks_for_a_name_and_creates_it() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    drag_wave(&mut rt, -100.0, 120.0);
    let field = rt.state.draft.as_ref().expect("the card asks for a name");
    assert_eq!(field.text, "Fragmento 1", "it comes prefilled");
    assert!(field.focused, "and takes the keyboard");
    assert!(rt.find("frag-draft").is_some(), "the card sits on the selection");
    assert!(
        rt.state.song().unwrap().fragments.is_empty(),
        "nothing is saved until Enter"
    );
    click(&mut rt, "frag-draft-create");
    let song = rt.state.song().unwrap();
    assert_eq!(song.fragments.len(), 1);
    assert_eq!(song.fragments[0].name, "Fragmento 1");
    assert!(rt.state.draft.is_none(), "the card closes");
    assert_eq!(rt.state.active_frag, Some(0), "the new fragment is picked");
}

#[test]
fn a_click_on_a_band_moves_the_cursor_and_picks_nothing() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    rt.state.a = None;
    rt.state.b = None;
    rt.state.active_frag = None;
    rt.state.looping = false;
    let head = rt.state.playhead;
    rt.invalidate();
    rt.frame(0.016);
    click(&mut rt, "chan-band-0-0");
    assert!(
        rt.state.playhead > head + 0.5,
        "the click scrubs into the band: {}",
        rt.state.playhead
    );
    assert_eq!((rt.state.a, rt.state.b), (None, None), "a click leaves A-B alone");
    assert_eq!(rt.state.active_frag, None, "and picks no fragment");
    assert!(!rt.state.looping, "nor touches the loop");
}

#[test]
fn double_clicking_a_band_picks_it_and_leaves_the_cursor() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    rt.state.a = None;
    rt.state.b = None;
    rt.state.active_frag = None;
    rt.invalidate();
    rt.frame(0.016);
    let head = rt.state.playhead;
    let (x, y) = rt.find("chan-band-0-0").unwrap();
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.frame(0.001);
        rt.pointer_up(x, y);
        rt.frame(0.001);
    }
    assert_eq!(
        (rt.state.a, rt.state.b),
        (Some(6.0), Some(11.5)),
        "the band becomes the selection"
    );
    assert_eq!(rt.state.active_frag, Some(0), "the band and its chip light up");
    assert_eq!(rt.state.playhead, head, "the cursor goes back where it was");
    assert!(rt.state.draft.is_none(), "picking a saved one opens no card");
    let msg = rt.state.notice.as_ref().map(|(m, _)| m.clone()).unwrap_or_default();
    assert!(msg.contains("seleccionado"), "the notice says so: {msg}");
}

#[test]
fn the_editing_banner_says_so_and_tunes_the_ends() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    click(&mut rt, "frag-more-0");
    click(&mut rt, "frag-menu-edit");
    assert_eq!(rt.state.editing, Some(0));
    assert!(rt.find("edit-banner").is_some(), "the banner names the edit");
    assert!(rt.find("edit-a").is_some() && rt.find("edit-b").is_some());
    // typing the exact second of A moves only the selection, not the saved fragment
    click(&mut rt, "edit-a");
    assert!(rt.state.tuning.is_some(), "the second becomes a field");
    let field = rt.state.tuning.as_mut().expect("the field is open");
    field.1.text = "4.25".to_string();
    rt.state.commit_tune();
    rt.invalidate();
    rt.frame(0.016);
    assert!((rt.state.a.unwrap() - 4.25).abs() < 1e-6, "A is exact");
    assert_eq!(rt.state.song().unwrap().fragments[0].a, 6.0, "not saved yet");
    assert!(rt.find("notice").is_some(), "editing says so");
    click(&mut rt, "edit-save");
    assert!((rt.state.song().unwrap().fragments[0].a - 4.25).abs() < 1e-6);
    assert_eq!(rt.state.editing, None, "saving leaves the bench");
    assert!(rt.find("edit-banner").is_none(), "and the banner goes");
    let msg = rt.state.notice.as_ref().map(|(m, _)| m.clone()).unwrap_or_default();
    assert!(msg.contains("actualizado"), "saving says so: {msg}");
}

#[test]
fn dragging_a_fragment_end_moves_it() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    // move A-B off the fragment's end so its handle leaves the grip free
    rt.state.a = Some(1.0);
    rt.state.b = Some(2.0);
    rt.invalidate();
    rt.frame(0.016);
    let (x, y) = rt.find("chan-grip-b-0-0").expect("the right end is grabbable");
    rt.pointer_down(x, y);
    rt.pointer_move(x + 40.0, y);
    rt.pointer_up(x + 40.0, y);
    rt.frame(0.016);
    let b = rt.state.song().unwrap().fragments[0].b;
    assert!(b > 11.6, "the end followed the pointer: {b}");
    assert_eq!(rt.state.song().unwrap().fragments[0].a, 6.0, "A stays");
}

#[test]
fn moving_the_selection_edge_of_a_picked_fragment_moves_the_fragment() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    assert_eq!(rt.state.active_frag, Some(0));
    let ([wx, _, w, _], _) = rt.presented("chan-wave-0").unwrap();
    let (_, y) = rt.find("chan-wave-0").unwrap();
    let (start, span) = rt.state.view_range();
    let x_b = wx + (((11.5 - start) / span) as f32) * w;
    rt.pointer_down(x_b, y);
    rt.pointer_move(x_b + 40.0, y);
    rt.pointer_up(x_b + 40.0, y);
    rt.frame(0.016);
    assert!(
        rt.state.song().unwrap().fragments[0].b > 11.6,
        "the saved end followed the selection edge"
    );
}

#[test]
fn the_strip_shows_each_name_and_offers_its_actions() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    assert!(rt.find("frag-strip").is_some(), "the names sit over the lanes");
    assert!(rt.find("frag-name-0").is_some(), "the chip carries the name");
    assert!(
        rt.find("frag-strip-play-0").is_some(),
        "the picked fragment offers its actions"
    );
    click(&mut rt, "frag-strip-more-0");
    assert_eq!(rt.state.frag_menu, Some(0), "the chip opens the fragment menu");
}

#[test]
fn a_new_name_skips_numbers_already_taken() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    let frag = |name: &str| library::Fragment {
        name: name.into(),
        a: 0.0,
        b: 1.0,
        speed: 1.0,
        tags: Vec::new(),
    };
    rt.state.lib.songs[0].fragments = vec![frag("Fragmento 1"), frag("Fragmento 3")];
    assert_eq!(rt.state.next_fragment_name(), "Fragmento 2");
    rt.state.lib.songs[0].fragments.clear();
    assert_eq!(rt.state.next_fragment_name(), "Fragmento 1");
}

#[test]
fn the_pointer_says_select_over_a_band_and_resize_on_its_ends() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    rt.state.a = Some(1.0);
    rt.state.b = Some(2.0);
    rt.invalidate();
    rt.frame(0.016);
    let (bx, by) = rt.find("chan-band-0-0").unwrap();
    rt.pointer_move(bx, by);
    rt.frame(0.016);
    assert_eq!(rt.cursor(), rune::Cursor::Pointer, "a band can be picked");
    let (gx, gy) = rt.find("chan-grip-b-0-0").unwrap();
    rt.pointer_move(gx, gy);
    rt.frame(0.016);
    assert_eq!(rt.cursor(), rune::Cursor::ResizeEw, "an end can be dragged");
}

#[test]
fn a_double_click_on_the_name_renames_it() {
    let mut rt = demo_rt();
    save_demo_fragment(&mut rt);
    rt.state.active_frag = None;
    rt.invalidate();
    rt.frame(0.016);
    let (x, y) = rt.find("frag-name-0").unwrap();
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.frame(0.001);
        rt.pointer_up(x, y);
        rt.frame(0.001);
    }
    assert_eq!(rt.state.renaming, Some(0), "the name turns into a field");
    assert!(rt.find("frag-rename").is_some());
    rt.state.rename.text = "riff".to_string();
    rt.state.commit_rename();
    assert_eq!(rt.state.song().unwrap().fragments[0].name, "riff");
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
