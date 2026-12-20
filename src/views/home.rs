//! Sidebar, Home and Library.

use crate::app::{Action, App, Dialog, View};
use crate::instance::Instance;
use crate::theme::{self, *};
use crate::util;
use crate::widgets::*;
use egui::{Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub const PAGE_MARGIN: i8 = 24;

pub fn page(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(if compact() {
                egui::Margin { left: 18, right: 18, top: 14, bottom: 20 }
            } else {
                egui::Margin { left: PAGE_MARGIN, right: PAGE_MARGIN, top: 20, bottom: 32 }
            })
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(1400.0));
                add(ui);
            });
    });
}

/// The groove under a page header.
pub fn header_groove(ui: &mut Ui) {
    ui.add_space(dense(12.0, 8.0));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    groove_h(ui.painter(), rect.x_range(), rect.top());
    ui.add_space(dense(14.0, 10.0));
}

/// The main area's background: warm light from the upper left and darker corners, like a
/// lamp-lit room. Built as a coarse colored mesh, so it costs next to nothing.
pub fn lamp_background(p: &egui::Painter, rect: Rect) {
    let (nx, ny) = (24usize, 16usize);
    let lamp = Color32::from_rgb(255, 214, 160);
    let dark = Color32::from_rgb(6, 4, 2);
    let (lx, ly) = (rect.left() + 0.18 * rect.width(), rect.top() - 0.10 * rect.height());
    let (vx, vy) = (rect.center().x, rect.top() + 0.30 * rect.height());
    let mut mesh = egui::Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let x = rect.left() + rect.width() * i as f32 / nx as f32;
            let y = rect.top() + rect.height() * j as f32 / ny as f32;
            let d = (((x - lx) / 800.0).powi(2) + ((y - ly) / 480.0).powi(2)).sqrt();
            let glow = 0.05 * (1.0 - d / 0.7).clamp(0.0, 1.0);
            let dv = (((x - vx) / (1.5 * rect.width())).powi(2) + ((y - vy) / (1.3 * rect.height())).powi(2)).sqrt();
            let shade = 0.32 * ((dv - 0.58) / 0.42).clamp(0.0, 1.0);
            mesh.colored_vertex(pos2(x, y), mix(mix(BG, lamp, glow), dark, shade));
        }
    }
    let w = (nx + 1) as u32;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let k = j * w + i;
            mesh.add_triangle(k, k + 1, k + w);
            mesh.add_triangle(k + 1, k + w + 1, k + w);
        }
    }
    p.add(mesh);
}

impl App {
    pub fn ui_sidebar(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        {
            let p = ui.painter();
            let split = full.top() + full.height() * 0.4;
            gradient_rect(p, Rect::from_min_max(full.min, pos2(full.right(), split)), Color32::from_rgba_premultiplied(6, 6, 4, 6), Color32::TRANSPARENT);
            gradient_rect(p, Rect::from_min_max(pos2(full.left(), split), full.max), Color32::TRANSPARENT, Color32::from_black_alpha(31));
            groove_v(p, full.right() - 2.0, full.y_range());
        }
        // The logo, centered over the sidebar (the groove excluded).
        let brand = theme::brand(ui.ctx());
        let logo_w = dense(124.0, 100.0);
        let [tw, th] = brand.logo.resolution();
        let logo_h = logo_w * th as f32 / tw as f32;
        let cx = full.left() + (full.width() - 2.0) / 2.0;
        let logo = Rect::from_min_size(pos2((cx - logo_w / 2.0).round(), full.top() + dense(18.0, 12.0)), vec2(logo_w, logo_h));
        let img = egui::Image::from_texture(egui::load::SizedTexture::from_handle(&brand.logo));
        img.clone().tint(Color32::from_black_alpha(150)).paint_at(ui, logo.translate(vec2(0.0, 1.0)));
        img.paint_at(ui, logo);

        let inner = Rect::from_min_max(pos2(full.left() + 10.0, logo.bottom() + dense(14.0, 8.0)), pos2(full.right() - 12.0, full.bottom() - 10.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)), |ui| self.ui_sidebar_inner(ui));
    }

    fn ui_sidebar_inner(&mut self, ui: &mut Ui) {
        let right = ui.max_rect().right() - 8.0;
        section_heading(ui, "General", right);
        ui.add_space(4.0);

        let v = self.view.clone();
        let nav = [
            (icon::HOME, "Home", View::Home),
            (icon::LIBRARY, "Library", View::Library),
            (icon::SEARCH, "Browse mods", View::Browse),
            (icon::GAME, "Game versions", View::Versions),
        ];
        ui.spacing_mut().item_spacing.y = 2.0;
        for (ic, label, target) in nav {
            let selected = match (&v, &target) {
                (View::Mod(_), View::Browse) => true,
                (View::Instance(_), View::Library) => false,
                (a, b) => a == b,
            };
            let badge = if target == View::Versions {
                let n = self.tasks.iter().filter(|t| matches!(t.kind, crate::app::TaskKind::InstallGame { .. })).count();
                (n > 0).then(|| n.to_string())
            } else {
                None
            };
            if nav_item(ui, ic, label, selected, badge.as_deref()).clicked() {
                self.actions.push(Action::Navigate(target));
            }
        }

        ui.add_space(dense(16.0, 10.0));
        // "Instances" heading with a + button at the end of its groove.
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let add = Rect::from_center_size(pos2(right - 8.0, row.center().y), vec2(20.0, 20.0));
        {
            let p = ui.painter();
            let r = heading_label(p, pos2(row.left() + 8.0, row.center().y), "Instances");
            groove_h(p, egui::Rangef::new(r.right() + 10.0, add.left() - 6.0), row.center().y + 1.0);
        }
        let aresp = ui.interact(add, ui.make_persistent_id("sidebar-add-instance"), Sense::click());
        let at = hover_t(ui, &aresp, false);
        ui.painter().rect_filled(add, 0, theme::alpha(HOVER_WASH, at * 1.4));
        pressed_text(ui.painter(), add.center(), Align2::CENTER_CENTER, icon::ADD, icons(12.5), mix(INK, TEXT, at));
        if aresp.on_hover_text("New instance").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.open_create_dialog();
        }
        ui.add_space(4.0);

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            // Account
            let acc = self.account.clone();
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), dense(38.0, 32.0)), Sense::click());
            let t = hover_t(ui, &resp, false);
            ui.painter().rect_filled(rect, 0, theme::alpha(HOVER_WASH, t));
            let c = rect.left_center() + vec2(17.0, 0.0);
            pressed_text(ui.painter(), c, Align2::CENTER_CENTER, icon::PERSON, icons(16.0), if acc.is_some() { INK } else { TEXT_FAINT });
            let (l1, l2) = match &acc {
                Some(n) => (n.clone(), "Login shared by all instances".to_string()),
                None => ("Not signed in".to_string(), "Sign in once in any instance".to_string()),
            };
            let g1 = layout_trunc(ui, &l1, semibold(14.5), TEXT, rect.width() - 44.0, 1);
            let g2 = layout_trunc(ui, &l2, regular(12.0), TEXT_DIM, rect.width() - 44.0, 1);
            let top = rect.center().y - (g1.size().y + g2.size().y - 3.0) / 2.0;
            let h1 = g1.size().y;
            pressed_galley(ui.painter(), pos2(rect.left() + 36.0, top), g1, TEXT);
            pressed_galley(ui.painter(), pos2(rect.left() + 36.0, top + h1 - 3.0), g2, TEXT_DIM);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.actions.push(Action::Navigate(View::Settings));
            }
            if nav_item(ui, icon::SETTINGS, "Settings", v == View::Settings, None).clicked() {
                self.actions.push(Action::Navigate(View::Settings));
            }
            let (g, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
            groove_h(ui.painter(), egui::Rangef::new(g.left() + 8.0, right), g.top() + 3.0);
            self.ui_task_list(ui);

            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("sidebar-instances").auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if self.instances.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            ui.label(faint("No instances yet"));
                        });
                    }
                    let current = if let View::Instance(id) = &v { Some(id.clone()) } else { None };
                    for inst in self.instances.clone() {
                        self.sidebar_instance(ui, &inst, current.as_deref() == Some(inst.id.as_str()));
                    }
                });
            });
        });
    }

    fn sidebar_instance(&mut self, ui: &mut Ui, inst: &Instance, selected: bool) {
        use crate::config::LaunchStyle;
        let ctx = ui.ctx().clone();
        let running = self.running.contains_key(&inst.id);
        let pending = self.pending_launch.contains(&inst.id);
        let style = self.cfg.launch_style;
        let h = dense(36.0, 32.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let sid = resp.id.with("launch");
        let now = ctx.input(|i| i.time);
        let pic = inst.icon_key().and_then(|k| self.thumbs.get(&ctx, &k, 256));
        // Hover is judged on the whole row, so inner controls don't make it flicker.
        let row_hovered = ui.rect_contains_pointer(rect);
        let t = ctx.animate_bool_with_time(sid.with("row-hover"), row_hovered, 0.12);
        if selected {
            raised(ui.painter(), rect, SURFACE_HI, SURFACE, 0.2, 1.0);
        } else if t > 0.0 {
            ui.painter().rect_filled(rect, 0, theme::alpha(HOVER_WASH, t));
        }

        let av_s = dense(28.0, 24.0);
        let pad = (h - av_s) / 2.0;
        let av = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + pad), vec2(av_s, av_s));
        let launched_at: f64 = ui.data(|d| d.get_temp(sid.with("launched")).unwrap_or(-10.0));
        let starting = !running && !pending && now - launched_at < 2.5;
        let busy = running || pending || starting;
        let (top, bot) = theme::AVATARS[inst.color % theme::AVATARS.len()];

        // Which control sits where, and how wide the name may be.
        let mut text_right = rect.right() - pad;
        let mut swipe_t = 0.0f32; // 0..1: how far the long-slide track has faded in
        let mut on_control = false;

        match style {
            LaunchStyle::LongSlide => {
                // The track fills the whole row and the knob sits the same distance from
                // every edge of it, snapped to whole pixels so the borders stay even.
                let ppp = ctx.pixels_per_point();
                let snap = |v: f32| (v * ppp).round() / ppp;
                let track = Rect::from_min_max(pos2(snap(rect.left()), snap(rect.top())), pos2(snap(rect.right()), snap(rect.bottom())));
                let gap = snap(pad);
                // At rest the knob is the icon (8 px in); while held it slides to `gap` in.
                let rest_shift = av.left() - (track.left() + gap);
                let max_off = (track.right() - gap - av_s) - av.left();
                let mut off: f32 = ui.data(|d| d.get_temp(sid).unwrap_or(0.0));
                let kresp = ui.interact(av.translate(vec2(off, 0.0)), sid, Sense::click_and_drag());
                on_control = kresp.hovered() || kresp.is_pointer_button_down_on();
                let holding = !busy && (kresp.is_pointer_button_down_on() || kresp.dragged());
                if kresp.dragged() && !busy {
                    off = (off + kresp.drag_delta().x).clamp(0.0, max_off);
                }
                if kresp.drag_stopped() && !busy {
                    if off >= max_off * 0.9 {
                        self.actions.push(Action::Launch(inst.id.clone()));
                        ui.data_mut(|d| d.insert_temp(sid.with("launched"), now));
                    }
                    off = 0.0;
                }
                if !holding {
                    off = 0.0;
                }
                if kresp.clicked() {
                    if running {
                        self.actions.push(Action::Stop(inst.id.clone()));
                    } else if pending {
                        self.actions.push(Action::CancelLaunch(inst.id.clone()));
                    }
                }
                ui.data_mut(|d| d.insert_temp(sid, off));
                let shown = ctx.animate_value_with_time(sid.with("anim"), off, if kresp.dragged() { 0.0 } else { 0.22 });
                swipe_t = ctx.animate_bool_with_time(sid.with("hold"), holding, 0.14);
                let knob_x = snap(av.left() + shown - rest_shift * swipe_t * (1.0 - (shown / max_off.max(1.0)).min(1.0)));
                let knob = Rect::from_min_size(pos2(knob_x, track.top() + gap), vec2(av_s, av_s));

                let p = ui.painter();
                if swipe_t > 0.01 {
                    let fill = Color32::from_rgb(0x17, 0x11, 0x0b);
                    p.rect_filled(track, 0, theme::alpha(fill, swipe_t));
                    p.rect_stroke(track, 0, Stroke::new(1.0, theme::alpha(BORDER, swipe_t)), StrokeKind::Inside);
                    if shown > 1.0 {
                        let dark = Color32::from_rgb(0x06, 0x04, 0x02);
                        let (l, r) = (track.left() + 1.0, knob.center().x);
                        let (y0, y1) = (track.top() + 1.0, track.bottom() - 1.0);
                        let mut mesh = egui::Mesh::default();
                        mesh.colored_vertex(pos2(l, y0), theme::alpha(fill, swipe_t));
                        mesh.colored_vertex(pos2(r, y0), theme::alpha(dark, swipe_t));
                        mesh.colored_vertex(pos2(l, y1), theme::alpha(fill, swipe_t));
                        mesh.colored_vertex(pos2(r, y1), theme::alpha(dark, swipe_t));
                        mesh.add_triangle(0, 1, 2);
                        mesh.add_triangle(1, 2, 3);
                        p.add(mesh);
                    }
                    // "Swipe to start", fading as the knob passes over it.
                    let hint_x = av.right() + dense(10.0, 8.0);
                    let pass = ((knob.right() - hint_x) / 60.0).clamp(0.0, 1.0);
                    let a = swipe_t * (1.0 - pass) * 0.55;
                    p.text(pos2(hint_x, track.center().y), Align2::LEFT_CENTER, "Swipe to start", semibold(dense(14.0, 13.0)), theme::alpha(TEXT_FAINT, a));
                }
                // The icon turns into the play knob while the row is hovered.
                let icon_t = ctx.animate_bool_with_time(sid.with("icon"), row_hovered || holding || busy, 0.14);
                paint_badge(ui, knob, inst.color, &inst.initials(), pic.as_ref(), 1.0 - icon_t);
                let glyph = knob_glyph(running, pending, starting, kresp.hovered());
                paint_glyph(ui, knob, glyph, icon_t, now);
                let tip = match glyph {
                    Glyph::Stop => "Click to stop",
                    Glyph::Cancel => "Click to cancel startup",
                    Glyph::Spinner => "Starting…",
                    Glyph::Play => "Hold and swipe right to start",
                };
                let kresp = if holding || swipe_t > 0.01 { kresp } else { kresp.on_hover_text_at_pointer(tip) };
                if kresp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if kresp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if starting || pending {
                    ctx.request_repaint();
                }
            }
            LaunchStyle::SmallSlide => {
                let track = Rect::from_min_max(
                    pos2(rect.right() - pad - dense(50.0, 44.0), rect.top() + pad - 2.0),
                    pos2(rect.right() - pad, rect.bottom() - pad + 2.0),
                );
                text_right = track.left() - 8.0;
                let inset = 3.0;
                let knob_h = track.height() - inset * 2.0;
                let knob_w = (knob_h * 0.72).round();
                let max_off = track.width() - inset * 2.0 - knob_w;
                let mut off: f32 = ui.data(|d| d.get_temp(sid).unwrap_or(0.0));
                let knob_at = |o: f32| Rect::from_min_size(pos2(track.left() + inset + o, track.top() + inset), vec2(knob_w, knob_h));
                let kresp = ui.interact(knob_at(if busy { max_off } else { off }), sid, Sense::click_and_drag());
                on_control = kresp.hovered();
                let dragging = kresp.dragged() && !busy;
                if dragging {
                    off = (off + kresp.drag_delta().x).clamp(0.0, max_off);
                }
                if kresp.drag_stopped() && !busy {
                    if off >= max_off * 0.88 {
                        self.actions.push(Action::Launch(inst.id.clone()));
                        ui.data_mut(|d| d.insert_temp(sid.with("launched"), now));
                    }
                    off = 0.0;
                }
                if kresp.clicked() {
                    if running {
                        self.actions.push(Action::Stop(inst.id.clone()));
                    } else if pending {
                        self.actions.push(Action::CancelLaunch(inst.id.clone()));
                    }
                }
                ui.data_mut(|d| d.insert_temp(sid, off));
                // While hovered and idle, the knob nudges right to show which way to slide.
                let idle_hover = kresp.hovered() && !dragging && !busy;
                let nudge = if idle_hover {
                    ctx.request_repaint();
                    let ph = ((now * 1.3) % 1.0) as f32;
                    (ph * std::f32::consts::PI).sin().powi(2) * 6.0
                } else {
                    0.0
                };
                let target = if busy { max_off } else if dragging { off } else { nudge };
                let shown = ctx.animate_value_with_time(sid.with("anim"), target, if dragging || idle_hover { 0.0 } else { 0.22 });
                let knob = knob_at(shown);

                let p = ui.painter();
                let track_fill = SUNKEN;
                sunken(p, track, track_fill);
                if !busy {
                    // Faint chevrons pointing the way.
                    let hv = ctx.animate_bool_with_time(sid.with("chev"), kresp.hovered() || dragging, 0.15);
                    let cy = track.center().y;
                    for i in 0..3 {
                        let x = track.right() - 10.0 - (2 - i) as f32 * 6.0;
                        let a = (0.18 + 0.5 * hv) * (0.5 + 0.25 * i as f32);
                        let st = Stroke::new(1.4, theme::alpha(TEXT_FAINT, a));
                        p.line_segment([pos2(x - 2.0, cy - 3.5), pos2(x + 1.5, cy)], st);
                        p.line_segment([pos2(x + 1.5, cy), pos2(x - 2.0, cy + 3.5)], st);
                    }
                }
                if shown > 0.5 {
                    let (l, r) = (track.left() + 6.0, knob.center().x);
                    let (y0, y1) = (track.top() + inset, track.bottom() - inset);
                    let dark = Color32::from_rgb(0x06, 0x04, 0x02);
                    let mut mesh = egui::Mesh::default();
                    mesh.colored_vertex(pos2(l, y0), track_fill);
                    mesh.colored_vertex(pos2(r, y0), dark);
                    mesh.colored_vertex(pos2(l, y1), track_fill);
                    mesh.colored_vertex(pos2(r, y1), dark);
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(1, 2, 3);
                    p.add(mesh);
                }
                let kh = hover_t(ui, &kresp, dragging);
                let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
                raised(p, knob, mix(top, lit, kh * 0.08), mix(bot, lit, kh * 0.08), 0.0, 1.0);
                let glyph = knob_glyph(running, pending, starting, kresp.hovered());
                paint_glyph(ui, knob, glyph, 1.0, now);
                paint_badge(ui, av, inst.color, &inst.initials(), pic.as_ref(), 1.0);
                let tip = match glyph {
                    Glyph::Stop => "Click to stop",
                    Glyph::Cancel => "Click to cancel startup",
                    Glyph::Spinner => "Starting…",
                    Glyph::Play => "Slide right to start",
                };
                let kresp = if dragging { kresp } else { kresp.on_hover_text_at_pointer(tip) };
                if dragging {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if kresp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if starting || pending {
                    ctx.request_repaint();
                }
            }
            LaunchStyle::SingleClick => {
                paint_badge(ui, av, inst.color, &inst.initials(), pic.as_ref(), 1.0);
                let show = ctx.animate_bool_with_time(sid.with("btn"), row_hovered || busy, 0.12);
                if show > 0.01 {
                    let bs = dense(26.0, 22.0);
                    let br = Rect::from_center_size(pos2(rect.right() - pad - bs / 2.0, rect.center().y), vec2(bs, bs));
                    text_right = br.left() - 8.0;
                    let bresp = ui.interact(br, sid, Sense::click());
                    on_control = bresp.hovered();
                    let bt = hover_t(ui, &bresp, false);
                    let (top, bot) = if running { DANGER_FILL } else { theme::accent_fill() };
                    let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
                    raised(ui.painter(), br, mix(top, lit, bt * 0.07), mix(bot, lit, bt * 0.07), 0.2, show);
                    let glyph = knob_glyph(running, pending, starting, bresp.hovered());
                    paint_glyph(ui, br.shrink(bs * 0.12), glyph, show, now);
                    let tip = match glyph {
                        Glyph::Stop => "Stop",
                        Glyph::Cancel => "Cancel startup",
                        Glyph::Spinner => "Starting…",
                        Glyph::Play => "Play",
                    };
                    if bresp.on_hover_text_at_pointer(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        if running {
                            self.actions.push(Action::Stop(inst.id.clone()));
                        } else if pending {
                            self.actions.push(Action::CancelLaunch(inst.id.clone()));
                        } else if !starting {
                            self.actions.push(Action::Launch(inst.id.clone()));
                            ui.data_mut(|d| d.insert_temp(sid.with("launched"), now));
                        }
                    }
                    if starting || pending {
                        ctx.request_repaint();
                    }
                }
            }
        }

        // ---- name (scrolls on hover when too long) + version, hidden while swiping
        let text_a = 1.0 - swipe_t;
        if text_a > 0.01 {
            let text_x = av.right() + 10.0;
            let avail = (text_right - text_x).max(20.0);
            let name_font = semibold(dense(14.5, 13.5));
            let name_col = theme::alpha(TEXT, text_a);
            let full = ui.painter().layout_no_wrap(inst.name.clone(), name_font.clone(), name_col);
            let sub = if running {
                "Playing".to_string()
            } else if pending {
                "Installing game…".to_string()
            } else {
                inst.game_version.clone()
            };
            let sub_col = theme::alpha(if running { SUCCESS } else { TEXT_DIM }, text_a);
            let sub_g = layout_trunc(ui, &sub, regular(dense(12.0, 11.5)), sub_col, avail, 1);
            let total_h = full.size().y + sub_g.size().y - 3.0;
            let name_y = rect.center().y - total_h / 2.0;
            let overflow = full.size().x - avail;
            let hover_key = sid.with("hover-since");
            if overflow > 0.5 && row_hovered {
                let since: f64 = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(hover_key, || now));
                let (pause, speed) = (0.9f64, 32.0f64);
                let travel = overflow as f64 / speed;
                let period = 2.0 * (pause + travel);
                let ph = (now - since) % period;
                let x = if ph < pause {
                    0.0
                } else if ph < pause + travel {
                    (ph - pause) * speed
                } else if ph < 2.0 * pause + travel {
                    overflow as f64
                } else {
                    overflow as f64 - (ph - 2.0 * pause - travel) * speed
                };
                let clip = Rect::from_min_max(pos2(text_x, rect.top()), pos2(text_x + avail, rect.bottom()));
                pressed_galley(&ui.painter().with_clip_rect(clip), pos2(text_x - x as f32, name_y), full, name_col);
                ctx.request_repaint();
            } else {
                if !row_hovered {
                    ui.data_mut(|d| d.remove::<f64>(hover_key));
                }
                let name = layout_trunc(ui, &inst.name, name_font, name_col, avail, 1);
                pressed_galley(ui.painter(), pos2(text_x, name_y), name, name_col);
            }
            pressed_galley(ui.painter(), pos2(text_x, name_y + total_h - sub_g.size().y), sub_g, sub_col);
        }

        if resp.clicked() && !on_control {
            self.actions.push(Action::Navigate(View::Instance(inst.id.clone())));
        }
        if row_hovered && !on_control {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    fn ui_task_list(&mut self, ui: &mut Ui) {
        if self.tasks.is_empty() {
            return;
        }
        let tasks: Vec<(u64, String, String, Option<f32>, bool)> = self
            .tasks
            .iter()
            .rev()
            .take(3)
            .map(|t| (t.id, t.title.clone(), t.detail.clone(), t.progress, t.cancel.is_some()))
            .collect();
        // Bottom-up layout: draw in reverse so the newest is at the top. Each card is a fixed
        // size and painted by hand, so it can never grow over the instance list.
        for (id, title, detail, prog, cancellable) in tasks.into_iter().rev() {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
            raised(ui.painter(), rect, SURFACE_HI, SURFACE, 0.3, 1.0);
            let inner = rect.shrink(10.0);
            let close_w = if cancellable { 24.0 } else { 0.0 };
            let g = layout_trunc(ui, &title, semibold(13.5), TEXT, inner.width() - close_w, 1);
            pressed_galley(ui.painter(), inner.min - vec2(0.0, 2.0), g, TEXT);
            let g = layout_trunc(ui, &detail, regular(12.0), TEXT_DIM, inner.width(), 1);
            ui.painter().galley(pos2(inner.left(), inner.top() + 16.0), g, TEXT_DIM);
            let bar = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 4.0), inner.right_bottom());
            progress_at(ui, bar, prog);
            if cancellable {
                let cr = Rect::from_center_size(pos2(inner.right() - 8.0, inner.top() + 8.0), vec2(22.0, 22.0));
                let cresp = ui.interact(cr, ui.make_persistent_id(("task-cancel", id)), Sense::click());
                let ct = hover_t(ui, &cresp, false);
                ui.painter().rect_filled(cr, 0, theme::alpha(HOVER_WASH, ct * 1.5));
                ui.painter().text(cr.center(), Align2::CENTER_CENTER, icon::CLOSE, icons(9.5), mix(TEXT_FAINT, TEXT, ct));
                if cresp.on_hover_text("Cancel").clicked() {
                    self.actions.push(Action::CancelTask(id));
                }
            }
        }
        if self.tasks.len() > 3 {
            ui.label(faint(format!("+{} more tasks", self.tasks.len() - 3)));
        }
    }

    pub fn open_create_dialog(&mut self) {
        let n = self.instances.len();
        self.dialog = Some(Dialog::CreateInstance { name: String::new(), version: self.default_version(), color: n % 8 });
    }

    // ---- Home --------------------------------------------------------------------

    pub fn ui_home(&mut self, ui: &mut Ui) {
        let backdrop = self.home_backdrop(ui.ctx());
        page(ui, "home", |ui| {
            // The newest screenshot of the last played instance behind the top of the page;
            // its slot is reserved now so it ends up under everything drawn after it.
            let band_slot = ui.painter().add(egui::Shape::Noop);
            let band_top = ui.cursor().top() - if compact() { 14.0 } else { 20.0 };
            let total_mods: usize = self.mods.values().map(|v| v.len()).sum();
            let greeting = match (self.account.as_deref(), self.instances.is_empty()) {
                (_, true) => "Welcome to Saga Launcher".to_string(),
                (Some(n), false) if n != "Signed in" => format!("Welcome back, {n}"),
                _ => "Welcome back".to_string(),
            };
            let sub = if self.instances.is_empty() {
                "Set up isolated mod setups for Vintage Story and launch them in one click.".to_string()
            } else {
                format!(
                    "{} instance{} · {} mod{} installed",
                    self.instances.len(),
                    if self.instances.len() == 1 { "" } else { "s" },
                    total_mods,
                    if total_mods == 1 { "" } else { "s" }
                )
            };
            ui.allocate_ui_with_layout(vec2(ui.available_width(), PAGE_HEADER_H), Layout::top_down(Align::Min), |ui| {
                ui.set_min_height(PAGE_HEADER_H);
                page_title(ui, &greeting, &sub);
            });
            header_groove(ui);

            if self.instances.is_empty() {
                self.ui_welcome_hero(ui);
            } else {
                let mut s = Strip::new(ui, SECTION_HEADER_H);
                if s.right(|ui| Btn::ghost("View library").icon(icon::CHEVRON_RIGHT).height(28.0).show(ui).clicked()) {
                    self.actions.push(Action::Navigate(View::Library));
                }
                s.left(|ui| section_title(ui, "Previously Played"));
                ui.add_space(6.0);
                let recent: Vec<Instance> = self.instances.iter().take(4).cloned().collect();
                self.instance_grid(ui, &recent, false);
            }
            if let Some(tex) = &backdrop {
                let clip = ui.clip_rect();
                let band = Rect::from_x_y_ranges(clip.x_range(), band_top..=ui.cursor().top() + 16.0);
                ui.painter().set(band_slot, backdrop_shapes(band, tex));
            }

            ui.add_space(22.0);
            let mut s = Strip::new(ui, SECTION_HEADER_H);
            if s.right(|ui| Btn::ghost("Browse all").icon(icon::CHEVRON_RIGHT).height(28.0).show(ui).clicked()) {
                self.actions.push(Action::Navigate(View::Browse));
            }
            s.left(|ui| section_title(ui, "Trending"));
            ui.add_space(6.0);
            self.ui_popular_mods(ui);
        });
    }

    fn ui_welcome_hero(&mut self, ui: &mut Ui) {
        // Reserve a slot under the content, then fill it with the plate once its size is known.
        let plate = ui.painter().add(egui::Shape::Noop);
        let frame = egui::Frame::new().inner_margin(24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                let brand = theme::brand(ui.ctx());
                egui::Image::from_texture(egui::load::SizedTexture::from_handle(&brand.icon)).paint_at(ui, rect);
                ui.add_space(18.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Create your first instance").font(bold(22.0)).color(TEXT));
                    ui.add(
                        egui::Label::new(dim(
                            "An instance is a separate Vintage Story setup with its own mods, worlds and settings. \
                             Pick a game version, add mods from the ModDB, and press Play — the game starts with exactly those mods.",
                        ))
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if Btn::primary("Create instance").icon(icon::ADD).height(36.0).show(ui).clicked() {
                            self.open_create_dialog();
                        }
                        if Btn::new("Browse mods").icon(icon::SEARCH).height(36.0).show(ui).clicked() {
                            self.actions.push(Action::Navigate(View::Browse));
                        }
                    });
                });
            });
        });
        let shapes = raised_shapes(ui.ctx().pixels_per_point(), frame.response.rect, SURFACE_HI, SURFACE, 0.6, 1.0);
        ui.painter().set(plate, egui::Shape::Vec(shapes));
    }

    fn ui_popular_mods(&mut self, ui: &mut Ui) {
        let Some(cat) = self.catalog.clone() else {
            if let Some(e) = &self.catalog_error {
                ui.label(dim(format!("Couldn't load the ModDB: {e}")));
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(dim("Loading the ModDB…"));
                });
            }
            return;
        };
        // Established mods (some downloads, a logo) ranked by trending points, then downloads.
        let mut idx: Vec<usize> = (0..cat.mods.len())
            .filter(|&i| {
                let m = &cat.mods[i];
                m.kind == "mod" && m.downloads >= 5_000 && !m.logo.is_empty()
            })
            .collect();
        idx.sort_by(|&a, &b| {
            let (x, y) = (&cat.mods[a], &cat.mods[b]);
            y.trendingpoints.cmp(&x.trendingpoints).then(y.downloads.cmp(&x.downloads))
        });
        let avail = ui.available_width();
        let gap = 12.0;
        let cols = ((avail + gap) / (300.0 + gap)).floor().clamp(1.0, 5.0) as usize;
        idx.truncate(cols * 2);
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        // Picture across the full width (355:182 like the design), then the text panel.
        let img_h = ((w - 2.0) * 182.0 / 355.0).round();
        let text_h = 74.0;
        let h = 1.0 + img_h + 1.0 + text_h + 1.0;
        for row in idx.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &i in row {
                    let m = &cat.mods[i];
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let t = hover_t(ui, &resp, false);
                    let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
                    let p = ui.painter();
                    p.rect_filled(rect, 0, mix(SURFACE, lit, 0.04 * t));
                    let inner = rect.shrink(1.0);
                    let img = Rect::from_min_size(inner.min, vec2(inner.width(), img_h));
                    match self.thumbs.get(ui.ctx(), &m.logo, 480) {
                        Some(tex) => paint_image_cover(ui, img, &tex),
                        None => paint_placeholder(ui, img, icon::PUZZLE),
                    }
                    let p = ui.painter();
                    if t > 0.0 {
                        p.rect_filled(img, 0, Color32::from_white_alpha((10.0 * t) as u8));
                    }
                    card_edges(p, rect, img.bottom());
                    let (tx, tw) = (rect.left() + 20.0, w - 40.0);
                    let name = layout_trunc(ui, &m.name, bold(19.0), TEXT, tw, 1);
                    let sub = format!("{} - {} Downloads", m.author, util::fmt_count(m.downloads));
                    let sub = layout_trunc(ui, &sub, semibold(13.5), TEXT_DIM, tw, 1);
                    let (nh, sh) = (name.size().y, sub.size().y);
                    let mid = (img.bottom() + 3.0 + inner.bottom() - 2.0) / 2.0;
                    let y0 = (mid - (nh + sh - 3.0) / 2.0).round();
                    shadow_galley(p, pos2(tx, y0), name, TEXT);
                    shadow_galley(p, pos2(tx, y0 + nh - 3.0), sub, TEXT_DIM);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.summary).clicked() {
                        self.actions.push(Action::Navigate(View::Mod(m.modid.to_string())));
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
    }

    /// The Home backdrop: the newest screenshot taken in the last played instance (the one
    /// recorded when its game closed, else the newest screenshot made since it was created).
    fn home_backdrop(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let inst = self.instances.iter().filter(|i| i.last_played > 0).max_by_key(|i| i.last_played)?.clone();
        let key = format!("{}:{}:{}", inst.id, inst.last_played, inst.last_screenshot);
        if self.backdrop.as_ref().map(|(k, _)| k) != Some(&key) {
            let recorded = std::path::PathBuf::from(&inst.last_screenshot);
            let path = if !inst.last_screenshot.is_empty() && recorded.is_file() {
                Some(recorded)
            } else {
                crate::instance::newest_screenshot(&inst, inst.created, i64::MAX)
            };
            self.backdrop = Some((key, path));
        }
        let path = self.backdrop.as_ref()?.1.clone()?;
        self.thumbs.get(ctx, &format!("file://{}", path.display()), 1600)
    }

    // ---- Library -----------------------------------------------------------------

    pub fn ui_library(&mut self, ui: &mut Ui) {
        page(ui, "library", |ui| {
            let mut s = Strip::new(ui, PAGE_HEADER_H);
            let can_import = self.regular.is_some();
            let (new, import) = s.right(|ui| {
                let new = Btn::primary("New instance").icon(icon::ADD).height(32.0).show(ui).clicked();
                let import = can_import
                    && Btn::new("Import Vintage Story")
                        .icon(icon::IMPORT)
                        .height(32.0)
                        .show(ui)
                        .on_hover_text("Make an instance from your regular Vintage Story install")
                        .clicked();
                (new, import)
            });
            if new {
                self.open_create_dialog();
            }
            if import {
                self.open_import_dialog();
            }
            s.left(|ui| ui.vertical(|ui| page_title(ui, "Library", "Your instances. Each one has its own mods, worlds and settings.")));
            header_groove(ui);
            if self.instances.is_empty() {
                self.ui_welcome_hero(ui);
                return;
            }
            let all = self.instances.clone();
            self.instance_grid(ui, &all, true);
        });
    }

    /// Responsive grid of instance cards.
    pub fn instance_grid(&mut self, ui: &mut Ui, list: &[Instance], with_create: bool) {
        let gap = 12.0;
        let avail = ui.available_width();
        let cols = ((avail + gap) / (290.0 + gap)).floor().clamp(1.0, 6.0) as usize;
        let w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let h = dense(112.0, 96.0);
        let mut items: Vec<Option<&Instance>> = list.iter().map(Some).collect();
        if with_create {
            items.push(None);
        }
        for row in items.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for item in row {
                    match item {
                        Some(inst) => self.instance_card(ui, inst, vec2(w, h)),
                        None => {
                            if new_instance_slot(ui, vec2(w, h)).clicked() {
                                self.open_create_dialog();
                            }
                        }
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
    }

    fn instance_card(&mut self, ui: &mut Ui, inst: &Instance, size: egui::Vec2) {
        const META_ICON: Color32 = Color32::from_rgb(0xa1, 0x92, 0x7a);
        const META_TEXT: Color32 = Color32::from_rgb(0xc3, 0xb5, 0x96);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let running = self.running.contains_key(&inst.id);
        let pending = self.pending_launch.contains(&inst.id);
        let t = hover_t(ui, &resp, false);
        let r = rect.translate(vec2(0.0, -t));
        let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
        raised(ui.painter(), r, mix(SURFACE_HI, lit, 0.035 * t), mix(SURFACE, lit, 0.035 * t), 0.6 + 0.4 * t, 1.0);
        // The instance's color as a strip down the left edge.
        let (top, bot) = theme::AVATARS[inst.color % theme::AVATARS.len()];
        let strip = Rect::from_min_max(r.min, pos2(r.left() + 4.0, r.bottom()));
        gradient_rect(ui.painter(), strip, top, bot);
        ui.painter().vline(strip.right() - 0.5, strip.y_range(), Stroke::new(1.0, Color32::from_black_alpha(100)));

        let (pad_l, pad_r) = (16.0, 12.0);
        let row = Rect::from_min_size(pos2(r.left() + pad_l, r.top() + dense(12.0, 9.0)), vec2(r.width() - pad_l - pad_r, dense(46.0, 38.0)));
        let badge_s = dense(44.0, 36.0);
        let badge = Rect::from_min_size(pos2(row.left(), row.center().y - badge_s / 2.0), vec2(badge_s, badge_s));
        let pic = inst.icon_key().and_then(|k| self.thumbs.get(ui.ctx(), &k, 256));
        paint_badge(ui, badge, inst.color, &inst.initials(), pic.as_ref(), 1.0);

        // Play / stop button.
        let bs = dense(32.0, 28.0);
        let br = Rect::from_min_size(pos2(row.right() - bs, row.center().y - bs / 2.0), vec2(bs, bs));
        let bresp = ui.interact(br, resp.id.with("play"), Sense::click());
        let bt = hover_t(ui, &bresp, false);
        let down = bresp.is_pointer_button_down_on();
        let (btop, bbot) = if running { DANGER_FILL } else { theme::accent_fill() };
        let (btop, bbot) = (mix(btop, lit, 0.07 * bt), mix(bbot, lit, 0.07 * bt));
        let (btop, bbot) = if down { (bbot, btop) } else { (btop, bbot) };
        raised(ui.painter(), br, btop, bbot, if down { 0.0 } else { 0.35 }, 1.0);
        let glyph = if running { Glyph::Stop } else if pending { Glyph::Spinner } else { Glyph::Play };
        paint_glyph(ui, br.translate(vec2(0.0, if down { 1.0 } else { 0.0 })), glyph, 1.0, ui.input(|i| i.time));
        if pending {
            ui.ctx().request_repaint();
        }

        // Name and version, centered on the badge.
        let tx = badge.right() + 12.0;
        let tw = (br.left() - 10.0 - tx).max(20.0);
        let name = layout_trunc(ui, &inst.name, bold(dense(16.5, 15.0)), TEXT, tw, 1);
        let ver = layout_trunc(ui, &format!("Vintage Story {}", inst.game_version), regular(dense(13.5, 12.5)), TEXT_DIM, tw, 1);
        let (nh, vh) = (name.size().y, ver.size().y);
        let y0 = row.center().y - (nh + vh - 4.0) / 2.0;
        pressed_galley(ui.painter(), pos2(tx, y0), name, TEXT);
        pressed_galley(ui.painter(), pos2(tx, y0 + nh - 4.0), ver, TEXT_DIM);

        // Mods, play time and when it was last played.
        let my = ((row.bottom() + r.bottom()) / 2.0).round();
        let mods = self.mods.get(&inst.id).map(|v| v.iter().filter(|m| m.enabled).count()).unwrap_or(0);
        let mut x = r.left() + pad_l;
        for (ic, s) in [
            (icon::PUZZLE, format!("{mods} mod{}", if mods == 1 { "" } else { "s" })),
            (icon::CLOCK, if inst.playtime_secs > 0 { util::fmt_duration(inst.playtime_secs) } else { "Not played".into() }),
        ] {
            pressed_text(ui.painter(), pos2(x + 7.0, my), Align2::CENTER_CENTER, ic, icons(13.0), META_ICON);
            let tr = pressed_text(ui.painter(), pos2(x + 19.0, my), Align2::LEFT_CENTER, s, regular(dense(13.5, 12.5)), META_TEXT);
            x = tr.right() + 14.0;
        }
        let installed = self.install_for(&inst.game_version).is_some();
        let (status, col) = if running {
            ("Playing now".to_string(), SUCCESS)
        } else if pending {
            ("Installing game…".to_string(), theme::accent())
        } else if !installed {
            ("Downloads on first play".to_string(), TEXT_FAINT)
        } else if inst.last_played > 0 {
            (format!("Played {}", util::fmt_ago(inst.last_played)), TEXT_FAINT)
        } else {
            ("Ready to play".to_string(), TEXT_FAINT)
        };
        let room = r.right() - pad_r - x;
        if room > 30.0 {
            let g = layout_trunc(ui, &status, regular(dense(13.5, 12.5)), col, room, 1);
            pressed_galley(ui.painter(), pos2(r.right() - pad_r - g.size().x, my - g.size().y / 2.0), g, col);
        }

        let tip = if running { "Stop" } else if pending { "Installing game…" } else { "Play" };
        if bresp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
            if running {
                self.actions.push(Action::Stop(inst.id.clone()));
            } else if pending {
                self.actions.push(Action::CancelLaunch(inst.id.clone()));
            } else {
                self.actions.push(Action::Launch(inst.id.clone()));
            }
        } else if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.actions.push(Action::Navigate(View::Instance(inst.id.clone())));
        }
    }
}

/// The empty slot at the end of the instance grid: a shallow well with a dashed edge.
fn new_instance_slot(ui: &mut Ui, size: egui::Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = hover_t(ui, &resp, false);
    let p = ui.painter();
    p.rect_filled(rect, 0, Color32::from_black_alpha(20));
    gradient_rect(p, Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 6.0)), Color32::from_black_alpha(50), Color32::TRANSPARENT);
    if t > 0.0 {
        p.rect_filled(rect, 0, theme::alpha(HOVER_WASH, 0.7 * t));
    }
    let d = rect.shrink(0.75);
    let pts = [d.left_top(), d.right_top(), d.right_bottom(), d.left_bottom(), d.left_top()];
    let col = mix(Color32::from_rgb(0x5c, 0x4d, 0x3b), Color32::from_rgb(0x7d, 0x69, 0x50), t);
    p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.5, col), 6.0, 4.0));
    let fg = mix(Color32::from_rgb(0xc5, 0xb7, 0x99), TEXT, t);
    let label = p.layout_no_wrap("New instance".into(), semibold(15.5), fg);
    let total = 15.0 + 8.0 + label.size().x;
    let x = rect.center().x - total / 2.0;
    pressed_text(p, pos2(x + 7.5, rect.center().y), Align2::CENTER_CENTER, icon::ADD, icons(14.0), mix(Color32::from_rgb(0xae, 0x9f, 0x82), TEXT, t));
    pressed_galley(p, pos2(x + 23.0, rect.center().y - label.size().y / 2.0), label, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Play,
    Stop,
    Cancel,
    Spinner,
}

fn knob_glyph(running: bool, pending: bool, starting: bool, hovered: bool) -> Glyph {
    if running {
        Glyph::Stop
    } else if pending && hovered {
        Glyph::Cancel
    } else if pending || starting {
        Glyph::Spinner
    } else {
        Glyph::Play
    }
}

/// Draws the cream play / stop / cancel / spinner symbol (with a dark shadow) centered in `r`.
fn paint_glyph(ui: &Ui, r: Rect, glyph: Glyph, a: f32, now: f64) {
    if a <= 0.01 {
        return;
    }
    let p = ui.painter();
    let col = theme::alpha(theme::on_accent(), a);
    let c = r.center();
    paint_glyph_shape(p, c + vec2(0.0, 1.0), g_of(r), glyph, theme::alpha(Color32::from_black_alpha(140), a), now);
    paint_glyph_shape(p, c, g_of(r), glyph, col, now);
}

/// the play symbol, for the launch previews
pub fn paint_play(ui: &Ui, r: Rect, a: f32) {
    paint_glyph(ui, r, Glyph::Play, a, 0.0);
}

fn g_of(r: Rect) -> f32 {
    r.height().min(r.width() * 1.3) * 0.17
}

fn paint_glyph_shape(p: &egui::Painter, c: egui::Pos2, g: f32, glyph: Glyph, col: Color32, now: f64) {
    match glyph {
        Glyph::Play => {
            let pts = vec![c + vec2(-g * 0.75, -g * 1.1), c + vec2(g * 1.15, 0.0), c + vec2(-g * 0.75, g * 1.1)];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Glyph::Stop => {
            p.rect_filled(Rect::from_center_size(c, vec2(g * 1.8, g * 1.8)), 0, col);
        }
        Glyph::Cancel => {
            let d = g * 0.95;
            let st = Stroke::new(2.0, col);
            p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], st);
            p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], st);
        }
        Glyph::Spinner => {
            let t = (now * 5.0) as f32;
            for i in 0..3 {
                let ang = t + i as f32 * std::f32::consts::TAU / 3.0;
                p.rect_filled(Rect::from_center_size(c + vec2(ang.cos(), ang.sin()) * g * 0.9, egui::Vec2::splat(g * 0.6)), 0, col);
            }
        }
    }
}

/// The 1 px seam under a card's picture, the light edge below it, the dark edge along the
/// bottom and the card's outline (the Trending and Browse card designs).
pub fn card_edges(p: &egui::Painter, rect: Rect, seam_y: f32) {
    let inner = rect.shrink(1.0);
    let seam = Rect::from_min_max(pos2(inner.left(), seam_y), pos2(inner.right(), seam_y + 1.0));
    p.rect_filled(seam, 0, BORDER);
    let light = Rect::from_min_max(pos2(inner.left(), seam.bottom()), pos2(inner.right(), seam.bottom() + 2.0));
    p.rect_filled(light, 0, Color32::from_white_alpha(26));
    p.rect_filled(Rect::from_min_max(pos2(inner.left(), inner.bottom() - 2.0), inner.max), 0, Color32::from_black_alpha(64));
    p.rect_stroke(rect, 0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

/// The screenshot behind the top of Home: dimmed, darker toward the left (where the text
/// is) and fading into the page toward the bottom.
fn backdrop_shapes(band: Rect, tex: &egui::TextureHandle) -> egui::Shape {
    let [tw, th] = tex.resolution();
    let (src, dst) = (tw as f32 / (th as f32).max(1.0), band.width() / band.height().max(1.0));
    // Cover the band, keeping the picture's upper part (skies and horizons) in view.
    let uv = if src > dst {
        let f = dst / src;
        Rect::from_min_max(pos2(0.5 - f / 2.0, 0.0), pos2(0.5 + f / 2.0, 1.0))
    } else {
        let f = src / dst;
        Rect::from_min_max(pos2(0.0, 0.2 * (1.0 - f)), pos2(1.0, 0.2 * (1.0 - f) + f))
    };
    let image = egui::Shape::image(tex.id(), band, uv, Color32::from_gray(215));
    let (nx, ny) = (12usize, 10usize);
    let mut mesh = egui::Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (fx, fy) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let s = ((fy - 0.25) / 0.75).clamp(0.0, 1.0);
            let v = 0.38 + 0.62 * s * s * (3.0 - 2.0 * s);
            let h = 0.50 * (1.0 - fx / 0.7).clamp(0.0, 1.0);
            let a = 1.0 - (1.0 - v) * (1.0 - h);
            mesh.colored_vertex(pos2(band.left() + band.width() * fx, band.top() + band.height() * fy), theme::alpha(BG, a));
        }
    }
    let w = (nx + 1) as u32;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let k = j * w + i;
            mesh.add_triangle(k, k + 1, k + w);
            mesh.add_triangle(k + 1, k + w + 1, k + w);
        }
    }
    egui::Shape::Vec(vec![image, egui::Shape::mesh(mesh)])
}
