use super::*;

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
