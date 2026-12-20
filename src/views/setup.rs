//! first-start setup. shown once, everything can be changed later in settings.

use super::instance::{row, version_combo};
use crate::app::{Action, App};
use crate::config::LaunchStyle;
use crate::game::Install;
use crate::instance::{RegularData, WorldsMode};
use crate::theme::{self, *};
use crate::widgets::*;
use crate::{paths, util};
use egui::{Align2, Rect, Response, Sense, Stroke, Ui, vec2};
use std::path::PathBuf;

const STEPS: usize = 4;

const PREVIEW_H: f32 = 104.0;

pub struct Setup {
    pub step: usize,
    pub import: bool,
    pub worlds: WorldsMode,
    pub name: String,
    pub version: String,
    pub use_installs: bool,
    pub close_to_tray: bool,
    pub launch_style: LaunchStyle,
    pub compact: bool,
    pub ask_deps: bool,
    pub check_updates: bool,
    /// data folder can still change (nothing stored yet)
    pub can_move: bool,
    /// custom data folder, none = default
    pub data_dir: Option<PathBuf>,
    had_instances: bool,
}

/// data folder in use if it's a custom one
fn current_custom_root() -> Option<PathBuf> {
    let root = paths::root().clone();
    (paths::default_root_dir().as_ref() != Some(&root)).then_some(root)
}

impl Setup {
    pub fn new(app: &App) -> Self {
        let c = &app.cfg;
        let mut s = Setup {
            step: 0,
            import: false,
            worlds: WorldsMode::Copy,
            name: "Vintage Story".into(),
            version: String::new(),
            use_installs: true,
            close_to_tray: c.close_to_tray,
            launch_style: c.launch_style,
            compact: c.compact,
            ask_deps: c.ask_dependencies,
            check_updates: c.check_updates,
            can_move: !paths::root_from_env() && app.instances.is_empty() && crate::game::scan_managed().is_empty(),
            data_dir: if paths::root_from_env() { None } else { current_custom_root() },
            had_instances: !app.instances.is_empty(),
        };
        if app.regular_checked {
            s.found(app.regular.as_ref(), &app.found_installs);
        }
        s
    }

    /// regular install search is done, suggest importing it
    pub fn found(&mut self, data: Option<&RegularData>, installs: &[Install]) {
        self.import = !self.had_instances && data.is_some_and(|d| d.mods > 0 || d.worlds > 0);
        if self.version.is_empty() {
            if let Some(i) = installs.first() {
                self.version = i.version.clone();
            }
        }
    }
}

enum Outcome {
    Stay,
    Finish,
    Skip,
    /// use another data folder, then restart
    MoveData(Option<PathBuf>),
}

impl App {
    pub fn ui_setup(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.setup.take() else { return };
        let mut outcome = Outcome::Stay;
        let frame = egui::Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, BORDER_HI))
            .corner_radius(0)
            .inner_margin(28)
            .shadow(egui::Shadow { offset: [0, 16], blur: 48, spread: 0, color: egui::Color32::from_black_alpha(140) });
        let modal = egui::Modal::new(egui::Id::unique("first-start-setup")).frame(frame).backdrop_color(egui::Color32::from_black_alpha(200));
        modal.show(ctx, |ui| {
            ui.set_width(580.0);
            step_header(ui, s.step);
            ui.add_space(16.0);
            match s.step {
                0 => self.setup_welcome(ui, &mut s),
                1 => self.setup_import(ui, &mut s),
                2 => setup_behaviour(ui, &mut s),
                _ => setup_downloads(ui, &mut s),
            }
            ui.add_space(20.0);
            dialog_buttons(ui, |ui| {
                let last = s.step + 1 == STEPS;
                let ok = !(s.step == 1 && s.import && self.regular.is_some() && s.version.is_empty());
                let label = if last { "Finish" } else { "Next" };
                let ic = if last { icon::CHECK } else { icon::CHEVRON_RIGHT };
                if Btn::primary(label).icon(ic).height(38.0).min_width(110.0).enabled(ok).show(ui).clicked() {
                    if s.step == 0 && s.can_move && s.data_dir != current_custom_root() {
                        outcome = Outcome::MoveData(s.data_dir.clone());
                    } else if last {
                        outcome = Outcome::Finish;
                    } else {
                        s.step += 1;
                    }
                }
                if s.step > 0 {
                    if Btn::ghost("Back").height(38.0).show(ui).clicked() {
                        s.step -= 1;
                    }
                } else if Btn::ghost("Skip setup").height(38.0).show(ui).on_hover_text("Keep the default settings").clicked() {
                    outcome = Outcome::Skip;
                }
            });
        });
        match outcome {
            Outcome::Stay => self.setup = Some(s),
            Outcome::Finish => self.finish_setup(s),
            Outcome::Skip => {
                self.cfg.setup_done = true;
                self.cfg.save();
                self.sync_shortcut();
            }
            Outcome::MoveData(dir) => match paths::set_custom_root(dir.as_deref()) {
                Ok(()) => {
                    crate::log::info(match &dir {
                        Some(d) => format!("Saga Launcher will keep its files in {}; restarting", d.display()),
                        None => "Saga Launcher will keep its files in the default folder; restarting".into(),
                    });
                    restart();
                }
                Err(e) => {
                    self.actions.push(Action::Toast(crate::app::ToastKind::Error, "Couldn't use that folder".into(), e));
                    self.setup = Some(s);
                }
            },
        }
    }

    fn finish_setup(&mut self, s: Setup) {
        self.cfg.close_to_tray = s.close_to_tray;
        self.cfg.launch_style = s.launch_style;
        self.cfg.compact = s.compact;
        theme::set_compact(s.compact);
        self.cfg.ask_dependencies = s.ask_deps;
        self.cfg.check_updates = s.check_updates;
        if s.use_installs {
            for found in &self.found_installs {
                if !self.installs.iter().any(|i| i.path == found.path) && !self.cfg.external_installs.iter().any(|i| i.path == found.path) {
                    self.cfg.external_installs.push(found.clone());
                }
            }
            self.refresh_installs();
        }
        self.cfg.setup_done = true;
        self.cfg.save();
        self.sync_shortcut();
        if s.import && self.regular.is_some() {
            self.actions.push(Action::ImportRegular { name: s.name, version: s.version, worlds: s.worlds });
        }
        crate::log::info("First-start setup finished");
    }

    fn setup_welcome(&mut self, ui: &mut Ui, s: &mut Setup) {
        let brand = theme::brand(ui.ctx());
        ui.vertical_centered(|ui| {
            let size = brand.logo.resolution_vec2();
            let h = 64.0;
            ui.add(egui::Image::new((brand.logo.id(), vec2(size.x * h / size.y, h))));
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Welcome to Saga Launcher").font(bold(22.0)).color(TEXT));
            ui.add_space(2.0);
            ui.label(dim("A few quick questions to set things up. You can change all of it later in Settings."));
        });
        if !s.can_move {
            return;
        }
        ui.add_space(18.0);
        let default = paths::default_root_dir().unwrap_or_else(|| paths::root().clone());
        let shown = s.data_dir.clone().unwrap_or(default);
        row(ui, "Where Saga keeps its files", "Instances, game versions and mods go here, so it can get big.", |ui| {
            if let Some(i) = segmented(ui, &["Default", "Custom folder"], s.data_dir.is_some() as usize) {
                if i == 0 {
                    s.data_dir = None;
                } else if let Some(dir) = rfd::FileDialog::new().set_title("Choose where Saga keeps its files").pick_folder() {
                    s.data_dir = Some(if dir.ends_with("Saga Launcher") { dir } else { dir.join("Saga Launcher") });
                }
            }
        });
        ui.label(faint(shown.display().to_string()));
        if s.data_dir != current_custom_root() {
            ui.label(faint("Saga restarts once to use the new folder."));
        }
    }

    fn setup_import(&mut self, ui: &mut Ui, s: &mut Setup) {
        title(ui, "Your Vintage Story", "Bring over what you already have.");
        ui.add_space(10.0);
        if !self.regular_checked {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(dim("Looking for Vintage Story on this PC…"));
            });
            return;
        }
        match self.regular.clone() {
            Some(r) => {
                let size = if r.worlds_bytes > 0 { format!(" ({})", util::fmt_bytes(r.worlds_bytes)) } else { String::new() };
                let help = format!(
                    "Found {} mod{} and {} world{}{size}.",
                    r.mods,
                    if r.mods == 1 { "" } else { "s" },
                    r.worlds,
                    if r.worlds == 1 { "" } else { "s" },
                );
                row(ui, "Import it as an instance", &help, |ui| {
                    toggle(ui, &mut s.import);
                });
                if s.import {
                    row(ui, "Instance name", "", |ui| {
                        ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(220.0).margin(vec2(10.0, 6.0)).font(regular(14.0)));
                    });
                    let mut choices: Vec<(String, bool)> = self.found_installs.iter().map(|i| (i.version.clone(), true)).collect();
                    for c in self.version_choices() {
                        if !choices.iter().any(|(v, _)| *v == c.0) {
                            choices.push(c);
                        }
                    }
                    row(ui, "Game version", "The version your mods were made for.", |ui| {
                        version_combo(ui, "setup-version", &mut s.version, &choices);
                    });
                    if r.worlds > 0 {
                        let help = match s.worlds {
                            WorldsMode::Copy => "Your regular install keeps its worlds too.".to_string(),
                            WorldsMode::Move => "Faster, but your regular install won't have these worlds anymore.".to_string(),
                            WorldsMode::Skip => "The instance starts without worlds.".to_string(),
                        };
                        row(ui, "Worlds", &help, |ui| {
                            let modes = [WorldsMode::Copy, WorldsMode::Move, WorldsMode::Skip];
                            let cur = modes.iter().position(|m| *m == s.worlds).unwrap_or(0);
                            if let Some(i) = segmented(ui, &["Copy", "Move", "Skip"], cur) {
                                s.worlds = modes[i];
                            }
                        });
                    }
                }
            }
            None => {
                row(ui, "No Vintage Story data found", "You can start fresh: create an instance and Saga downloads the game for you.", |_| {});
            }
        }
        let new_installs: Vec<&Install> = self.found_installs.iter().filter(|f| !self.installs.iter().any(|i| i.path == f.path)).collect();
        if !new_installs.is_empty() {
            let list = new_installs.iter().map(|i| i.version.as_str()).collect::<Vec<_>>().join(", ");
            row(ui, "Use installed game versions", &format!("Found Vintage Story {list}, so it won't be downloaded again."), |ui| {
                toggle(ui, &mut s.use_installs);
            });
        }
    }
}

fn setup_behaviour(ui: &mut Ui, s: &mut Setup) {
    title(ui, "How Saga behaves", "");
    ui.add_space(10.0);
    row(ui, "Close button", "What the X in the top right does.", |ui| {
        if let Some(i) = segmented(ui, &["Fully close", "Hide in tray"], s.close_to_tray as usize) {
            s.close_to_tray = i == 1;
        }
    });
    groove_h(ui.painter(), ui.available_rect_before_wrap().x_range(), ui.cursor().top());
    ui.add_space(10.0);
    ui.label(egui::RichText::new("Quick launch").font(semibold(15.0)).color(TEXT));
    ui.label(dim("How instances in the sidebar start the game."));
    ui.add_space(8.0);
    launch_style_picker(ui, &mut s.launch_style, true);
}

fn setup_downloads(ui: &mut Ui, s: &mut Setup) {
    title(ui, "Look and downloads", "");
    ui.add_space(10.0);
    ui.label(egui::RichText::new("Layout").font(semibold(15.0)).color(TEXT));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let w = (ui.available_width() - 12.0) / 2.0;
        if layout_preview(ui, w, false, !s.compact).clicked() {
            s.compact = false;
        }
        if layout_preview(ui, w, true, s.compact).clicked() {
            s.compact = true;
        }
    });
    ui.add_space(12.0);
    row(ui, "When a mod needs other mods", "Many mods need a library or another mod to work.", |ui| {
        if let Some(i) = segmented(ui, &["Ask first", "Download them"], (!s.ask_deps) as usize) {
            s.ask_deps = i == 0;
        }
    });
    row(ui, "Check for updates", "Look for a new Saga Launcher version on GitHub when it starts.", |ui| {
        toggle(ui, &mut s.check_updates);
    });
    if cfg!(windows) {
        groove_h(ui.painter(), ui.available_rect_before_wrap().x_range(), ui.cursor().top());
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(icon::INFO.to_string()).font(icons(15.0)).color(TEXT_DIM));
            ui.label(dim("Saga adds itself to the Start menu, so you can find it in Windows search."));
        });
    }
}

fn title(ui: &mut Ui, text: &str, sub: &str) {
    ui.label(egui::RichText::new(text).font(bold(20.0)).color(TEXT));
    if !sub.is_empty() {
        ui.label(dim(sub));
    }
}

/// "step 2 of 4" with a bar per step
fn step_header(ui: &mut Ui, step: usize) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
    let label = format!("Step {} of {STEPS}", step + 1);
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, semibold(12.5), TEXT_FAINT);
    let bar_w = 34.0;
    let gap = 6.0;
    for i in 0..STEPS {
        let x = rect.right() - (STEPS - i) as f32 * (bar_w + gap) + gap;
        let r = Rect::from_min_size(egui::pos2(x, rect.center().y - 2.0), vec2(bar_w, 4.0));
        let c = if i <= step { theme::accent() } else { BORDER_HI };
        ui.painter().rect_filled(r, 0, c);
    }
}

/// small clickable picture of normal or compact layout
fn layout_preview(ui: &mut Ui, w: f32, compact: bool, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 112.0), Sense::click());
    let t = hover_t(ui, &resp, selected);
    let p = ui.painter();
    raised(p, rect, mix(SURFACE_HI, RAISED_HI, t * 0.5), mix(SURFACE, RAISED, t * 0.5), 0.5, 1.0);
    let pic = Rect::from_min_max(rect.min + vec2(12.0, 12.0), egui::pos2(rect.right() - 12.0, rect.bottom() - 34.0));
    p.rect_filled(pic, 0, BG);
    let side = Rect::from_min_max(pic.min, egui::pos2(pic.left() + pic.width() * 0.28, pic.bottom()));
    p.rect_filled(side, 0, SIDEBAR);
    let (row_h, gap) = if compact { (8.0, 4.0) } else { (12.0, 7.0) };
    let mut y = pic.top() + 8.0;
    let mut i = 0;
    while y + row_h <= pic.bottom() - 6.0 {
        let nav = Rect::from_min_size(egui::pos2(side.left() + 6.0, y), vec2(side.width() - 12.0, row_h));
        p.rect_filled(nav, 0, if i == 0 { theme::accent_soft() } else { theme::alpha(TEXT_FAINT, 0.25) });
        let card = Rect::from_min_size(egui::pos2(side.right() + 8.0, y), vec2(pic.right() - side.right() - 16.0, row_h));
        p.rect_filled(card, 0, theme::alpha(TEXT_FAINT, 0.18));
        y += row_h + gap;
        i += 1;
    }
    let label = if compact { "Compact" } else { "Normal" };
    p.text(egui::pos2(rect.left() + 14.0, rect.bottom() - 17.0), Align2::LEFT_CENTER, label, semibold(14.0), TEXT);
    if selected {
        p.text(egui::pos2(rect.right() - 14.0, rect.bottom() - 17.0), Align2::RIGHT_CENTER, icon::CHECK, icons(14.0), theme::accent());
        p.rect_stroke(rect, 0, Stroke::new(2.0, theme::accent()), egui::StrokeKind::Inside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// starts a new launcher and quits this one
fn restart() -> ! {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    std::process::exit(0)
}

/// three animated cards to pick the quick launch style. true when changed.
/// always = keep animating, else only the hovered card moves.
pub fn launch_style_picker(ui: &mut Ui, style: &mut LaunchStyle, always: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let w = ((ui.available_width() - 20.0) / 3.0).floor();
        for (st, name) in [(LaunchStyle::SingleClick, "Single click"), (LaunchStyle::SmallSlide, "Small slide"), (LaunchStyle::LongSlide, "Long slide")] {
            if launch_preview(ui, w, st, name, *style == st, always).clicked() && *style != st {
                *style = st;
                changed = true;
            }
        }
    });
    ui.add_space(4.0);
    ui.label(faint(match *style {
        LaunchStyle::SingleClick => "A play button shows up when you hover an instance.",
        LaunchStyle::SmallSlide => "Slide the small knob to the right, so you can't start a game by accident.",
        LaunchStyle::LongSlide => "Hold the icon and slide it across the whole row. Safest against misclicks.",
    }));
    changed
}

/// one card: a looping mini sidebar row showing how the style starts a game
fn launch_preview(ui: &mut Ui, w: f32, style: LaunchStyle, name: &str, selected: bool, always: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, PREVIEW_H), Sense::click());
    let t = hover_t(ui, &resp, selected);
    let animate = always || resp.hovered();
    // still frame mid-action when not animating
    let now = if animate { ui.input(|i| i.time) } else { 0.6 * 3.2 };
    if animate {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    let p = ui.painter().clone();
    raised(&p, rect, mix(SURFACE_HI, RAISED_HI, t * 0.5), mix(SURFACE, RAISED, t * 0.5), 0.5, 1.0);

    // picture area with one sidebar row in the middle
    let pic = Rect::from_min_max(rect.min + vec2(10.0, 10.0), egui::pos2(rect.right() - 10.0, rect.bottom() - 30.0));
    p.rect_filled(pic, 0, SIDEBAR);
    let row_h = 30.0;
    let row = Rect::from_center_size(pic.center(), vec2(pic.width() - 12.0, row_h));
    let av = Rect::from_min_size(egui::pos2(row.left() + 5.0, row.top() + 4.0), vec2(22.0, 22.0));
    let (top, bot) = theme::AVATARS[0];

    // 3.2 s loop: 0-.2 rest, .2-.35 hover, .35-.75 action, .75-1 started
    let ph = ((now % 3.2) / 3.2) as f32;
    let ease = |a: f32, b: f32| {
        let x = ((ph - a) / (b - a)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let hovered = ph > 0.2;
    let started = ph > 0.75;
    let glow = if started { 1.0 - ((ph - 0.75) / 0.25) } else { 0.0 };
    if hovered {
        p.rect_filled(row, 0, theme::alpha(HOVER_WASH, 1.0));
    }
    let text_x = av.right() + 7.0;
    let mut name_right = row.right() - 4.0;
    let cursor;
    let dark = egui::Color32::from_rgb(0x06, 0x04, 0x02);

    let gradient = |p: &egui::Painter, l: f32, r: f32, y0: f32, y1: f32, from: egui::Color32| {
        if r - l < 1.0 {
            return;
        }
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(egui::pos2(l, y0), from);
        mesh.colored_vertex(egui::pos2(r, y0), dark);
        mesh.colored_vertex(egui::pos2(l, y1), from);
        mesh.colored_vertex(egui::pos2(r, y1), dark);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 2, 3);
        p.add(mesh);
    };

    match style {
        LaunchStyle::SingleClick => {
            raised(&p, av, top, bot, 0.0, 1.0);
            p.text(av.center(), Align2::CENTER_CENTER, "SP", egui::FontId::proportional(9.5), TEXT);
            let br = Rect::from_center_size(egui::pos2(row.right() - 15.0, row.center().y), vec2(20.0, 20.0));
            if hovered {
                name_right = br.left() - 4.0;
                let press = ph > 0.55 && ph < 0.62;
                let (ft, fb) = theme::accent_fill();
                let lit = egui::Color32::from_rgb(0xff, 0xf0, 0xc8);
                let k = if press { 0.0 } else { 0.08 };
                raised(&p, br, mix(ft, lit, k), mix(fb, lit, k), if press { 0.0 } else { 0.2 }, 1.0);
                super::home::paint_play(ui, br.shrink(2.0), 1.0);
            }
            let from = egui::pos2(row.right() - 40.0, pic.bottom() - 17.0);
            let to = br.center() + vec2(2.0, 3.0);
            let m = ease(0.2, 0.5);
            cursor = from + (to - from) * m;
        }
        LaunchStyle::SmallSlide => {
            raised(&p, av, top, bot, 0.0, 1.0);
            p.text(av.center(), Align2::CENTER_CENTER, "SP", egui::FontId::proportional(9.5), TEXT);
            let track = Rect::from_min_max(egui::pos2(row.right() - 42.0, row.top() + 4.0), egui::pos2(row.right() - 4.0, row.bottom() - 4.0));
            name_right = track.left() - 4.0;
            sunken(&p, track, SUNKEN);
            let inset = 2.5;
            let kh = track.height() - inset * 2.0;
            let kw = (kh * 0.72).round();
            let max_off = track.width() - inset * 2.0 - kw;
            let off = if started { max_off } else { max_off * ease(0.35, 0.72) };
            let knob = Rect::from_min_size(egui::pos2(track.left() + inset + off, track.top() + inset), vec2(kw, kh));
            gradient(&p, track.left() + 4.0, knob.center().x, track.top() + inset, track.bottom() - inset, SUNKEN);
            raised(&p, knob, top, bot, 0.0, 1.0);
            super::home::paint_play(ui, knob, 1.0);
            let from = egui::pos2(row.right() - 50.0, pic.bottom() - 17.0);
            let grab = knob.center() + vec2(2.0, 3.0);
            cursor = if ph < 0.35 { from + (grab - from) * ease(0.15, 0.33) } else { grab };
        }
        LaunchStyle::LongSlide => {
            let max_off = row.right() - 4.0 - av.width() - av.left();
            let held = ph > 0.33;
            let off = if started { max_off } else { max_off * ease(0.38, 0.72) };
            let knob = av.translate(vec2(off, 0.0));
            if held {
                p.rect_filled(row, 0, egui::Color32::from_rgb(0x17, 0x11, 0x0b));
                p.rect_stroke(row, 0, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
                gradient(&p, row.left() + 1.0, knob.center().x, row.top() + 1.0, row.bottom() - 1.0, egui::Color32::from_rgb(0x17, 0x11, 0x0b));
                let pass = ((knob.right() - text_x) / 40.0).clamp(0.0, 1.0);
                p.text(egui::pos2(text_x, row.center().y), Align2::LEFT_CENTER, "Swipe to start", semibold(10.5), theme::alpha(TEXT_FAINT, 0.55 * (1.0 - pass)));
            }
            raised(&p, knob, top, bot, 0.0, 1.0);
            if hovered {
                super::home::paint_play(ui, knob, 1.0);
            } else {
                p.text(knob.center(), Align2::CENTER_CENTER, "SP", egui::FontId::proportional(9.5), TEXT);
            }
            let from = egui::pos2(row.left() + 60.0, pic.bottom() - 17.0);
            let grab = knob.center() + vec2(2.0, 3.0);
            cursor = if ph < 0.33 { from + (grab - from) * ease(0.12, 0.3) } else { grab };
            if held {
                name_right = text_x; // name hidden under the track
            }
        }
    }
    if name_right > text_x + 10.0 {
        let clip = Rect::from_min_max(egui::pos2(text_x, row.top()), egui::pos2(name_right, row.bottom()));
        let pc = p.with_clip_rect(clip);
        pc.text(egui::pos2(text_x, row.center().y - 5.0), Align2::LEFT_CENTER, "Survival Plus", semibold(11.0), TEXT);
        pc.text(egui::pos2(text_x, row.center().y + 7.0), Align2::LEFT_CENTER, "1.22.7", regular(9.5), TEXT_FAINT);
    }
    if glow > 0.0 {
        p.rect_stroke(row, 0, Stroke::new(1.5, theme::alpha(theme::accent(), glow)), egui::StrokeKind::Inside);
    }
    paint_cursor(&p.with_clip_rect(pic), cursor, ph > 0.33 && ph < 0.75 && style != LaunchStyle::SingleClick || (ph > 0.55 && ph < 0.62));

    let label_y = rect.bottom() - 15.0;
    p.text(egui::pos2(rect.left() + 12.0, label_y), Align2::LEFT_CENTER, name, semibold(13.5), TEXT);
    if selected {
        p.text(egui::pos2(rect.right() - 12.0, label_y), Align2::RIGHT_CENTER, icon::CHECK, icons(13.0), theme::accent());
        p.rect_stroke(rect, 0, Stroke::new(2.0, theme::accent()), egui::StrokeKind::Inside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// a tiny mouse pointer; pressed = slightly smaller
fn paint_cursor(p: &egui::Painter, tip: egui::Pos2, pressed: bool) {
    let s = if pressed { 0.85 } else { 1.0 };
    let at = |pts: &[(f32, f32)]| pts.iter().map(|(x, y)| tip + vec2(*x, *y) * s).collect::<Vec<_>>();
    // filled as two convex parts, outlined as one shape
    let white = egui::Color32::WHITE;
    p.add(egui::Shape::convex_polygon(at(&[(0.0, 0.0), (0.0, 13.0), (3.5, 10.0), (10.0, 9.0)]), white, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(at(&[(3.0, 9.5), (5.5, 9.0), (8.0, 14.0), (6.0, 15.0)]), white, Stroke::NONE));
    p.add(egui::Shape::closed_line(
        at(&[(0.0, 0.0), (0.0, 13.0), (3.5, 10.0), (6.0, 15.0), (8.0, 14.0), (5.5, 9.0), (10.0, 9.0)]),
        Stroke::new(1.0, egui::Color32::BLACK),
    ));
}
