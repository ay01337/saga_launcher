//! The instance page: header + Mods / Worlds / Logs / Settings tabs.

use super::home::page;
use crate::app::{Action, App, Dialog, InstTab, TaskKind, View};
use crate::instance::{self, Instance, LocalMod};
use crate::theme::{self, *};
use crate::util;
use crate::widgets::*;
use egui::{Align, Align2, Layout, Rect, Sense, Stroke, Ui, pos2, vec2};

impl App {
    pub fn ui_instance(&mut self, ui: &mut Ui, id: &str) {
        let Some(inst) = self.instance(id).cloned() else {
            page(ui, "missing", |ui| empty_state(ui, icon::WARNING, "Instance not found", "It may have been deleted."));
            return;
        };
        page(ui, &format!("inst-{id}"), |ui| {
            self.instance_header(ui, &inst);
            ui.add_space(18.0);
            let n_mods = self.mods.get(id).map(|v| v.len()).unwrap_or(0);
            let n_worlds = self.worlds.get(id).map(|v| v.len()).unwrap_or(0);
            let labels = vec![
                format!("Mods  {n_mods}"),
                format!("Worlds  {n_worlds}"),
                "Logs".to_string(),
                "Settings".to_string(),
            ];
            let tabs_list = [InstTab::Mods, InstTab::Worlds, InstTab::Logs, InstTab::Settings];
            let cur = tabs_list.iter().position(|t| *t == self.inst_tab).unwrap_or(0);
            if let Some(i) = tabs(ui, "inst-tabs", &labels, cur) {
                self.inst_tab = tabs_list[i];
            }
            match self.inst_tab {
                InstTab::Mods => self.inst_mods(ui, &inst),
                InstTab::Worlds => self.inst_worlds(ui, &inst),
                InstTab::Logs => self.inst_logs(ui, &inst),
                InstTab::Settings => self.inst_settings(ui, &inst),
            }
        });
    }

    fn instance_header(&mut self, ui: &mut Ui, inst: &Instance) {
        let running = self.running.get(&inst.id).map(|r| r.started.elapsed().as_secs());
        let installed = self.install_for(&inst.game_version).is_some();
        let installing = self.task_for(&TaskKind::InstallGame { version: inst.game_version.clone() }).map(|t| (t.detail.clone(), t.progress));
        let av_s = dense(88.0, 60.0);
        let mut strip = Strip::new(ui, av_s);
        strip.right(|ui| {
                let more = Btn::new("").icon(icon::MORE).height(44.0).show(ui).on_hover_text("More");
                egui::Popup::menu(&more).show(|ui| {
                    ui.set_min_width(200.0);
                    if menu_item(ui, icon::COPY, "Duplicate") {
                        self.actions.push(Action::DuplicateInstance(inst.id.clone()));
                    }
                    if menu_item(ui, icon::DOC, "Copy mod list") {
                        let list = self
                            .mods
                            .get(&inst.id)
                            .map(|v| {
                                v.iter()
                                    .filter(|m| m.enabled)
                                    .map(|m| format!("{}@{}", m.info.modid, m.info.version))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .unwrap_or_default();
                        ui.ctx().copy_text(list);
                        self.actions.push(Action::Toast(crate::app::ToastKind::Info, "Mod list copied".into(), String::new()));
                    }
                    if menu_item(ui, icon::FOLDER, "Open instance folder") {
                        self.actions.push(Action::OpenPath(inst.dir()));
                    }
                    ui.separator();
                    if menu_item(ui, icon::DELETE, "Delete instance…") {
                        self.dialog = Some(Dialog::ConfirmDeleteInstance(inst.id.clone()));
                    }
                });
                if Btn::new("").icon(icon::FOLDER).height(44.0).show(ui).on_hover_text("Open data folder").clicked() {
                    self.actions.push(Action::OpenPath(inst.data_dir()));
                }
                ui.add_space(4.0);
                if let Some(secs) = running {
                    if Btn::danger(&format!("Stop  ·  {}", util::fmt_duration(secs))).icon(icon::STOP).height(44.0).min_width(150.0).show(ui).clicked() {
                        self.actions.push(Action::Stop(inst.id.clone()));
                    }
                } else if let Some((detail, prog)) = &installing {
                    let pending = self.pending_launch.contains(&inst.id);
                    let tip = if pending { "Cancel startup" } else { "Cancel install" };
                    if Btn::new("").icon(icon::CLOSE).height(44.0).show(ui).on_hover_text(tip).clicked() {
                        if pending {
                            self.actions.push(Action::CancelLaunch(inst.id.clone()));
                        } else if let Some(t) = self.task_for(&TaskKind::InstallGame { version: inst.game_version.clone() }) {
                            self.actions.push(Action::CancelTask(t.id));
                        }
                    }
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        ui.label(faint(detail.clone()));
                        progress(ui, *prog, 220.0, 6.0);
                    });
                } else {
                    let label = if installed { "Play" } else { "Install & Play" };
                    if Btn::primary(label).icon(icon::PLAY).height(44.0).min_width(140.0).show(ui).clicked() {
                        self.actions.push(Action::Launch(inst.id.clone()));
                    }
                }
        });
        strip.left(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(av_s, av_s), Sense::hover());
            let pic = inst.icon_key().and_then(|k| self.thumbs.get(ui.ctx(), &k, 256));
            paint_badge(ui, rect, inst.color, &inst.initials(), pic.as_ref(), 1.0);
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                let name = layout_trunc(ui, &inst.name, bold(dense(28.0, 22.0)), TEXT, ui.available_width(), 1);
                ui.label(name);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    badge(ui, &format!("Vintage Story {}", inst.game_version), theme::accent(), theme::accent_soft());
                    if !installed && installing.is_none() {
                        badge(ui, "Not installed yet", WARN, theme::alpha(WARN, 0.14));
                    }
                    let n = self.mods.get(&inst.id).map(|v| v.iter().filter(|m| m.enabled).count()).unwrap_or(0);
                    ui.add_space(4.0);
                    stat(ui, icon::PUZZLE, &format!("{n} active mods"), TEXT_DIM);
                    ui.add_space(6.0);
                    let played = if inst.playtime_secs > 0 { format!("{} played", util::fmt_duration(inst.playtime_secs)) } else { "Not played yet".to_string() };
                    stat(ui, icon::CLOCK, &played, TEXT_DIM);
                    if inst.last_played > 0 {
                        ui.add_space(6.0);
                        stat(ui, icon::CALENDAR, &format!("Last played {}", util::fmt_ago(inst.last_played)), TEXT_DIM);
                    }
                });
            });
        });
    }

    // ---- Mods tab ------------------------------------------------------------------

    fn inst_mods(&mut self, ui: &mut Ui, inst: &Instance) {
        let id = inst.id.clone();
        let mods = self.mods.get(&id).cloned().unwrap_or_default();
        let updates = self.updates.get(&id).cloned().unwrap_or_default();
        let checking = self.task_for(&TaskKind::CheckUpdates { instance: id.clone() }).is_some();

        let mut s = Strip::new(ui, dense(CONTROL_H, 30.0));
        s.right(|ui| {
            if Btn::primary("Add mods").icon(icon::ADD).show(ui).clicked() {
                self.cfg.browse_target = Some(id.clone());
                self.cfg.save();
                self.actions.push(Action::Navigate(View::Browse));
            }
            if Btn::new("").icon(icon::IMPORT).show(ui).on_hover_text("Add mod files from disk (or drag & drop them here)").clicked() {
                self.actions.push(Action::PickModFiles(id.clone()));
            }
            if !updates.is_empty() {
                let label = format!("Update all ({})", updates.len());
                if Btn::new(&label).kind(Kind::Success).icon(icon::DOWNLOAD).show(ui).clicked() {
                    self.actions.push(Action::UpdateAll(id.clone()));
                }
            }
            let label = if checking { "Checking…" } else { "Check for updates" };
            if Btn::new(label).icon(icon::REFRESH).enabled(!checking && !mods.is_empty()).show(ui).clicked() {
                self.actions.push(Action::CheckUpdates(id.clone()));
            }
        });
        let sort_w = 160.0;
        let w = (s.left_width() - sort_w - 8.0).clamp(160.0, 420.0);
        let mut sort = self.cfg.mod_sort;
        s.left(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            search_box(ui, &mut self.mod_filter, "Filter installed mods", w);
            ui.add_space(8.0);
            let field = dropdown_field(ui, "mod-sort", &format!("Sort: {}", sort.label()), sort_w);
            dropdown_popup(&field, false, |ui| {
                for o in crate::config::ModSort::ALL {
                    if dropdown_option(ui, o.label(), sort == o).clicked() {
                        sort = o;
                    }
                }
            });
        });
        if sort != self.cfg.mod_sort {
            self.cfg.mod_sort = sort;
            self.cfg.save();
        }
        ui.add_space(12.0);

        if mods.is_empty() {
            if self.scanning.contains(&id) {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(dim("Reading mods…"));
                });
            } else {
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    empty_state(
                        ui,
                        icon::PUZZLE,
                        "No mods yet",
                        "Find mods in Browse mods, or drag .zip files onto this window.",
                    );
                    ui.vertical_centered(|ui| {
                        if Btn::primary("Browse mods").icon(icon::SEARCH).show(ui).clicked() {
                            self.cfg.browse_target = Some(id.clone());
                            self.actions.push(Action::Navigate(View::Browse));
                        }
                    });
                    ui.add_space(12.0);
                });
            }
            return;
        }

        let filter = self.mod_filter.to_lowercase();
        let mut shown: Vec<&LocalMod> = mods
            .iter()
            .filter(|m| {
                filter.is_empty()
                    || m.display_name().to_lowercase().contains(&filter)
                    || m.info.modid.to_lowercase().contains(&filter)
                    || m.info.authors.iter().any(|a| a.to_lowercase().contains(&filter))
            })
            .collect();
        {
            use crate::config::ModSort;
            let added = |m: &LocalMod| inst.manifest.get(&m.file).map(|e| e.added).filter(|a| *a > 0).unwrap_or(m.created);
            let name = |m: &LocalMod| m.display_name().to_lowercase();
            match self.cfg.mod_sort {
                ModSort::Recent => shown.sort_by(|a, b| added(b).cmp(&added(a)).then_with(|| name(a).cmp(&name(b)))),
                // The file's last write: the download time for mods the launcher fetched, the
                // build time of the mod for files that were copied in.
                ModSort::Updated => shown.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| name(a).cmp(&name(b)))),
                ModSort::Name => shown.sort_by_key(|m| name(m)),
                ModSort::Size => shown.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| name(a).cmp(&name(b)))),
            }
        }
        let needed_by = instance::required_by(&mods);
        let enabled = mods.iter().filter(|m| m.enabled).count();
        ui.label(faint(format!("{} mods · {} enabled · {}", mods.len(), enabled, util::fmt_bytes(mods.iter().map(|m| m.size).sum()))));
        ui.add_space(4.0);

        // Dependency problems: missing, disabled or too old.
        let problems = instance::dependency_problems(&mods);
        if !problems.is_empty() {
            let busy = self.task_for(&TaskKind::InstallDeps { instance: id.clone() }).is_some();
            let fixable = problems.iter().any(|p| !matches!(p.issue, instance::DepIssue::Disabled(_)));
            egui::Frame::new()
                .fill(theme::alpha(WARN, 0.08))
                .stroke(Stroke::new(1.0, theme::alpha(WARN, 0.35)))
                .corner_radius(0)
                .inner_margin(egui::Margin { left: 14, right: 12, top: 10, bottom: 10 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    // Every line is a fixed-height row with its text and button centred on it,
                    // and all buttons share the right edge.
                    const ROW: f32 = 30.0;
                    const INDENT: f32 = 26.0;
                    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                    ui.painter().text(pos2(head.left(), head.center().y), Align2::LEFT_CENTER, icon::WARNING, icons(16.0), WARN);
                    ui.painter().text(pos2(head.left() + INDENT, head.center().y), Align2::LEFT_CENTER, "Dependency problems", semibold(14.0), TEXT);
                    if fixable {
                        let btn = Rect::from_min_max(pos2(head.right() - 160.0, head.top()), head.max);
                        ui.scope_builder(egui::UiBuilder::new().max_rect(btn).layout(Layout::right_to_left(Align::Center)), |ui| {
                            if Btn::primary(if busy { "Installing…" } else { "Fix all" })
                                .icon(icon::DOWNLOAD)
                                .height(28.0)
                                .enabled(!busy)
                                .show(ui)
                                .clicked()
                            {
                                self.actions.push(Action::InstallDependencies { instance: id.clone(), only: None });
                            }
                        });
                    }
                    for p in &problems {
                        let name = self.dep_name(&p.modid);
                        let need = if p.min.is_empty() || p.min == "*" { name } else { format!("{name} {}+", p.min) };
                        let what = match &p.issue {
                            instance::DepIssue::Missing => format!("{need} is missing"),
                            instance::DepIssue::Disabled(_) => format!("{need} is disabled"),
                            instance::DepIssue::Outdated { have } => format!("{need} is needed, {have} installed"),
                        };
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                        let text_w = r.width() - INDENT - 100.0;
                        let g = layout_trunc(ui, &format!("{what}  ·  required by {}", p.needed_by), regular(13.0), TEXT_DIM, text_w, 1);
                        ui.painter().galley(pos2(r.left() + INDENT, r.center().y - g.size().y / 2.0), g, TEXT_DIM);
                        let btn = Rect::from_min_max(pos2(r.right() - 100.0, r.top()), r.max);
                        ui.scope_builder(egui::UiBuilder::new().max_rect(btn).layout(Layout::right_to_left(Align::Center)), |ui| match &p.issue {
                            instance::DepIssue::Disabled(file) => {
                                if Btn::new("Enable").height(26.0).show(ui).clicked() {
                                    self.actions.push(Action::ToggleMod { instance: id.clone(), file: file.clone() });
                                }
                            }
                            issue => {
                                let label = if matches!(issue, instance::DepIssue::Missing) { "Install" } else { "Update" };
                                if Btn::new(label).height(26.0).enabled(!busy).show(ui).clicked() {
                                    self.actions.push(Action::InstallDependencies {
                                        instance: id.clone(),
                                        only: Some(vec![p.needed_by_file.clone()]),
                                    });
                                }
                            }
                        });
                    }
                });
            ui.add_space(8.0);
        }

        for m in shown {
            let by = needed_by.get(&m.info.modid.to_lowercase()).map(|v| v.as_slice()).unwrap_or(&[]);
            self.mod_row(ui, inst, m, updates.get(&m.file), by);
        }
    }

    fn mod_row(&mut self, ui: &mut Ui, inst: &Instance, m: &LocalMod, update: Option<&crate::jobs::UpdateInfo>, needed_by: &[String]) {
        let h = dense(64.0, 46.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let t = hover_t(ui, &resp, false);
        let p = ui.painter();
        raised(p, rect, mix(SURFACE_HI, RAISED_HI, t * 0.4), mix(SURFACE, RAISED, t * 0.4), 0.45 + 0.3 * t, 1.0);
        let catalog_entry = self.catalog.as_ref().and_then(|c| c.by_modidstr(&m.info.modid).cloned());
        let manifest = inst.manifest.get(&m.file).cloned();

        // Icon: embedded modicon.png, else the ModDB logo.
        let icon_s = dense(40.0, 30.0);
        let icon_rect = Rect::from_min_size(rect.min + vec2(12.0, (h - icon_s) / 2.0), vec2(icon_s, icon_s));
        let tex = m
            .icon_key()
            .and_then(|k| self.thumbs.get(ui.ctx(), &k, 96))
            .or_else(|| catalog_entry.as_ref().and_then(|c| self.thumbs.get(ui.ctx(), &c.logo, 160)));
        match tex {
            Some(tex) => paint_cover(ui, icon_rect, &tex),
            None => paint_placeholder(ui, icon_rect, icon::PUZZLE),
        }
        if !m.enabled {
            ui.painter().rect_filled(icon_rect, 0, theme::alpha(BG, 0.55));
        }

        let text_x = icon_rect.right() + 14.0;
        let right_w = 250.0;
        let tw = (rect.right() - right_w - text_x).max(80.0);
        let name_col = if m.enabled { TEXT } else { TEXT_FAINT };
        let name = layout_trunc(ui, m.display_name(), semibold(14.5), name_col, tw, 1);
        let name_w = name.size().x;
        ui.painter().galley(pos2(text_x, rect.center().y - 19.0), name, name_col);
        let ver = if m.info.version.is_empty() { String::new() } else { format!("v{}", m.info.version) };
        ui.painter().text(pos2(text_x + name_w + 8.0, rect.center().y - 9.5), Align2::LEFT_CENTER, &ver, regular(12.5), TEXT_FAINT);

        let mut sub = vec![];
        if !m.info.authors.is_empty() {
            sub.push(format!("by {}", m.info.authors.join(", ")));
        }
        let is_dep = manifest.as_ref().is_some_and(|e| e.dependency);
        if !needed_by.is_empty() {
            let mut names = needed_by.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
            if needed_by.len() > 2 {
                names.push_str(&format!(" +{}", needed_by.len() - 2));
            }
            sub.push(format!("needed by {names}"));
        } else if is_dep {
            sub.push("unused dependency".into());
        }
        sub.push(m.file.clone());
        let sub = layout_trunc(ui, &sub.join("  ·  "), regular(12.5), TEXT_FAINT, tw, 1);
        let sub_rect = Rect::from_min_size(pos2(text_x, rect.center().y + 3.0), sub.size());
        ui.painter().galley(sub_rect.min, sub, TEXT_FAINT);
        if ui.rect_contains_pointer(sub_rect) {
            if !needed_by.is_empty() {
                resp.clone().on_hover_ui_at_pointer(|ui| {
                    ui.label(egui::RichText::new(format!("Needed by {} mod{}", needed_by.len(), if needed_by.len() == 1 { "" } else { "s" })).font(semibold(13.0)).color(TEXT));
                    for n in needed_by {
                        ui.label(format!("• {n}"));
                    }
                });
            } else if is_dep {
                resp.clone().on_hover_text_at_pointer("Installed as a dependency, but no installed mod needs it anymore.");
            }
        }

        // Right side controls.
        let mut clicked_control = false;
        let ctrl_rect = Rect::from_min_max(pos2(rect.right() - right_w, rect.top()), rect.max).shrink2(vec2(12.0, 0.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ctrl_rect).layout(Layout::right_to_left(Align::Center)));
        child.spacing_mut().item_spacing.x = 6.0;
        if icon_button(&mut child, icon::DELETE, "Remove mod").clicked() {
            clicked_control = true;
            self.confirm_remove_mod(&inst.id, &m.file);
        }
        let mut on = m.enabled;
        if toggle(&mut child, &mut on).on_hover_text(if m.enabled { "Disable" } else { "Enable" }).changed() {
            clicked_control = true;
            self.actions.push(Action::ToggleMod { instance: inst.id.clone(), file: m.file.clone() });
        }
        child.add_space(6.0);
        if let Some(u) = update {
            let key = manifest.as_ref().filter(|e| e.moddb_modid > 0).map(|e| e.moddb_modid.to_string()).unwrap_or(u.modid.clone());
            let installing = self.is_installing_mod(&inst.id, &key);
            let label = if installing { "Updating…".to_string() } else { format!("Update to {}", u.latest) };
            if Btn::new(&label).kind(Kind::Success).icon(icon::DOWNLOAD).height(30.0).enabled(!installing).show(&mut child).clicked() {
                clicked_control = true;
                self.actions.push(Action::InstallMod { instance: inst.id.clone(), mod_key: key, release: Some(u.releaseid) });
            }
        }

        if !clicked_control {
            let target = manifest
                .as_ref()
                .filter(|e| e.moddb_modid > 0)
                .map(|e| e.moddb_modid.to_string())
                .or(catalog_entry.map(|c| c.modid.to_string()));
            let resp = if target.is_some() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
            if resp.clicked() {
                if let Some(t) = target {
                    self.actions.push(Action::Navigate(View::Mod(t)));
                }
            }
        }
        ui.add_space(2.0);
    }

    // ---- Worlds tab -------------------------------------------------------------------

    fn inst_worlds(&mut self, ui: &mut Ui, inst: &Instance) {
        let worlds = self.worlds.get(&inst.id).cloned().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(dim("Worlds are stored per instance, so mods can't break saves from other setups."));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if Btn::new("Open saves folder").icon(icon::FOLDER).show(ui).clicked() {
                    self.actions.push(Action::OpenPath(inst.saves_dir()));
                }
                if icon_button(ui, icon::REFRESH, "Refresh").clicked() {
                    self.actions.push(Action::Rescan(inst.id.clone()));
                }
            });
        });
        ui.add_space(10.0);
        if worlds.is_empty() {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                empty_state(ui, icon::WORLD, "No worlds yet", "Worlds you create while playing this instance show up here.");
            });
            return;
        }
        for w in worlds {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
            let t = hover_t(ui, &resp, false);
            raised(ui.painter(), rect, mix(SURFACE_HI, RAISED_HI, t * 0.4), mix(SURFACE, RAISED, t * 0.4), 0.45 + 0.3 * t, 1.0);
            let ic = Rect::from_min_size(rect.min + vec2(12.0, 11.0), vec2(36.0, 36.0));
            ui.painter().rect_filled(ic, 0, theme::alpha(SUCCESS, 0.14));
            ui.painter().text(ic.center(), Align2::CENTER_CENTER, icon::WORLD, icons(17.0), SUCCESS);
            ui.painter().text(pos2(ic.right() + 12.0, rect.top() + 20.0), Align2::LEFT_CENTER, &w.name, semibold(14.5), TEXT);
            ui.painter().text(
                pos2(ic.right() + 12.0, rect.top() + 39.0),
                Align2::LEFT_CENTER,
                format!("{}  ·  modified {}", util::fmt_bytes(w.size), util::fmt_ago(w.modified)),
                regular(12.5),
                TEXT_FAINT,
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
            if icon_button(&mut child, icon::DELETE, "Delete world").clicked() {
                self.dialog = Some(Dialog::ConfirmDeleteWorld { instance: inst.id.clone(), path: w.path.clone() });
            }
            ui.add_space(2.0);
        }
    }

    // ---- Logs tab -----------------------------------------------------------------------

    fn inst_logs(&mut self, ui: &mut Ui, inst: &Instance) {
        let files = instance::log_files(inst);
        if self.log_file.as_ref().is_none_or(|f| !files.contains(f)) {
            self.log_file = files.first().cloned();
        }
        let key = (inst.id.clone(), self.log_file.clone().unwrap_or_default());
        let mut reload = self.log_for.as_ref() != Some(&key);
        ui.horizontal(|ui| {
            if !files.is_empty() {
                let mut sel = self.log_file.clone().unwrap_or_default();
                egui::ComboBox::from_id_salt("logfile").selected_text(&sel).width(240.0).show_ui(ui, |ui| {
                    for f in &files {
                        ui.selectable_value(&mut sel, f.clone(), f);
                    }
                });
                if Some(&sel) != self.log_file.as_ref() {
                    self.log_file = Some(sel);
                    reload = true;
                }
            }
            if icon_button(ui, icon::REFRESH, "Reload").clicked() {
                reload = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if Btn::new("Open logs folder").icon(icon::FOLDER).show(ui).clicked() {
                    self.actions.push(Action::OpenPath(inst.logs_dir()));
                }
                if Btn::new("Copy").icon(icon::COPY).show(ui).clicked() {
                    ui.ctx().copy_text(self.log_text.clone());
                }
            });
        });
        if reload {
            self.log_text = self
                .log_file
                .as_ref()
                .and_then(|f| instance::read_log_tail(inst, f, 1500))
                .unwrap_or_default();
            self.log_for = Some((inst.id.clone(), self.log_file.clone().unwrap_or_default()));
        }
        ui.add_space(10.0);
        if files.is_empty() {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                empty_state(ui, icon::DOC, "No logs yet", "Logs appear after the game has been started once.");
            });
            return;
        }
        egui::Frame::new().fill(SIDEBAR).stroke(Stroke::new(1.0, BORDER)).corner_radius(0).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::both().id_salt("logscroll").max_height(520.0).stick_to_bottom(true).show(ui, |ui| {
                let mut job = egui::text::LayoutJob::default();
                for line in self.log_text.lines() {
                    let col = if line.contains("[Error]") || line.contains("Exception") || line.contains("[Fatal]") {
                        DANGER
                    } else if line.contains("[Warning]") {
                        WARN
                    } else if line.contains("[Notification]") {
                        TEXT
                    } else {
                        TEXT_DIM
                    };
                    job.append(line, 0.0, egui::TextFormat::simple(mono(12.0), col));
                    job.append("\n", 0.0, egui::TextFormat::simple(mono(12.0), col));
                }
                ui.add(egui::Label::new(job).selectable(true).extend());
            });
        });
    }

    // ---- Settings tab ---------------------------------------------------------------

    fn inst_settings(&mut self, ui: &mut Ui, inst: &Instance) {
        let id = inst.id.clone();
        let choices = self.version_choices();
        let mut changed = false;
        let mut edited = inst.clone();

        setting_card(ui, "General", |ui| {
            row(ui, "Name", "Shown in the library and sidebar.", |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut edited.name).desired_width(280.0).margin(egui::vec2(10.0, 7.0)));
                if r.changed() && !edited.name.trim().is_empty() {
                    changed = true;
                }
            });
            row(ui, "Color", "", |ui| {
                ui.horizontal(|ui| {
                    for i in 0..theme::AVATARS.len() {
                        if color_swatch(ui, theme::AVATARS[i].0, edited.color == i).clicked() {
                            edited.color = i;
                            changed = true;
                        }
                    }
                });
            });
            let has_pic = !inst.icon.is_empty();
            row(ui, "Picture", "Shown instead of the colored badge. PNG, JPEG, GIF, WebP or BMP; cropped to a square.", |ui| {
                ui.horizontal(|ui| {
                    let label = if has_pic { "Change picture…" } else { "Choose picture…" };
                    if Btn::new(label).icon(icon::IMAGE).show(ui).clicked() {
                        self.actions.push(Action::PickInstanceIcon(inst.id.clone()));
                    }
                    if has_pic && Btn::ghost("Remove").icon(icon::DELETE).show(ui).clicked() {
                        self.actions.push(Action::ClearInstanceIcon(inst.id.clone()));
                    }
                });
            });
        });
        ui.add_space(12.0);
        setting_card(ui, "Game", |ui| {
            row(ui, "Game version", "Mods are matched to this version. Changing it may require updating mods.", |ui| {
                let mut v = edited.game_version.clone();
                version_combo(ui, "inst-version", &mut v, &choices);
                if v != edited.game_version {
                    edited.game_version = v;
                    changed = true;
                }
            });
            row(ui, "Extra launch arguments", "Passed to Vintagestory.exe after --dataPath (e.g. --connect host:port).", |ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut edited.extra_args).desired_width(280.0).font(mono(13.0)).margin(egui::vec2(10.0, 7.0)))
                    .changed()
                {
                    changed = true;
                }
            });
            row(ui, "Share login", "Use the launcher's shared Vintage Story login in this instance.", |ui| {
                if toggle(ui, &mut edited.share_login).changed() {
                    changed = true;
                }
            });
        });
        ui.add_space(12.0);
        setting_card(ui, "Files", |ui| {
            row(ui, "Data folder", &edited.data_dir().display().to_string(), |ui| {
                if Btn::new("Open").icon(icon::FOLDER).show(ui).clicked() {
                    self.actions.push(Action::OpenPath(edited.data_dir()));
                }
            });
            row(ui, "Mod configs", "ModConfig folder of this instance.", |ui| {
                if Btn::new("Open").icon(icon::FOLDER).show(ui).clicked() {
                    self.actions.push(Action::OpenPath(edited.data_dir().join("ModConfig")));
                }
            });
        });
        ui.add_space(12.0);
        setting_card(ui, "Danger zone", |ui| {
            row(ui, "Delete instance", "Removes its mods, worlds and settings from disk.", |ui| {
                if Btn::danger("Delete").icon(icon::DELETE).show(ui).clicked() {
                    self.dialog = Some(Dialog::ConfirmDeleteInstance(id.clone()));
                }
            });
        });

        if changed {
            let version_changed = edited.game_version != inst.game_version;
            if let Some(slot) = self.instance_mut(&id) {
                *slot = edited;
            }
            self.actions.push(Action::SaveInstance(id.clone()));
            if version_changed {
                self.updates.remove(&id);
            }
        }
    }
}

// ---- shared bits for settings-like pages -----------------------------------------------

pub fn menu_item(ui: &mut Ui, ic: char, label: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(180.0), 32.0), Sense::click());
    let t = hover_t(ui, &resp, false);
    ui.painter().rect_filled(rect, 0, theme::alpha(RAISED_HI, t));
    let col = if ic == icon::DELETE { DANGER } else { TEXT };
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, ic, icons(14.0), if ic == icon::DELETE { DANGER } else { TEXT_DIM });
    ui.painter().text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, regular(14.0), col);
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

pub fn setting_card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    card().inner_margin(egui::Margin { left: 20, right: 20, top: 16, bottom: 8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(title).font(bold(15.5)).color(TEXT));
        ui.add_space(6.0);
        add(ui);
    });
}

/// A settings row: label (and optional help text) on the left, controls on the right. The
/// text block and the controls are both centred on the row, whatever their heights.
pub fn row(ui: &mut Ui, label: &str, help: &str, add: impl FnOnce(&mut Ui)) {
    groove_h(ui.painter(), ui.available_rect_before_wrap().x_range(), ui.cursor().top());
    ui.add_space(dense(10.0, 6.0));
    let full_w = ui.available_width();
    let text_w = (full_w - 320.0).max(200.0);
    let title = ui.painter().layout_no_wrap(label.to_string(), semibold(15.0), TEXT);
    let help_g = (!help.is_empty()).then(|| ui.painter().layout(help.to_string(), regular(13.0), TEXT_DIM, text_w));
    let gap = -3.0;
    let text_h = title.size().y + help_g.as_ref().map(|g| g.size().y + gap).unwrap_or(0.0);
    let h = text_h.max(dense(36.0, 28.0));
    let (rect, _) = ui.allocate_exact_size(vec2(full_w, h), Sense::hover());
    let y = rect.center().y - text_h / 2.0;
    let title_h = title.size().y;
    ui.painter().galley(pos2(rect.left(), y), title, TEXT);
    if let Some(g) = help_g {
        ui.painter().galley(pos2(rect.left(), y + title_h + gap), g, TEXT_DIM);
    }
    let controls = Rect::from_min_max(pos2(rect.left() + text_w + 16.0, rect.top()), rect.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(controls).layout(Layout::right_to_left(Align::Center)), |ui| add(ui));
    ui.add_space(dense(10.0, 6.0));
}

pub fn color_swatch(ui: &mut Ui, c: egui::Color32, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let t = hover_t(ui, &resp, selected);
    let sw = rect.shrink(4.0 - t);
    raised(ui.painter(), sw, mix(c, egui::Color32::WHITE, 0.08), mix(c, egui::Color32::BLACK, 0.12), 0.0, 1.0);
    if selected {
        ui.painter().rect_stroke(rect, 0, Stroke::new(1.5, TEXT), egui::StrokeKind::Inside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Game version picker: installed versions are marked, others download on first launch.
pub fn version_combo(ui: &mut Ui, id: &str, value: &mut String, choices: &[(String, bool)]) {
    let installed = choices.iter().find(|(v, _)| v == value).is_some_and(|(_, i)| *i);
    let text = if value.is_empty() {
        "Select a version".to_string()
    } else if installed {
        format!("{value}  ·  installed")
    } else {
        value.clone()
    };
    egui::ComboBox::from_id_salt(id).selected_text(text).width(220.0).height(360.0).show_ui(ui, |ui| {
        ui.set_min_width(220.0);
        for (v, inst) in choices {
            let label = if *inst { format!("{v}   ✓ installed") } else { v.clone() };
            ui.selectable_value(value, v.clone(), label);
        }
    });
}
