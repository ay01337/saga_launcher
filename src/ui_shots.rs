//! Headless UI checks: renders the real app off-screen with simulated input, so layout and
//! hover behaviour can be inspected and guarded without a window or the user's mouse.
//!
//! `SAGA_HOME=<scratch> SAGA_SHOT_DIR=<folder> [SAGA_TEST_IMPORT=<mods folder>]
//!  cargo test ui_shots -- --ignored --nocapture --test-threads=1`
//!
//! The instances in SAGA_HOME are replaced by a fixed set of fixtures on every run.

use crate::app::{App, Dialog, InstTab, ToastKind, View};
use crate::jobs::NeededDeps;
use egui::{Pos2, pos2, vec2};
use egui_kittest::Harness;
use std::path::PathBuf;

fn shot_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var("SAGA_SHOT_DIR").expect("set SAGA_SHOT_DIR"));
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Fresh fixture instances: a normal one with mods and one with a very long name.
fn fixtures() {
    assert!(std::env::var_os("SAGA_HOME").is_some(), "set SAGA_HOME to a scratch folder");
    let dir = crate::paths::instances_dir();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let mut a = crate::instance::create("Survival Plus", "1.22.7", 0).unwrap();
    let mut b = crate::instance::create("Long Winter Hardcore Expedition With Friends", "1.22.7", 2).unwrap();
    // Optional: a stand-in game screenshot (Home backdrop) and a badge picture.
    if let Ok(shot) = std::env::var("SAGA_TEST_SCREENSHOT") {
        let dir = a.data_dir().join("Screenshots");
        let _ = std::fs::create_dir_all(&dir);
        let dest = dir.join("2026-12-17_12-00-00.png");
        std::fs::copy(shot, &dest).unwrap();
        a.last_played = crate::util::now_unix() - 60;
        a.playtime_secs = 1560;
        a.last_screenshot = dest.display().to_string();
        a.save().unwrap();
    }
    if let Ok(pic) = std::env::var("SAGA_TEST_ICON") {
        crate::instance::set_icon(&mut b, std::path::Path::new(&pic)).unwrap();
    }
    if let Ok(src) = std::env::var("SAGA_TEST_IMPORT") {
        for e in std::fs::read_dir(src).unwrap().flatten() {
            let _ = std::fs::copy(e.path(), a.mods_dir().join(e.file_name()));
        }
    }
}

fn harness<'a>(size: egui::Vec2) -> Harness<'a, App> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(std::env::var("SAGA_PPP").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0))
        .wgpu()
        .build_eframe(|cc| App::new(cc))
}

/// Steps for a while (animations, background jobs) in real time.
fn settle(h: &mut Harness<'_, App>, secs: f32) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f32(secs);
    while std::time::Instant::now() < end {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

fn save(h: &mut Harness<'_, App>, name: &str) {
    let img = h.render().expect("render");
    img.save(shot_dir().join(format!("{name}.png"))).unwrap();
    let clashes = id_clashes(h);
    assert!(clashes.is_empty(), "{name}: egui reports widget ID clashes: {clashes:?}");
}

/// egui (debug builds) paints "First/Second/Double use of … ID" over widgets that share an
/// id. Those clashes are what make hover and click state jump between two widgets, i.e.
/// flicker, so every screenshot fails on them.
fn id_clashes(h: &Harness<'_, App>) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .filter(|t| t.contains(" use of ") && t.contains(" ID "))
        .collect()
}

fn click(h: &mut Harness<'_, App>, p: Pos2) {
    h.hover_at(p);
    h.step();
    let modifiers = egui::Modifiers::default();
    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers });
    h.step();
    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers });
    settle(h, 0.4);
}

fn hover(h: &mut Harness<'_, App>, p: Pos2) {
    h.hover_at(p);
    settle(h, 0.35);
}

fn deps_dialog(h: &mut Harness<'_, App>) {
    let id = h.state().instances[0].id.clone();
    h.state_mut().dialog = Some(Dialog::ConfirmDependencies {
        instance: id,
        needs: vec![NeededDeps {
            owner: "Expanded Foods: Core".into(),
            version: "2.0.2".into(),
            file: "x.zip".into(),
            deps: vec![("carryonlib".into(), "1.0.0".into()), ("vsimgui".into(), "".into())],
        }],
        never: false,
    });
}

fn tour(h: &mut Harness<'_, App>, prefix: &str) {
    let first = h.state().instances.iter().find(|i| i.name == "Survival Plus").map(|i| i.id.clone()).unwrap();
    for (name, v) in [
        ("home", View::Home),
        ("library", View::Library),
        ("browse", View::Browse),
        ("versions", View::Versions),
        ("settings", View::Settings),
    ] {
        h.state_mut().view = v;
        settle(h, 1.2);
        save(h, &format!("{prefix}{name}"));
    }
    h.state_mut().rescan(&first);
    for (name, tab) in [("mods", InstTab::Mods), ("worlds", InstTab::Worlds), ("logs", InstTab::Logs), ("isettings", InstTab::Settings)] {
        h.state_mut().view = View::Instance(first.clone());
        h.state_mut().inst_tab = tab;
        settle(h, 1.0);
        save(h, &format!("{prefix}instance-{name}"));
    }
    h.state_mut().inst_tab = InstTab::Mods;
    h.state_mut().view = View::Mod("carryon".into());
    settle(h, 3.0);
    save(h, &format!("{prefix}mod"));
}

#[test]
#[ignore]
fn ui_shots() {
    fixtures();
    let mut h = harness(vec2(1280.0, 800.0));
    settle(&mut h, 4.0); // catalog, thumbnails, mod scan
    tour(&mut h, "");

    // Browse filter dropdowns, open.
    h.state_mut().view = View::Browse;
    settle(&mut h, 0.8);
    click(&mut h, pos2(1148.0, 386.0));
    save(&mut h, "browse-categories");
    click(&mut h, pos2(640.0, 40.0));
    click(&mut h, pos2(1148.0, 206.0));
    save(&mut h, "browse-sort");
    click(&mut h, pos2(640.0, 40.0));
    // Clicking an author's name: Browse narrowed to their mods.
    click(&mut h, pos2(610.0, 277.0));
    save(&mut h, "browse-author");
    h.state_mut().browse_author = None;

    // A newer launcher release: the button in the title bar.
    h.state_mut().view = View::Home;
    h.state_mut().launcher_update = Some(crate::jobs::LauncherRelease { version: "0.2.0".into(), url: String::new() });
    hover(&mut h, pos2(400.0, 300.0));
    save(&mut h, "update-available");
    hover(&mut h, pos2(750.0, 16.0));
    save(&mut h, "update-available-hover");
    h.state_mut().launcher_update = None;

    // The instance's mods sorted by last update, and the "needed by" tooltip.
    let first = h.state().instances.iter().find(|i| i.name == "Survival Plus").map(|i| i.id.clone()).unwrap();
    h.state_mut().view = View::Instance(first.clone());
    h.state_mut().inst_tab = InstTab::Mods;
    h.state_mut().rescan(&first);
    h.state_mut().cfg.mod_sort = crate::config::ModSort::Updated;
    settle(&mut h, 1.0);
    save(&mut h, "instance-mods-updated");
    h.state_mut().cfg.mod_sort = crate::config::ModSort::Name;
    hover(&mut h, pos2(590.0, 422.0));
    settle(&mut h, 1.2);
    save(&mut h, "instance-mods-neededby");
    h.remove_cursor();

    // Holding the long-slide knob of the first sidebar instance, part way along.
    h.state_mut().view = View::Home;
    settle(&mut h, 0.3);
    for (x, name) in [(34.0, "swipe-hold"), (110.0, "swipe-mid")] {
        let start = pos2(34.0, 352.0);
        h.hover_at(start);
        h.step();
        let modifiers = egui::Modifiers::default();
        h.event(egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers });
        h.step();
        for i in 1..=8 {
            h.hover_at(pos2(34.0 + (x - 34.0) * i as f32 / 8.0, 352.0));
            h.step();
        }
        settle(&mut h, 0.4);
        save(&mut h, name);
        h.event(egui::Event::PointerButton { pos: pos2(40.0, 352.0), button: egui::PointerButton::Primary, pressed: false, modifiers });
        h.hover_at(pos2(600.0, 600.0));
        settle(&mut h, 0.5);
    }
    if std::env::var_os("SAGA_SHOT_QUICK").is_some() {
        return;
    }

    // Toasts: one line, two lines.
    h.state_mut().view = View::Home;
    h.state_mut().toast(ToastKind::Success, "All mods are up to date", "");
    h.state_mut().toast(ToastKind::Info, "Startup cancelled", "Vintage Story 1.22.7 won't be started.");
    // The test clock runs fast: keep them on screen for the shot.
    for t in &mut h.state_mut().toasts {
        t.ttl = 1e9;
    }
    settle(&mut h, 0.6);
    save(&mut h, "toasts");
    h.state_mut().toasts.clear();

    // Dialogs.
    deps_dialog(&mut h);
    settle(&mut h, 0.5);
    save(&mut h, "dialog-deps");
    h.state_mut().dialog = None;
    h.state_mut().open_create_dialog();
    settle(&mut h, 0.5);
    save(&mut h, "dialog-create");
    h.state_mut().dialog = None;

    // Sidebar hover states.
    h.state_mut().view = View::Home;
    settle(&mut h, 0.3);
    hover(&mut h, pos2(120.0, 352.0));
    save(&mut h, "hover-instance");
    hover(&mut h, pos2(120.0, 390.0));
    settle(&mut h, 1.5);
    save(&mut h, "hover-instance-long");
    h.remove_cursor();

    // Compact mode.
    h.state_mut().cfg.compact = true;
    crate::theme::set_compact(true);
    tour(&mut h, "compact-");
    crate::theme::set_compact(false);
    h.state_mut().cfg.compact = false;

    // Smallest window size.
    drop(h);
    let mut h = harness(vec2(960.0, 620.0));
    settle(&mut h, 3.0);
    tour(&mut h, "small-");
}

/// Renders frames with the pointer resting (and wiggling slightly) on `p`, returning the
/// pixel colour next to it each frame.
fn pixel_trace(h: &mut Harness<'_, App>, p: Pos2, frames: usize) -> Vec<[u8; 4]> {
    h.set_render_cursor(false);
    let mut out = vec![];
    for i in 0..frames {
        h.hover_at(p + vec2((i % 3) as f32, (i % 2) as f32));
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(16));
        let img = h.render().expect("render");
        let ppp = h.ctx.pixels_per_point();
        out.push(img.get_pixel(((p.x - 12.0) * ppp) as u32, ((p.y + 6.0) * ppp) as u32).0);
    }
    out
}

/// Hover states must settle and stay put while the pointer rests on a control.
#[test]
#[ignore]
fn ui_hover_is_stable() {
    fixtures();
    let mut h = harness(vec2(1280.0, 800.0));
    settle(&mut h, 1.0);
    deps_dialog(&mut h);
    settle(&mut h, 0.6);
    let at: Vec<(f32, f32)> = std::env::var("SAGA_HOVER_AT")
        .unwrap_or_else(|_| "700,472;800,472".into())
        .split(';')
        .filter_map(|s| s.split_once(',').map(|(x, y)| (x.trim().parse().unwrap(), y.trim().parse().unwrap())))
        .collect();
    for (x, y) in at {
        let trace = pixel_trace(&mut h, pos2(x, y), 40);
        let distinct: std::collections::HashSet<_> = trace[20..].iter().collect();
        assert_eq!(distinct.len(), 1, "hover at ({x},{y}) keeps changing: {trace:?}");
    }
}
