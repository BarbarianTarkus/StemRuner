use super::*;

fn open_interface(rt: &mut Runtime<State>) {
    rt.state.ytdlp.finding = true;
    rt.frame(0.0);
    press(
        rt,
        "k",
        rune::Mods {
            ctrl: true,
            ..Default::default()
        },
    );
    click(rt, "settings-tab-interface");
}

#[test]
fn the_palette_row_switches_the_whole_palette() {
    let mut rt = demo_rt();
    open_interface(&mut rt);
    assert!(rt.find("preset-dracula").is_some(), "the presets are shown");
    click(&mut rt, "preset-dracula");
    assert_eq!(rt.state.settings.preset, settings::Preset::Dracula);
    rt.invalidate();
    rt.frame(0.016);
    click(&mut rt, "preset-default");
    assert_eq!(rt.state.settings.preset, settings::Preset::Default);
}

#[test]
fn a_typed_colour_overrides_the_palette_and_resets() {
    // the app's own runtime, so poll applies what the fields hold
    let mut rt = demo_app_rt();
    open_interface(&mut rt);
    assert!(rt.state.show_settings);
    click(&mut rt, "settings-tab-colors");
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("color-accent").is_some(), "the colour fields are shown");

    let accent = settings::Role::ALL
        .iter()
        .position(|r| *r == settings::Role::Accent)
        .unwrap();
    rt.state.color_drafts[accent].text = "#ff0000".to_string();
    rt.frame(0.016);
    assert_eq!(
        rt.state.settings.colors.get("accent").map(String::as_str),
        Some("#ff0000")
    );
    assert_eq!(rt.state.settings.preset, settings::Preset::Default);

    let bg = settings::Role::ALL
        .iter()
        .position(|r| *r == settings::Role::Bg)
        .unwrap();
    rt.state.color_drafts[bg].text = "not a colour".to_string();
    rt.frame(0.016);
    assert!(!rt.state.settings.colors.contains_key("bg"), "a bad hex is ignored");

    click(&mut rt, "colors-reset");
    assert!(rt.state.settings.colors.is_empty());
    assert_eq!(rt.state.color_drafts[accent].text, "", "the fields are cleared");
}

#[test]
fn the_font_picker_lists_the_installed_families_and_applies_one() {
    let mut rt = demo_rt();
    open_interface(&mut rt);
    let first = rune::text::installed_families()
        .iter()
        .map(|family| family.name().to_string())
        .find(|name| !name.starts_with('@'));

    click(&mut rt, "font-open");
    assert!(rt.state.font_picker);
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("font-search").is_some(), "the picker lists the families");
    assert!(rt.find("font-integrated").is_some());

    click(&mut rt, "font-integrated");
    assert!(!rt.state.font_picker, "choosing closes the picker");
    assert_eq!(rt.state.settings.font, None);
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("font-search").is_none(), "the tab is back");

    let Some(name) = first else {
        return; // a machine with no system fonts still gets the built-in one
    };
    click(&mut rt, "font-open");
    rt.invalidate();
    rt.frame(0.016);
    click(&mut rt, "font-0");
    assert_eq!(rt.state.settings.font.as_deref(), Some(name.as_str()));
    assert!(!rt.state.font_picker);
}