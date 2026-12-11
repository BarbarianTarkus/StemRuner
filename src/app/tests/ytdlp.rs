use super::*;

#[test]
fn settings_tabs_switch_between_shortcuts_interface_and_ytdlp() {
    let mut rt = demo_rt();
    // never run the real yt-dlp from a test
    rt.state.ytdlp.finding = true;
    rt.frame(0.0);
    let ctrl = rune::Mods {
        ctrl: true,
        ..Default::default()
    };
    press(&mut rt, "k", ctrl);
    assert!(rt.state.show_settings);
    click(&mut rt, "settings-tab-ytdlp");
    assert_eq!(rt.state.settings_tab, SettingsTab::Ytdlp);
    assert!(rt.find("ytdlp-check").is_some());
    assert!(rt.find("bind-play").is_none(), "the shortcuts are gone");
    rt.state.ytdlp.ffmpeg = Some(PathBuf::from("ffmpeg"));
    rt.state.ytdlp.ffmpeg_version = Some("7.1.1".into());
    rt.invalidate();
    rt.frame(0.016);
    click(&mut rt, "ytdlp-mode-video");
    assert!(
        rt.state.settings.download_video,
        "the settings tab stores the video mode"
    );
    click(&mut rt, "settings-tab-keys");
    assert!(rt.find("bind-play").is_some(), "the shortcuts are back");
    click(&mut rt, "settings-tab-interface");
    assert!(rt.find("lang-en").is_some());
    assert!(rt.find("ytdlp-check").is_none());
}

#[test]
fn settings_open_on_the_interface_tab() {
    let mut rt = demo_rt();
    rt.frame(0.0);
    press(
        &mut rt,
        "k",
        rune::Mods {
            ctrl: true,
            ..Default::default()
        },
    );
    assert_eq!(rt.state.settings_tab, SettingsTab::Interface);
    assert!(rt.find("theme-system").is_some(), "the interface is shown");
    assert!(rt.find("bind-play").is_none(), "the shortcuts are not");
}

#[test]
fn a_changed_shortcut_resets_on_its_own_row() {
    let mut rt = demo_rt();
    rt.state.settings.set("play", "P");
    rt.frame(0.0);
    press(
        &mut rt,
        "k",
        rune::Mods {
            ctrl: true,
            ..Default::default()
        },
    );
    click(&mut rt, "settings-tab-keys");
    assert!(rt.find("bind-reset-play").is_some(), "the changed row offers it");
    assert!(
        rt.find("bind-reset-back").is_none(),
        "an untouched row does not"
    );
    click(&mut rt, "bind-reset-play");
    assert_eq!(rt.state.settings.binding("play"), "Espacio");
    assert!(rt.find("bind-reset-play").is_none());
}

#[test]
fn the_theme_row_switches_palettes_and_hides_oled_in_light() {
    let mut rt = demo_rt();
    rt.state.ytdlp.finding = true;
    rt.frame(0.0);
    press(
        &mut rt,
        "k",
        rune::Mods {
            ctrl: true,
            ..Default::default()
        },
    );
    click(&mut rt, "settings-tab-colors");
    assert!(rt.find("theme-oled").is_some(), "dark shows the OLED switch");
    click(&mut rt, "theme-oled");
    assert!(rt.state.settings.oled);
    click(&mut rt, "settings-tab-interface");
    click(&mut rt, "theme-light");
    assert_eq!(rt.state.settings.theme, settings::Theme::Light);
    click(&mut rt, "settings-tab-colors");
    rt.invalidate();
    rt.frame(0.016);
    assert!(
        rt.find("theme-oled").is_none(),
        "a light theme hides the OLED switch"
    );
    click(&mut rt, "settings-tab-interface");
    click(&mut rt, "theme-dark");
    click(&mut rt, "settings-tab-colors");
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("theme-oled").is_some());
    assert!(rt.state.settings.oled, "the saved choice comes back");
}

#[test]
fn the_download_panel_shows_the_url_and_explains_a_missing_ytdlp() {
    let mut rt = demo_rt();
    rt.state.side_tab = SideTab::Songs;
    rt.state.ytdlp.finding = true;
    rt.frame(0.0);
    click(&mut rt, "ytdlp-open");
    assert!(rt.state.ytdlp.open);
    assert!(rt.find("ytdlp-url").is_some());
    assert!(
        rt.find("ytdlp-settings").is_some(),
        "the dialog links to the YT-DLP settings"
    );
    assert!(
        rt.find("ytdlp-show-folder").is_some(),
        "and opens the download folder"
    );
    assert!(rt.state.ytdlp.exe.is_none());
    handle_key(&mut rt.state, &Key::Escape, &rune::Mods::default());
    rt.invalidate();
    rt.frame(0.016);
    assert!(!rt.state.ytdlp.open, "Escape closes the dialog");
    // The link next to the folder closes the dialog on the YT-DLP tab.
    click(&mut rt, "ytdlp-open");
    click(&mut rt, "ytdlp-settings");
    assert!(!rt.state.ytdlp.open);
    assert!(rt.state.show_settings);
    assert_eq!(rt.state.settings_tab, SettingsTab::Ytdlp);
}

#[test]
fn a_missing_ytdlp_offers_the_portable_install_and_the_repo() {
    let mut rt = demo_rt();
    rt.state.ytdlp.finding = true; // never run the real check
    rt.frame(0.0);
    press(
        &mut rt,
        "k",
        rune::Mods {
            ctrl: true,
            ..Default::default()
        },
    );
    click(&mut rt, "settings-tab-ytdlp");
    // The tab's own check is held off, so no thread ever runs.
    assert!(rt.state.ytdlp.finding);
    rt.state.ytdlp.finding = false;
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("ytdlp-install").is_some(), "the installer is offered");
    assert!(rt.find("ytdlp-repo").is_some(), "the repository is linked");
    rt.state.ytdlp.installing = true;
    rt.state.ytdlp.install_pct = 0.5;
    rt.state.ytdlp.install_note = "Descargando yt-dlp… 50%".into();
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("ytdlp-install").is_none(), "no second install");
    assert!(rt.find("ytdlp-install-note").is_some(), "progress is shown");
    // A found yt-dlp hides the installer and its download-it-yourself alternative.
    rt.state.ytdlp.installing = false;
    rt.state.ytdlp.exe = Some(PathBuf::from("yt-dlp"));
    rt.state.ytdlp.version = Some("2026.01.01".into());
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("ytdlp-install").is_none());
    assert!(rt.find("ytdlp-repo").is_none());
}

#[test]
fn an_invalid_url_is_rejected_before_running_ytdlp() {
    let mut rt = demo_rt();
    rt.state.ytdlp.open = true;
    rt.state.ytdlp.exe = Some(PathBuf::from("yt-dlp"));
    rt.state.ytdlp.version = Some("2026.01.01".into());
    rt.state.ytdlp.url = rune::TextEdit::new("no es una url");
    rt.frame(0.0);
    click(&mut rt, "ytdlp-start");
    assert!(
        rt.state
            .ytdlp
            .error
            .as_deref()
            .is_some_and(|e| e.contains("http")),
        "the error names the accepted schemes: {:?}",
        rt.state.ytdlp.error
    );
    assert!(!rt.state.ytdlp.busy, "nothing was started");
    assert!(rt.state.ytdlp.done.is_none());
}

#[test]
fn the_panel_stores_the_video_choice_and_disables_it_without_ffmpeg() {
    let mut rt = demo_rt();
    rt.state.ytdlp.open = true;
    rt.state.ytdlp.exe = Some(PathBuf::from("yt-dlp"));
    rt.state.ytdlp.version = Some("2026.01.01".into());
    rt.state.ytdlp.ffmpeg = Some(PathBuf::from("ffmpeg"));
    rt.state.ytdlp.ffmpeg_version = Some("7.1.1".into());
    rt.state.ytdlp.url = rune::TextEdit::new("https://example.com/song");
    rt.frame(0.0);
    click(&mut rt, "ytdlp-panel-video");
    assert!(rt.state.settings.download_video, "the chip stores the choice");
    click(&mut rt, "ytdlp-panel-audio");
    assert!(!rt.state.settings.download_video);
    // Without ffmpeg the video chip is disabled and cannot turn the mode on.
    rt.state.ytdlp.ffmpeg = None;
    rt.state.ytdlp.ffmpeg_version = None;
    rt.invalidate();
    rt.frame(0.016);
    assert!(rt.find("ytdlp-no-ffmpeg-panel").is_none());
    click(&mut rt, "ytdlp-panel-video");
    assert!(!rt.state.settings.download_video, "disabled without ffmpeg");
    assert!(
        rt.find("ytdlp-no-ffmpeg-panel").is_none(),
        "the warning only shows with video selected"
    );
}

#[test]
fn video_without_ffmpeg_disables_the_download_button() {
    let mut rt = demo_rt();
    rt.state.ytdlp.open = true;
    rt.state.ytdlp.exe = Some(PathBuf::from("yt-dlp"));
    rt.state.ytdlp.version = Some("2026.01.01".into());
    rt.state.settings.download_video = true;
    rt.state.ytdlp.url = rune::TextEdit::new("https://example.com/song");
    rt.frame(0.0);
    assert!(rt.find("ytdlp-no-ffmpeg-panel").is_some());
    let (x, y) = rt.find("ytdlp-start").expect("the button is drawn");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
    assert!(!rt.state.ytdlp.busy, "a disabled button starts nothing");
    assert!(rt.state.ytdlp.error.is_none());
}

#[test]
fn a_missing_ytdlp_disables_the_download_button() {
    let mut rt = demo_rt();
    rt.state.ytdlp.open = true;
    rt.state.ytdlp.finding = true;
    rt.frame(0.0);
    let (x, y) = rt.find("ytdlp-start").expect("the button is drawn");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.016);
    assert!(!rt.state.ytdlp.busy, "a disabled button starts nothing");
    assert!(rt.state.ytdlp.error.is_none());
}