use super::*;
use std::path::Path;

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

fn ready_separator(rt: &mut Runtime<State>, base: &Path) {
    rt.state.stems.set_base(base.to_path_buf());
    rt.frame(0.0);
    rt.state.stems.env = Some(stems::EnvInfo {
        variant: "cpu".into(),
        created: 0,
    });
    rt.state.stems.show_separate = true;
    rt.invalidate();
    rt.frame(0.0);
    rt.frame(0.4);
}

#[test]
fn a_finished_separation_offers_the_multitrack_and_closes() {
    let mut rt = demo_rt();
    let base = temp_base("separate-done");
    ready_separator(&mut rt, &base);
    let dir = base.join("stems").join("demo").join("htdemucs_6s.yaml");
    std::fs::create_dir_all(&dir).unwrap();
    for stem in ["Vocals", "Drums", "Bass", "Guitar", "Piano", "Other"] {
        std::fs::write(dir.join(format!("{stem}.flac")), b"").unwrap();
    }
    rt.state.stems.outputs = vec![dir.join("Vocals.flac")];
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("stems-done").is_some(), "completion is announced");
    assert!(
        rt.find("stems-estimate").is_none(),
        "no timing line once done"
    );
    assert!(rt.find("stems-to-multi").is_some());
    rt.frame(0.4);
    click(&mut rt, "stems-to-multi");
    assert!(rt.state.multi, "the multitrack opens");
    assert!(!rt.state.stems.show_separate, "the dialog closes");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn stems_of_another_song_do_not_look_finished() {
    let mut rt = demo_rt();
    let base = temp_base("separate-stale");
    ready_separator(&mut rt, &base);
    rt.state.stems.outputs = vec![base
        .join("stems")
        .join("otra canción")
        .join("htdemucs_6s.yaml")
        .join("Vocals.flac")];
    rt.invalidate();
    rt.frame(0.0);
    assert!(rt.find("stems-done").is_none());
    assert!(rt.find("stems-to-multi").is_none());
    assert!(rt.find("stems-separate-start").is_some());
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn the_separate_card_fits_every_window_size() {
    for (w, h) in [(900.0, 620.0), (1040.0, 700.0), (1448.0, 910.0)] {
        let mut rt = demo_rt_sized(w, h);
        let base = temp_base(&format!("separate-fit-{}", w as u32));
        ready_separator(&mut rt, &base);
        let ([x, y, cw, ch], _) = rt
            .presented("stems-separate-card")
            .unwrap_or_else(|| panic!("no card at {w}x{h}"));
        println!("card at {w}x{h}: {x:.1},{y:.1} {cw:.1}x{ch:.1}");
        assert!(
            x >= 0.0 && y >= 0.0 && x + cw <= w + 0.5 && y + ch <= h + 0.5,
            "card {x:.0},{y:.0} {cw:.0}x{ch:.0} does not fit {w}x{h}"
        );
        let ([_, _, pw, _], _) = rt.presented("stems-progress").unwrap();
        assert!(pw >= 240.0 && pw <= 320.0, "progress column {pw} wide");
        assert!(
            rt.find("stems-model-list").is_some(),
            "model list keeps a scroll box"
        );
        let _ = std::fs::remove_dir_all(base);
    }
}

#[test]
fn the_sidebar_auto_collapses_on_narrow_windows_and_opens_as_a_drawer() {
    let mut rt = demo_rt_sized(900.0, 620.0);
    rt.frame(0.0);
    assert!(rt.find("rail-songs").is_some(), "the rail is kept");
    assert!(rt.find("sidebar-panel").is_none());
    click(&mut rt, "rail-songs");
    assert!(rt.state.sidebar_drawer);
    assert!(rt.find("sidebar-panel").is_some(), "the drawer is open");
    click(&mut rt, "sidebar-close");
    assert!(!rt.state.sidebar_drawer, "close only hides the drawer");
    assert!(rt.state.sidebar_open, "the wide-window preference stays");
}

#[test]
fn done_and_usage_still_fit_the_smallest_window() {
    let mut rt = demo_rt_sized(900.0, 620.0);
    let base = temp_base("separate-small-done");
    ready_separator(&mut rt, &base);
    rt.state.stems.outputs = vec![base.join("stems").join("demo").join("m").join("Vocals.flac")];
    rt.state.stems.usage = Some(stems::Usage {
        cpu: 12.0,
        gpu: 3.0,
        ram: 8.0,
        vram: 2.0,
    });
    rt.invalidate();
    rt.frame(0.016);
    let ([_, y, _, ch], _) = rt.presented("stems-separate-card").unwrap();
    assert!(y >= 0.0 && y + ch <= 620.5, "card bottom {:.1}", y + ch);
    let ([_, _, _, progress_h], _) = rt.presented("stems-progress").unwrap();
    assert!(
        progress_h >= 300.0,
        "the progress column is squeezed to {progress_h:.1}"
    );
    let ([_, vram_y, _, vram_h], _) = rt.presented("usage-vram").unwrap();
    assert!(vram_y + vram_h <= y + ch, "resources spill past the card");
    assert!(rt.presented("usage-vram").is_some());
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn the_separator_fits_a_zoomed_and_enlarged_interface() {
    let mut rt = demo_rt_sized(900.0, 620.0);
    rt.state.settings.ui_scale = 1.5;
    rt.state.settings.text_scale = Some(1.5);
    let base = temp_base("separate-zoom");
    ready_separator(&mut rt, &base);
    let ([wx, wy, ww, wh], _) = rt.presented("stems-separate-overlay").unwrap();
    let ([x, y, cw, ch], _) = rt.presented("stems-separate-card").unwrap();
    assert!(
        x >= wx - 0.5 && y >= wy - 0.5 && x + cw <= wx + ww + 0.5 && y + ch <= wy + wh + 0.5,
        "zoomed card {x:.0},{y:.0} {cw:.0}x{ch:.0} escapes {wx:.0},{wy:.0} {ww:.0}x{wh:.0}"
    );
    assert!(
        rt.find("stems-separate-start").is_some(),
        "the action stays reachable"
    );
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn assistive_tech_hears_progress_and_completion() {
    let mut rt = demo_rt();
    let base = temp_base("separate-a11y");
    ready_separator(&mut rt, &base);
    let tree = rt.accessibility_json().to_string();
    assert!(
        tree.contains("\"role\":\"progress-indicator\""),
        "progress is exposed as a progress bar"
    );
    let dir = base.join("stems").join("demo").join("htdemucs_6s.yaml");
    std::fs::create_dir_all(&dir).unwrap();
    for stem in ["Vocals", "Drums", "Bass", "Guitar", "Piano", "Other"] {
        std::fs::write(dir.join(format!("{stem}.flac")), b"").unwrap();
    }
    rt.state.stems.outputs = vec![dir.join("Vocals.flac")];
    rt.invalidate();
    rt.frame(0.4);
    let tree = rt.accessibility_json().to_string();
    assert!(tree.contains("Separación completada"), "completion is announced");
    assert!(tree.contains("\"role\":\"status\""), "as a live status region");
    let _ = std::fs::remove_dir_all(base);
}