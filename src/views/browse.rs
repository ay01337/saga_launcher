//! Mod browser and mod detail page.

use super::home::page;
use crate::app::{Action, App, View};
use crate::moddb::{self, Compat, ModDetail, ModSummary, Query, SideFilter, SortBy};
use crate::theme::{self, *};
use crate::util::{self, TextBlock};
use crate::widgets::*;
use egui::{Align, Align2, Layout, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;

fn row_h() -> f32 {
    dense(140.0, 104.0)
}

#[derive(Clone, Copy, PartialEq)]
enum InstallState {
    NoTarget,
    Installed,
    Installing,
    Available,
}

impl App {
    fn target_instance(&self) -> Option<crate::instance::Instance> {
        self.cfg.browse_target.as_ref().and_then(|id| self.instance(id)).cloned()
    }

    fn install_state(&self, target: Option<&crate::instance::Instance>, m_ids: &[String], modid: i64, installed: &std::collections::HashSet<String>) -> InstallState {
        let Some(t) = target else { return InstallState::NoTarget };
        if self.is_installing_mod(&t.id, &modid.to_string()) {
            return InstallState::Installing;
        }
        if m_ids.iter().any(|s| installed.contains(&s.to_lowercase())) || t.manifest.values().any(|e| e.moddb_modid == modid) {
            InstallState::Installed
        } else {
            InstallState::Available
        }
    }

    /// "Installing to [instance ▾]", for a right-to-left layout.
    fn target_picker(&mut self, ui: &mut Ui) {
        self.target_picker_in(ui, false);
    }

    /// The same, for a left-to-right layout.
    fn target_picker_ltr(&mut self, ui: &mut Ui) {
        self.target_picker_in(ui, true);
    }

    fn target_picker_in(&mut self, ui: &mut Ui, ltr: bool) {
        if self.instances.is_empty() {
            if Btn::primary("Create an instance").icon(icon::ADD).height(32.0).show(ui).clicked() {
                self.open_create_dialog();
            }
            return;
        }
        if ltr {
            ui.label(faint("Installing to"));
        }
        let target = self.target_instance();
        let mut sel = self.cfg.browse_target.clone();
        let text = target.as_ref().map(|t| format!("{}  ·  {}", t.name, t.game_version)).unwrap_or("Choose instance".into());
        egui::ComboBox::from_id_salt("browse-target").selected_text(text).width(260.0).show_ui(ui, |ui| {
            for i in &self.instances {
                ui.selectable_value(&mut sel, Some(i.id.clone()), format!("{}  ·  {}", i.name, i.game_version));
            }
        });
        if sel != self.cfg.browse_target {
            self.cfg.browse_target = sel;
            self.cfg.save();
            self.browse_key = None;
        }
        if !ltr {
            ui.label(faint("Installing to"));
        }
    }

    pub fn ui_browse(&mut self, ui: &mut Ui) {
        let target = self.target_instance();
        let catalog = self.catalog.clone();

        // Right-hand filter column.
        egui::Panel::right("browse-filters")
            .exact_size(250.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin { left: 0, right: 20, top: 28, bottom: 20 }))
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(0)
                    .inner_margin(egui::Margin { left: 14, right: 4, top: 12, bottom: 12 })
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        egui::ScrollArea::vertical().id_salt("filters").auto_shrink([false, false]).show(ui, |ui| {
                            // Keep content clear of the (floating) scrollbar.
                            egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 14, top: 0, bottom: 0 }).show(ui, |ui| {
                                self.ui_browse_filters(ui, target.as_ref());
                            });
                        });
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin { left: 32, right: 20, top: 28, bottom: 0 }))
            .show(ui, |ui| {
                let sub = match &catalog {
                    Some(c) => format!("{} mods on the Vintage Story ModDB", util::fmt_count(c.mods.len() as i64)),
                    None => "The Vintage Story ModDB".into(),
                };
                if ui.available_width() >= 760.0 {
                    let mut s = Strip::new(ui, PAGE_HEADER_H);
                    s.right(|ui| self.target_picker(ui));
                    s.left(|ui| ui.vertical(|ui| page_title(ui, "Browse mods", &sub)));
                } else {
                    // Narrow window: the instance picker gets its own row under the title.
                    page_title(ui, "Browse mods", &sub);
                    ui.add_space(8.0);
                    let mut s = Strip::new(ui, 36.0);
                    s.left(|ui| self.target_picker_ltr(ui));
                }
                ui.add_space(14.0);
                let before = self.browse_text.clone();
                let resp = search_box(ui, &mut self.browse_text, "Search mods, authors, tags…", ui.available_width());
                if self.browse_text != before {
                    self.browse_scroll_reset = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::F) && i.modifiers.command) {
                    resp.request_focus();
                }
                ui.add_space(12.0);

                let Some(cat) = catalog else {
                    if let Some(e) = &self.catalog_error {
                        card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            empty_state(ui, icon::ERROR, "Couldn't reach the ModDB", e);
                            ui.vertical_centered(|ui| {
                                if Btn::new("Retry").icon(icon::REFRESH).show(ui).clicked() {
                                    self.actions.push(Action::RefreshCatalog);
                                }
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(dim("Loading the ModDB catalog…"));
                        });
                    }
                    return;
                };

                // Build the query; re-run the search only when something changed.
                let compat_only = self.cfg.browse_compatible_only && target.is_some();
                let mut compat_pending = false;
                let only = if compat_only {
                    let v = target.as_ref().unwrap().game_version.clone();
                    match self.compat_for(&v) {
                        Some(set) => Some(set),
                        None => {
                            compat_pending = self.compat_loading.contains(&v);
                            None
                        }
                    }
                } else {
                    None
                };
                let q = Query {
                    text: self.browse_text.clone(),
                    sort: self.cfg.browse_sort,
                    side: self.cfg.browse_side,
                    tags: self.browse_tags.clone(),
                    author: self.browse_author.clone(),
                    only,
                    include_other: false,
                };
                if self.browse_key.as_ref() != Some(&q) {
                    self.browse_results = cat.search(&q);
                    self.browse_key = Some(q);
                }

                ui.horizontal(|ui| {
                    let n = self.browse_results.len();
                    if let Some(author) = self.browse_author.clone() {
                        if chip(ui, &format!("Mods by {author}  \u{2715}"), true).on_hover_text("Show mods by everyone").clicked() {
                            self.browse_author = None;
                            self.browse_scroll_reset = true;
                        }
                        ui.add_space(6.0);
                    }
                    ui.label(faint(format!("{} result{}", util::fmt_count(n as i64), if n == 1 { "" } else { "s" })));
                    if compat_pending {
                        ui.spinner();
                        ui.label(faint("checking compatibility…"));
                    }
                });
                ui.add_space(4.0);

                if self.browse_results.is_empty() {
                    empty_state(ui, icon::SEARCH, "No mods found", "Try a different search or fewer filters.");
                    return;
                }
                let installed = target.as_ref().map(|t| self.installed_modids(&t.id)).unwrap_or_default();
                let results = self.browse_results.clone();
                let mut sa = egui::ScrollArea::vertical().id_salt("browse-results").auto_shrink([false, false]);
                if std::mem::take(&mut self.browse_scroll_reset) {
                    sa = sa.vertical_scroll_offset(0.0);
                }
                ui.spacing_mut().item_spacing.y = 10.0;
                sa.show_rows(ui, row_h(), results.len(), |ui, range| {
                    ui.add_space(2.0);
                    for i in range {
                        let m = &cat.mods[results[i]];
                        let st = self.install_state(target.as_ref(), &m.modidstrs, m.modid, &installed);
                        self.mod_card(ui, m, st, cat.released_ts[results[i]]);
                    }
                });
            });
    }

    fn ui_browse_filters(&mut self, ui: &mut Ui, target: Option<&crate::instance::Instance>) {
        ui.add_space(2.0);
        // One width for every control, so they line up.
        let w = ui.available_width();
        if let Some(t) = target {
            ui.label(egui::RichText::new("Compatibility").font(semibold(13.0)).color(TEXT_FAINT));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let mut v = self.cfg.browse_compatible_only;
                if toggle(ui, &mut v).changed() {
                    self.cfg.browse_compatible_only = v;
                    self.cfg.save();
                    self.browse_scroll_reset = true;
                }
                ui.add(egui::Label::new(dim(format!("Only {}", t.game_version))).wrap());
            });
            ui.add_space(16.0);
        }

        ui.label(egui::RichText::new("Sort by").font(semibold(13.0)).color(TEXT_FAINT));
        ui.add_space(4.0);
        let field = dropdown_field(ui, "browse-sort", self.cfg.browse_sort.label(), w);
        dropdown_popup(&field, false, |ui| {
            for s in SortBy::ALL {
                if dropdown_option(ui, s.label(), self.cfg.browse_sort == s).clicked() && self.cfg.browse_sort != s {
                    self.cfg.browse_sort = s;
                    self.cfg.save();
                    self.browse_scroll_reset = true;
                }
            }
        });
        ui.add_space(14.0);
        ui.label(egui::RichText::new("Side").font(semibold(13.0)).color(TEXT_FAINT));
        ui.add_space(4.0);
        let sides = [SideFilter::Client, SideFilter::Any, SideFilter::Server];
        let cur = sides.iter().position(|s| *s == self.cfg.browse_side).unwrap_or(1);
        if let Some(i) = segmented_w(ui, &["Client", "Both", "Server"], cur, Some(w)) {
            self.cfg.browse_side = sides[i];
            self.cfg.save();
            self.browse_scroll_reset = true;
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Categories").font(semibold(13.0)).color(TEXT_FAINT));
            if !self.browse_tags.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link(egui::RichText::new("Clear").font(regular(12.5)).color(theme::accent())).clicked() {
                        self.browse_tags.clear();
                        self.browse_scroll_reset = true;
                    }
                });
            }
        });
        ui.add_space(4.0);
        let Some(cat) = self.catalog.clone() else { return };
        let label = match self.browse_tags.len() {
            0 => "All categories".to_string(),
            1 => capitalize(&self.browse_tags[0]),
            n => format!("{n} categories"),
        };
        let field = dropdown_field(ui, "browse-categories", &label, w);
        let opened = field.clicked();
        let mut toggled: Option<String> = None;
        dropdown_popup(&field, true, |ui| {
            ui.add_space(2.0);
            let search = search_box(ui, &mut self.tag_filter, "Search categories", ui.available_width());
            if opened {
                search.request_focus();
            }
            ui.add_space(4.0);
            let needle = self.tag_filter.trim().to_lowercase();
            let mut shown = 0;
            egui::ScrollArea::vertical().id_salt("category-list").max_height(320.0).show(ui, |ui| {
                for (tag, count) in cat.tag_counts.iter().filter(|(t, _)| needle.is_empty() || t.to_lowercase().contains(&needle)) {
                    shown += 1;
                    let on = self.browse_tags.contains(tag);
                    if check_option(ui, &capitalize(tag), Some(*count), on).clicked() {
                        toggled = Some(tag.clone());
                    }
                }
            });
            if shown == 0 {
                ui.add_space(6.0);
                ui.label(faint("  No matching categories"));
                ui.add_space(6.0);
            }
        });
        // The chosen categories stay visible under the field; clicking one removes it.
        if !self.browse_tags.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for tag in self.browse_tags.clone() {
                    if chip(ui, &format!("{}  \u{2715}", capitalize(&tag)), true).on_hover_text("Remove").clicked() {
                        toggled = Some(tag);
                    }
                }
            });
        }
        if let Some(tag) = toggled {
            if self.browse_tags.contains(&tag) {
                self.browse_tags.retain(|t| t != &tag);
            } else {
                self.browse_tags.push(tag);
            }
            self.browse_scroll_reset = true;
        }
    }

    fn mod_card(&mut self, ui: &mut Ui, m: &ModSummary, st: InstallState, released: i64) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h()), Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let t = hover_t(ui, &resp, false);
        let lit = egui::Color32::from_rgb(0xff, 0xf0, 0xc8);
        ui.painter().rect_filled(rect, 0, mix(SURFACE, lit, 0.04 * t));
        // The picture fills the left end, edge to edge.
        let inner = rect.shrink(1.0);
        let img = Rect::from_min_size(inner.min, vec2((inner.height() * 192.0 / 138.0).round(), inner.height()));
        match self.thumbs.get(ui.ctx(), &m.logo, 320) {
            Some(tex) => paint_image_cover(ui, img, &tex),
            None => paint_placeholder(ui, img, icon::PUZZLE),
        }
        let p = ui.painter();
        if t > 0.0 {
            p.rect_filled(img, 0, egui::Color32::from_white_alpha((10.0 * t) as u8));
        }
        p.rect_filled(Rect::from_min_max(pos2(img.right(), inner.top()), pos2(img.right() + 1.0, inner.bottom())), 0, BORDER);
        p.rect_filled(Rect::from_min_max(inner.min, pos2(inner.right(), inner.top() + 2.0)), 0, egui::Color32::from_white_alpha(26));
        p.rect_filled(Rect::from_min_max(pos2(inner.left(), inner.bottom() - 2.0), inner.max), 0, egui::Color32::from_black_alpha(64));
        p.rect_stroke(rect, 0, Stroke::new(1.0, BORDER), StrokeKind::Inside);

        let btn_w = dense(136.0, 112.0);
        let btn_h = dense(44.0, 34.0);
        let x = img.right() + dense(18.0, 14.0);
        let tw = (rect.right() - dense(19.0, 14.0) - btn_w - 24.0 - x).max(100.0);

        // Name and author on one line, sharing a baseline.
        let (title_px, by_px) = (dense(19.0, 16.5), dense(15.0, 13.5));
        let name = layout_trunc(ui, &m.name, bold(title_px), TEXT, tw * 0.72, 1);
        let name_w = name.size().x;
        let ny = rect.top() + dense(13.0, 8.0);
        let by = layout_trunc(ui, &format!("by {}", m.author), regular(by_px), TEXT_FAINT, (tw - name_w - 10.0).max(10.0), 1);
        let by_pos = pos2(x + name_w + 10.0, ny + 1.011 * (title_px - by_px));
        let by_rect = Rect::from_min_size(by_pos, by.size());
        // The author's name is a link inside the (clickable) card.
        let on_author = resp.hovered() && ui.rect_contains_pointer(by_rect);
        let by_col = if on_author { TEXT } else { TEXT_FAINT };
        let p = ui.painter();
        shadow_galley(p, by_pos, by, by_col);
        if on_author {
            let y = by_rect.bottom() - 2.0;
            p.line_segment([pos2(by_rect.left() + 18.0, y), pos2(by_rect.right(), y)], Stroke::new(1.0, by_col));
        }
        shadow_galley(p, pos2(x, ny), name, TEXT);
        let author_clicked = resp.clicked() && resp.interact_pointer_pos().is_some_and(|p| by_rect.contains(p));
        // Summary: two lines with room between them (one in compact mode).
        let rows = if compact() { 1 } else { 2 };
        let mut job = egui::text::LayoutJob::single_section(
            m.summary.clone(),
            egui::TextFormat { font_id: semibold(dense(14.0, 13.0)), color: TEXT_DIM, line_height: Some(dense(22.0, 18.0)), ..Default::default() },
        );
        job.wrap = egui::text::TextWrapping { max_width: tw, max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
        let summary = ui.painter().layout_job(job);
        shadow_galley(ui.painter(), pos2(x, ny + dense(32.0, 26.0)), summary, TEXT_DIM);

        // Downloads, follows and last update along the bottom.
        let y = rect.bottom() - dense(37.0, 20.0);
        let mut cx = x;
        let p = ui.painter();
        for (ic, s) in [
            (icon::DOWNLOAD, util::fmt_count(m.downloads)),
            (icon::HEART, util::fmt_count(m.follows)),
            (icon::CLOCK, util::fmt_ago(released)),
        ] {
            let ir = shadow_text(p, pos2(cx, y), Align2::LEFT_CENTER, ic, icons(dense(14.0, 12.5)), TEXT_FAINT);
            let r = shadow_text(p, pos2(ir.right() + 6.0, y), Align2::LEFT_CENTER, s, regular(dense(15.0, 13.5)), TEXT_FAINT);
            cx = r.right() + 20.0;
        }
        if (m.side == "client" || m.side == "server") && cx < x + tw - 70.0 {
            let label = if m.side == "client" { "Client only" } else { "Server only" };
            paint_pill(ui, pos2(cx - 4.0, y), label, theme::accent(), theme::accent_soft());
        }

        // Install button
        let br = Rect::from_min_size(pos2(rect.right() - dense(19.0, 14.0) - btn_w, rect.center().y - btn_h / 2.0), vec2(btn_w, btn_h));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(br).layout(Layout::right_to_left(Align::Center)));
        let btn_clicked = match st {
            InstallState::Installed => {
                Btn::new("Installed").icon(icon::CHECK).height(btn_h).min_width(btn_w).enabled(false).show(&mut child);
                false
            }
            InstallState::Installing => {
                Btn::new("Installing…").height(btn_h).min_width(btn_w).enabled(false).show(&mut child);
                false
            }
            InstallState::NoTarget => false,
            InstallState::Available => Btn::primary("Install").icon(icon::DOWNLOAD).height(btn_h).min_width(btn_w).show(&mut child).clicked(),
        };
        if author_clicked {
            self.actions.push(Action::ShowAuthor(m.author.clone()));
        } else if btn_clicked {
            if let Some(t) = &self.cfg.browse_target {
                self.actions.push(Action::InstallMod { instance: t.clone(), mod_key: m.modid.to_string(), release: None });
            }
        } else {
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let resp = if on_author { resp.on_hover_text(format!("All mods by {}", m.author)) } else { resp };
            if resp.clicked() {
                self.actions.push(Action::Navigate(View::Mod(m.modid.to_string())));
            }
        }
    }

    // ---- Mod detail ---------------------------------------------------------------

    pub fn ui_mod_detail(&mut self, ui: &mut Ui, key: &str) {
        let summary = self
            .catalog
            .as_ref()
            .and_then(|c| key.parse::<i64>().ok().and_then(|id| c.by_modid(id)).or_else(|| c.by_modidstr(key)))
            .cloned();
        let detail = self.detail(key);
        let error = self.details_error.get(key).cloned();
        let target = self.target_instance();

        page(ui, &format!("mod-{key}"), |ui| {
            if Btn::ghost("Back").icon(icon::BACK).height(30.0).show(ui).clicked() {
                self.actions.push(Action::Back);
            }
            ui.add_space(8.0);
            let Some(d) = detail else {
                if let Some(e) = error {
                    empty_state(ui, icon::ERROR, "Couldn't load this mod", &e);
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(dim("Loading…"));
                    });
                }
                return;
            };
            self.mod_header(ui, &d, summary.as_ref(), target.as_ref());
            ui.add_space(16.0);

            let labels = vec![
                "Description".to_string(),
                format!("Versions  {}", d.releases.len()),
                format!("Gallery  {}", d.screenshots.len()),
            ];
            if let Some(i) = tabs(ui, "mod-tabs", &labels, self.detail_tab) {
                self.detail_tab = i;
            }
            match self.detail_tab {
                0 => self.mod_description(ui, &d),
                1 => self.mod_versions(ui, &d, target.as_ref()),
                _ => self.mod_gallery(ui, &d),
            }
        });
    }

    fn mod_header(&mut self, ui: &mut Ui, d: &Arc<ModDetail>, summary: Option<&ModSummary>, target: Option<&crate::instance::Instance>) {
        let logo = if d.logofile.is_empty() { summary.map(|s| s.logo.clone()).unwrap_or_default() } else { d.logofile.clone() };
        let installed = target.map(|t| self.installed_modids(&t.id)).unwrap_or_default();
        let ids: Vec<String> = summary.map(|s| s.modidstrs.clone()).unwrap_or_else(|| vec![d.primary_modidstr()]);
        let st = self.install_state(target, &ids, d.modid, &installed);
        let best = target.and_then(|t| moddb::best_release(&d.releases, &t.game_version, self.cfg.allow_prerelease_mods).map(|(r, c)| (r.clone(), c)));

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(208.0, 130.0), Sense::hover());
            match self.thumbs.get(ui.ctx(), &logo, 480) {
                Some(tex) => paint_cover(ui, rect, &tex),
                None => paint_placeholder(ui, rect, icon::PUZZLE),
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 260.0).max(240.0));
                ui.label(egui::RichText::new(&d.name).font(bold(28.0)).color(TEXT));
                let by = ui.add(
                    egui::Label::new(egui::RichText::new(format!("by {}", d.author)).color(TEXT_DIM).font(regular(14.0)))
                        .sense(Sense::click()),
                );
                if by.hovered() {
                    let r = by.rect;
                    ui.painter().line_segment([pos2(r.left() + 18.0, r.bottom() - 1.0), pos2(r.right(), r.bottom() - 1.0)], Stroke::new(1.0, TEXT_DIM));
                }
                if by.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("All mods by {}", d.author)).clicked() {
                    self.actions.push(Action::ShowAuthor(d.author.clone()));
                }
                if let Some(s) = summary {
                    if !s.summary.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(&s.summary).color(TEXT_DIM).font(regular(14.0))).wrap());
                    }
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    stat(ui, icon::DOWNLOAD, &format!("{} downloads", util::fmt_count(d.downloads)), TEXT_DIM);
                    ui.add_space(6.0);
                    stat(ui, icon::HEART, &format!("{} follows", util::fmt_count(d.follows)), TEXT_DIM);
                    ui.add_space(6.0);
                    stat(ui, icon::CLOCK, &format!("Updated {}", util::fmt_ago(util::parse_api_date(&d.lastreleased))), TEXT_DIM);
                    ui.add_space(6.0);
                    if !d.side.is_empty() {
                        badge(ui, &format!("{} side", capitalize(&d.side)), theme::accent(), theme::accent_soft());
                    }
                    for t in &d.tags {
                        tag(ui, t);
                    }
                });
            });
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                match st {
                    InstallState::Installed => {
                        Btn::new("Installed").icon(icon::CHECK).height(42.0).min_width(200.0).enabled(false).show(ui);
                    }
                    InstallState::Installing => {
                        Btn::new("Installing…").height(42.0).min_width(200.0).enabled(false).show(ui);
                    }
                    InstallState::NoTarget => {
                        if Btn::primary("Create an instance").icon(icon::ADD).height(42.0).min_width(200.0).show(ui).clicked() {
                            self.open_create_dialog();
                        }
                    }
                    InstallState::Available => {
                        let label = format!("Install to {}", target.map(|t| t.name.as_str()).unwrap_or(""));
                        let label: String = if label.chars().count() > 26 { format!("{}…", label.chars().take(25).collect::<String>()) } else { label };
                        if Btn::primary(&label).icon(icon::DOWNLOAD).height(42.0).min_width(200.0).enabled(best.is_some()).show(ui).clicked() {
                            if let Some(t) = target {
                                self.actions.push(Action::InstallMod { instance: t.id.clone(), mod_key: d.modid.to_string(), release: None });
                            }
                        }
                    }
                }
                // Which version is in the target instance, if any.
                let have = target.and_then(|t| {
                    let file = t.manifest.iter().find(|(_, e)| e.moddb_modid == d.modid).map(|(f, _)| f.clone());
                    self.mods.get(&t.id).and_then(|v| {
                        v.iter()
                            .find(|m| Some(&m.file) == file.as_ref() || d.releases.iter().any(|r| r.modidstr.eq_ignore_ascii_case(&m.info.modid)))
                            .map(|m| m.info.version.clone())
                    })
                });
                if let (Some(t), Some(v), InstallState::Installed) = (target, &have, st) {
                    let newer = best.as_ref().is_some_and(|(r, _)| util::cmp_versions(&r.modversion, v) == std::cmp::Ordering::Greater);
                    let txt = if newer {
                        format!("v{v} installed · v{} available", best.as_ref().unwrap().0.modversion)
                    } else {
                        format!("v{v} installed in {}", t.name)
                    };
                    ui.label(egui::RichText::new(txt).font(regular(12.5)).color(if newer { theme::accent() } else { TEXT_FAINT }));
                } else if let Some(t) = target {
                    let (txt, col) = match &best {
                        Some((r, Compat::Exact)) => (format!("v{} for {}", r.modversion, t.game_version), TEXT_FAINT),
                        Some((r, _)) => (format!("v{} (made for {})", r.modversion, r.version_range()), WARN),
                        None => (format!("No release for {}", t.game_version), WARN),
                    };
                    ui.label(egui::RichText::new(txt).font(regular(12.5)).color(col));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, icon::OPEN_EXT, "Open on the ModDB").clicked() {
                            self.actions.push(Action::OpenUrl(d.page_url()));
                        }
                        for (url, ic, tip) in [
                            (&d.sourcecodeurl, icon::CODE, "Source code"),
                            (&d.issuetrackerurl, icon::BUG, "Issue tracker"),
                            (&d.wikiurl, icon::DOC, "Wiki"),
                            (&d.homepageurl, icon::GLOBE, "Homepage"),
                        ] {
                            if !url.is_empty() && icon_button(ui, ic, tip).clicked() {
                                self.actions.push(Action::OpenUrl(url.clone()));
                            }
                        }
                    });
                });
            });
        });
    }

    fn mod_description(&mut self, ui: &mut Ui, d: &ModDetail) {
        let id = egui::Id::unique(("desc-blocks", d.modid));
        let blocks: Arc<Vec<TextBlock>> = ui.data_mut(|m| m.get_temp(id)).unwrap_or_else(|| {
            let b = Arc::new(util::html_to_blocks(&d.text));
            ui.data_mut(|m| m.insert_temp(id, b.clone()));
            b
        });
        card().inner_margin(24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_max_width(ui.available_width().min(900.0));
            if blocks.is_empty() {
                ui.label(dim("No description."));
            }
            ui.spacing_mut().item_spacing.y = 8.0;
            for b in blocks.iter() {
                match b {
                    TextBlock::Heading(t) => {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(egui::RichText::new(t).font(bold(18.0)).color(TEXT)).wrap());
                    }
                    TextBlock::Para(t) => {
                        ui.add(egui::Label::new(egui::RichText::new(t).font(regular(14.5)).color(TEXT_DIM)).wrap());
                    }
                    TextBlock::Bullet(t) => {
                        ui.horizontal_top(|ui| {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("•").color(theme::accent()).font(bold(14.5)));
                            ui.add(egui::Label::new(egui::RichText::new(t).font(regular(14.5)).color(TEXT_DIM)).wrap());
                        });
                    }
                    TextBlock::Quote(t) => {
                        egui::Frame::new().fill(SURFACE_HI).corner_radius(0).inner_margin(12).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(egui::RichText::new(t).font(regular(14.0)).italics().color(TEXT_DIM)).wrap());
                        });
                    }
                }
            }
        });
    }

    fn mod_versions(&mut self, ui: &mut Ui, d: &ModDetail, target: Option<&crate::instance::Instance>) {
        let mut releases = d.releases.clone();
        releases.sort_by(|a, b| b.created.cmp(&a.created));
        let open_id = egui::Id::unique(("open-release", d.modid));
        let mut open: Option<i64> = ui.data(|m| m.get_temp(open_id)).unwrap_or(None);
        let installing = target.is_some_and(|t| self.is_installing_mod(&t.id, &d.modid.to_string()));
        let installed_version = target.and_then(|t| {
            self.mods.get(&t.id).and_then(|v| {
                let ids: Vec<String> = releases.iter().map(|r| r.modidstr.to_lowercase()).collect();
                v.iter().find(|m| ids.contains(&m.info.modid.to_lowercase())).map(|m| m.info.version.clone())
            })
        });
        for r in releases.iter().take(60) {
            let compatible = target.is_some_and(|t| r.supports(&t.game_version));
            egui::Frame::new()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0, if compatible { theme::alpha(theme::accent(), 0.35) } else { BORDER }))
                .corner_radius(0)
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.label(strong(format!("v{}", r.modversion), 15.0));
                                if util::is_prerelease(&r.modversion) {
                                    badge(ui, "pre-release", WARN, theme::alpha(WARN, 0.14));
                                }
                                if compatible {
                                    badge(ui, "compatible", theme::accent(), theme::accent_soft());
                                }
                                if installed_version.as_deref() == Some(r.modversion.as_str()) {
                                    badge(ui, "installed", SUCCESS, theme::alpha(SUCCESS, 0.14));
                                }
                            });
                            ui.label(faint(format!(
                                "Vintage Story {}  ·  {}  ·  {} downloads",
                                r.version_range(),
                                r.created.split(' ').next().unwrap_or(""),
                                util::fmt_count(r.downloads)
                            )));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(t) = target {
                                if Btn::new("Install").icon(icon::DOWNLOAD).height(32.0).enabled(!installing).show(ui).clicked() {
                                    self.actions.push(Action::InstallMod {
                                        instance: t.id.clone(),
                                        mod_key: d.modid.to_string(),
                                        release: Some(r.releaseid),
                                    });
                                }
                            }
                            if !r.changelog.is_empty() {
                                let is_open = open == Some(r.releaseid);
                                if Btn::ghost(if is_open { "Hide changes" } else { "Changelog" }).height(32.0).show(ui).clicked() {
                                    open = if is_open { None } else { Some(r.releaseid) };
                                }
                            }
                        });
                    });
                    if open == Some(r.releaseid) {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(egui::RichText::new(util::html_to_text(&r.changelog)).color(TEXT_DIM).font(regular(13.5))).wrap());
                    }
                });
            ui.add_space(2.0);
        }
        if releases.len() > 60 {
            ui.label(faint(format!("{} older releases on the ModDB", releases.len() - 60)));
        }
        ui.data_mut(|m| m.insert_temp(open_id, open));
    }

    fn mod_gallery(&mut self, ui: &mut Ui, d: &ModDetail) {
        if d.screenshots.is_empty() {
            empty_state(ui, icon::COLOR, "No screenshots", "This mod has no gallery images.");
            return;
        }
        let gap = 12.0;
        let avail = ui.available_width();
        let cols = ((avail + gap) / (360.0 + gap)).floor().clamp(1.0, 4.0) as usize;
        let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
        let h = w * 9.0 / 16.0;
        for row in d.screenshots.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for s in row {
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    if ui.is_rect_visible(rect) {
                        match self.thumbs.get(ui.ctx(), &s.mainfile, 720) {
                            Some(tex) => paint_cover(ui, rect, &tex),
                            None => paint_placeholder(ui, rect, icon::COLOR),
                        }
                        let t = hover_t(ui, &resp, false);
                        ui.painter().rect_stroke(rect, 0, Stroke::new(1.5, theme::alpha(theme::accent(), t)), StrokeKind::Inside);
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open full size").clicked() {
                        self.actions.push(Action::OpenUrl(s.mainfile.clone()));
                    }
                }
            });
            ui.add_space(gap - 8.0);
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Paints a small pill at `pos` (left-center) and returns its right edge.
fn paint_pill(ui: &Ui, pos: egui::Pos2, text: &str, fg: egui::Color32, bg: egui::Color32) -> f32 {
    let g = ui.painter().layout_no_wrap(text.to_string(), semibold(11.0), fg);
    let r = Rect::from_min_size(pos2(pos.x, pos.y - 9.5), vec2(g.size().x + 14.0, 19.0));
    ui.painter().rect_filled(r, 0, bg);
    ui.painter().galley(r.center() - g.size() / 2.0, g, fg);
    r.right()
}
