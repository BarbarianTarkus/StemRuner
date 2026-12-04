use super::*;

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
