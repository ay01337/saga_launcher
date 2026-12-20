//! Game versions, Settings, and modal dialogs.

use super::home::page;
use super::instance::{color_swatch, row, setting_card, version_combo};
use crate::app::{Action, App, Dialog, TaskKind, ToastKind};
use crate::game::{self, Channel};
use crate::theme::{self, *};
use crate::widgets::*;
use crate::{instance, launch, paths, util};
use egui::{Align, Align2, Layout, Rect, Sense, Stroke, Ui, pos2, vec2};

impl App {
    pub fn ui_versions(&mut self, ui: &mut Ui) {
        page(ui, "versions", |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    page_title(ui, "Game versions", "Each instance runs on its own game version. Versions download automatically the first time you play.");
                });
            });
            ui.add_space(20.0);

            // Installed
            let mut s = Strip::new(ui, SECTION_HEADER_H);
            s.right(|ui| {
                    if Btn::new("Add existing install").icon(icon::FOLDER).height(32.0).show(ui).clicked() {
                        self.actions.push(Action::AddExternalInstall);
                    }
                    if let Some(def) = game::detect_default_install() {
                        if !self.installs.iter().any(|i| i.path == def.path) {
                            let label = format!("Use detected {}", def.version);
                            if Btn::new(&label).icon(icon::SPARKLE).height(32.0).show(ui).on_hover_text(def.path.display().to_string()).clicked() {
                                self.cfg.external_installs.push(def);
                                self.cfg.save();
                                self.refresh_installs();
                            }
                        }
                    }
            });
            s.left(|ui| section_title(ui, "Installed"));
            ui.add_space(8.0);
            if self.installs.is_empty() {
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    empty_state(
                        ui,
                        icon::GAME,
                        "No game versions installed",
                        "Install one below, or just press Play on an instance and it will be downloaded for you.",
                    );
                });
            }
            for inst in self.installs.clone() {
                let used = self.instances.iter().filter(|i| i.game_version == inst.version).count();
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
                let t = hover_t(ui, &resp, false);
                raised(ui.painter(), rect, mix(SURFACE_HI, RAISED_HI, t * 0.4), mix(SURFACE, RAISED, t * 0.4), 0.45 + 0.3 * t, 1.0);
                let ic = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(38.0, 38.0));
                ui.painter().rect_filled(ic, 0, theme::accent_soft());
                ui.painter().text(ic.center(), Align2::CENTER_CENTER, icon::GAME, icons(18.0), theme::accent());
                ui.painter().text(
                    pos2(ic.right() + 14.0, rect.top() + 21.0),
                    Align2::LEFT_CENTER,
                    format!("Vintage Story {}", inst.version),
                    semibold(15.0),
                    TEXT,
                );
                let sub = format!(
                    "{}  ·  used by {} instance{}  ·  {}",
                    if inst.managed { "Managed by Saga Launcher" } else { "Existing install" },
                    used,
                    if used == 1 { "" } else { "s" },
                    inst.path.display()
                );
                let g = layout_trunc(ui, &sub, regular(12.5), TEXT_FAINT, rect.width() - 300.0, 1);
                ui.painter().galley(pos2(ic.right() + 14.0, rect.top() + 34.0), g, TEXT_FAINT);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
                if inst.managed {
                    if Btn::danger("Uninstall").height(32.0).show(&mut child).clicked() {
                        self.dialog = Some(Dialog::ConfirmUninstallGame(inst.version.clone()));
                    }
                } else if Btn::ghost("Remove").height(32.0).show(&mut child).on_hover_text("Forget this install (files are not touched)").clicked() {
                    self.actions.push(Action::RemoveExternalInstall(inst.path.clone()));
                }
                if icon_button(&mut child, icon::FOLDER, "Open folder").clicked() {
                    self.actions.push(Action::OpenPath(inst.path.clone()));
                }
                if !inst.managed && icon_button(&mut child, icon::EDIT, "Set version").clicked() {
                    self.dialog = Some(Dialog::EditInstallVersion { path: inst.path.clone(), version: inst.version.clone() });
                }
                if let Some(msg) = game::check_runtime(&inst.path) {
                    child.add_space(6.0);
                    if Btn::new("Get .NET").kind(Kind::Secondary).icon(icon::WARNING).height(32.0).show(&mut child).on_hover_text(&msg).clicked() {
                        self.actions.push(Action::OpenUrl(game::dotnet_download_url(&msg)));
                    }
                }
                ui.add_space(2.0);
            }

            ui.add_space(26.0);
            let mut s = Strip::new(ui, SECTION_HEADER_H);
            s.right(|ui| {
                let mut v = self.cfg.show_unstable;
                if toggle(ui, &mut v).changed() {
                    self.cfg.show_unstable = v;
                    self.cfg.save();
                }
                ui.label(dim("Show pre-releases"));
            });
            s.left(|ui| section_title(ui, "Available"));
            ui.add_space(8.0);
            if self.releases_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(dim("Loading versions…"));
                });
                return;
            }
            if let Some(e) = &self.releases_error {
                ui.label(egui::RichText::new(format!("Couldn't load game versions: {e}")).color(DANGER));
                return;
            }
            let releases: Vec<_> = self
                .releases
                .iter()
                .filter(|r| self.cfg.show_unstable || r.channel == Channel::Stable)
                .filter(|r| !self.installs.iter().any(|i| i.version == r.version))
                .take(40)
                .cloned()
                .collect();
            let newest_stable = self.releases.iter().find(|r| r.channel == Channel::Stable).map(|r| r.version.clone());
            for r in releases {
                let task = self.task_for(&TaskKind::InstallGame { version: r.version.clone() }).map(|t| (t.id, t.detail.clone(), t.progress));
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                let t = hover_t(ui, &resp, false);
                raised(ui.painter(), rect, mix(SURFACE_HI, RAISED_HI, t * 0.4), mix(SURFACE, RAISED, t * 0.4), 0.45 + 0.3 * t, 1.0);
                let x = rect.left() + 18.0;
                let name_r = ui.painter().text(pos2(x, rect.center().y - 8.0), Align2::LEFT_CENTER, &r.version, semibold(15.0), TEXT);
                let mut bx = name_r.right() + 10.0;
                if newest_stable.as_deref() == Some(r.version.as_str()) {
                    bx = pill(ui, pos2(bx, name_r.center().y), "Latest", theme::accent(), theme::accent_soft()) + 6.0;
                }
                if r.channel == Channel::Unstable {
                    pill(ui, pos2(bx, name_r.center().y), "Pre-release", WARN, theme::alpha(WARN, 0.14));
                }
                ui.painter().text(pos2(x, rect.center().y + 11.0), Align2::LEFT_CENTER, format!("Download {}", r.size_label), regular(12.5), TEXT_FAINT);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
                match task {
                    Some((id, detail, prog)) => {
                        if icon_button(&mut child, icon::CLOSE, "Cancel").clicked() {
                            self.actions.push(Action::CancelTask(id));
                        }
                        child.vertical(|ui| {
                            ui.add_space(8.0);
                            ui.set_width(260.0);
                            ui.label(faint(detail));
                            progress(ui, prog, 260.0, 5.0);
                        });
                    }
                    None => {
                        if Btn::new("Install").icon(icon::DOWNLOAD).height(32.0).show(&mut child).clicked() {
                            self.actions.push(Action::InstallGame(r.version.clone()));
                        }
                    }
                }
                ui.add_space(2.0);
            }
        });
    }

    // ---- Settings -----------------------------------------------------------------

    pub fn ui_settings(&mut self, ui: &mut Ui) {
        page(ui, "settings", |ui| {
            page_title(ui, "Settings", "");
            ui.add_space(16.0);
            let mut save = false;

            setting_card(ui, "Appearance", |ui| {
                row(ui, "Accent color", "", |ui| {
                    ui.horizontal(|ui| {
                        for i in (0..theme::ACCENTS.len()).rev() {
                            if color_swatch(ui, theme::ACCENTS[i].top, self.cfg.accent == i).on_hover_text(theme::ACCENTS[i].name).clicked() {
                                self.cfg.accent = i;
                                theme::set_accent(i);
                                theme::apply_style(ui.ctx());
                                save = true;
                            }
                        }
                    });
                });
                row(ui, "Interface scale", "Make everything bigger or smaller.", |ui| {
                    let mut pct = (self.cfg.ui_scale * 100.0).round() as i32;
                    let r = ui.add(egui::Slider::new(&mut pct, 80..=150).suffix("%").step_by(5.0));
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        self.cfg.ui_scale = pct as f32 / 100.0;
                        ui.ctx().set_zoom_factor(self.cfg.ui_scale);
                        save = true;
                    } else if r.changed() {
                        self.cfg.ui_scale = pct as f32 / 100.0;
                    }
                });
                row(ui, "Compact mode", "Smaller rows, buttons and spacing so more fits on screen.", |ui| {
                    if toggle(ui, &mut self.cfg.compact).changed() {
                        theme::set_compact(self.cfg.compact);
                        save = true;
                    }
                });
            });
            ui.add_space(12.0);

            setting_card(ui, "Window", |ui| {
                row(ui, "Close behaviour", "What the X button in the top right does.", |ui| {
                    if let Some(i) = segmented(ui, &["Fully close", "Hide in tray"], self.cfg.close_to_tray as usize) {
                        self.cfg.close_to_tray = i == 1;
                        save = true;
                    }
                });
                row(ui, "Check for updates", "Look for a new Saga Launcher version on GitHub when the launcher starts.", |ui| {
                    if toggle(ui, &mut self.cfg.check_updates).changed() {
                        save = true;
                    }
                });
                if cfg!(windows) {
                    row(ui, "Start menu shortcut", "So Windows search finds Saga Launcher. Updated automatically when you move the exe.", |ui| {
                        if toggle(ui, &mut self.cfg.start_menu_shortcut).changed() {
                            self.cfg.save();
                            self.sync_shortcut();
                        }
                    });
                }
            });
            ui.add_space(12.0);

            setting_card(ui, "Launching", |ui| {
                groove_h(ui.painter(), ui.available_rect_before_wrap().x_range(), ui.cursor().top());
                ui.add_space(dense(10.0, 6.0));
                ui.label(egui::RichText::new("Fast launch instance behaviour").font(semibold(15.0)).color(TEXT));
                ui.label(egui::RichText::new("How instances in the sidebar start the game.").font(regular(13.0)).color(TEXT_DIM));
                ui.add_space(8.0);
                if crate::views::setup::launch_style_picker(ui, &mut self.cfg.launch_style, false) {
                    save = true;
                }
                ui.add_space(dense(10.0, 6.0));
                row(ui, "Minimize while playing", "Minimize the launcher when the game starts.", |ui| {
                    if toggle(ui, &mut self.cfg.close_on_launch).changed() {
                        save = true;
                    }
                });
                row(ui, "Allow pre-release mods", "Install mod versions like 2.0.0-rc.1 when they're the newest.", |ui| {
                    if toggle(ui, &mut self.cfg.allow_prerelease_mods).changed() {
                        save = true;
                    }
                });
                row(ui, "Ask before downloading dependencies", "When a mod needs libraries, ask first instead of downloading them right away.", |ui| {
                    if toggle(ui, &mut self.cfg.ask_dependencies).changed() {
                        save = true;
                    }
                });
            });
            ui.add_space(12.0);

            setting_card(ui, "Account", |ui| {
                let help = match &self.account {
                    Some(n) => format!("Signed in as {n}. Every instance with \"Share login\" uses this login."),
                    None => "Log in once inside any instance and the launcher will reuse it everywhere.".to_string(),
                };
                row(ui, "Vintage Story login", &help, |ui| {
                    if self.account.is_some() {
                        if Btn::new("Forget login").icon(icon::SIGNOUT).show(ui).clicked() {
                            launch::forget_login(&self.instances);
                            self.account = None;
                        }
                    }
                    let has_default = paths::default_vs_data().is_some_and(|d| d.join("clientsettings.json").exists());
                    if has_default && Btn::new("Import from Vintage Story").icon(icon::IMPORT).show(ui).clicked() {
                        match launch::import_default_login() {
                            Ok(name) => {
                                self.account = launch::account_name();
                                self.actions.push(Action::Toast(ToastKind::Success, "Login imported".into(), name));
                            }
                            Err(e) => self.actions.push(Action::Toast(ToastKind::Error, "Couldn't import login".into(), e)),
                        }
                    }
                });
            });
            ui.add_space(12.0);

            setting_card(ui, "Storage", |ui| {
                row(ui, "Launcher folder", &paths::root().display().to_string(), |ui| {
                    if Btn::new("Open").icon(icon::FOLDER).show(ui).clicked() {
                        self.actions.push(Action::OpenPath(paths::root().clone()));
                    }
                });
                let cat = match &self.catalog {
                    Some(c) => format!("{} mods, updated {}", c.mods.len(), util::fmt_ago(c.fetched_at)),
                    None => "Not loaded".into(),
                };
                row(ui, "Logs", "launcher.log in plain words, debug.log with technical detail for bug reports.", |ui| {
                    if Btn::new("Open").icon(icon::FOLDER).show(ui).clicked() {
                        let _ = std::fs::create_dir_all(crate::log::dir());
                        self.actions.push(Action::OpenPath(crate::log::dir()));
                    }
                });
                row(ui, "ModDB catalog", &cat, |ui| {
                    let busy = self.catalog_loading;
                    if Btn::new(if busy { "Refreshing…" } else { "Refresh" }).icon(icon::REFRESH).enabled(!busy).show(ui).clicked() {
                        self.actions.push(Action::RefreshCatalog);
                    }
                });
                row(ui, "Image cache", "Downloaded mod logos and screenshots.", |ui| {
                    if Btn::new("Clear").icon(icon::DELETE).show(ui).clicked() {
                        let _ = std::fs::remove_dir_all(paths::thumbs_dir());
                        let _ = std::fs::create_dir_all(paths::thumbs_dir());
                        self.actions.push(Action::Toast(ToastKind::Info, "Image cache cleared".into(), String::new()));
                    }
                });
            });
            ui.add_space(12.0);

            setting_card(ui, "Setup", |ui| {
                row(ui, "First-start setup", "Go through the welcome questions again, for example to import your regular Vintage Story install.", |ui| {
                    if Btn::new("Run again").icon(icon::REFRESH).show(ui).clicked() {
                        self.setup = Some(crate::views::setup::Setup::new(self));
                    }
                });
            });
            ui.add_space(12.0);

            setting_card(ui, "About", |ui| {
                row(
                    ui,
                    &format!("Saga Launcher {}", env!("CARGO_PKG_VERSION")),
                    "An instance-based mod launcher for Vintage Story. Not affiliated with Anego Studios.",
                    |ui| {
                        if Btn::new("ModDB").icon(icon::OPEN_EXT).show(ui).clicked() {
                            self.actions.push(Action::OpenUrl(crate::moddb::SITE.into()));
                        }
                    },
                );
            });

            if save {
                self.cfg.save();
            }
        });
    }

    // ---- Dialogs ----------------------------------------------------------------

    pub fn ui_dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let mut close = false;
        let frame = egui::Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, BORDER_HI))
            .corner_radius(0)
            .inner_margin(24)
            .shadow(egui::Shadow { offset: [0, 16], blur: 48, spread: 0, color: egui::Color32::from_black_alpha(140) });
        let modal = egui::Modal::new(egui::Id::unique("dialog")).frame(frame).backdrop_color(egui::Color32::from_black_alpha(150));
        let choices = self.version_choices();
        let resp = modal.show(ctx, |ui| {
            ui.set_width(440.0);
            match &mut dialog {
                Dialog::CreateInstance { name, version, color } => {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                        let initials = if name.trim().is_empty() { "VS".to_string() } else { initials_of(name) };
                        paint_avatar(ui, rect, *color, &initials);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("New instance").font(bold(20.0)).color(TEXT));
                            ui.label(faint("Its own mods, worlds and settings."));
                        });
                    });
                    ui.add_space(14.0);
                    ui.label(strong("Name", 13.5));
                    let hint = if version.is_empty() { "My modded world".to_string() } else { format!("Vintage Story {version}") };
                    let r = ui.add(
                        egui::TextEdit::singleline(name)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY)
                            .margin(vec2(10.0, 8.0))
                            .font(regular(14.5)),
                    );
                    if ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.add_space(8.0);
                    ui.label(strong("Game version", 13.5));
                    if choices.is_empty() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(dim("Loading versions…"));
                        });
                    } else {
                        version_combo(ui, "new-version", version, &choices);
                        let installed = choices.iter().any(|(v, i)| v == version && *i);
                        if !installed && !version.is_empty() {
                            let size = self.release_for(version).map(|r| r.size_label.clone()).unwrap_or_default();
                            ui.label(faint(format!("Will be downloaded ({size}) the first time you play.")));
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(strong("Color", 13.5));
                    ui.horizontal(|ui| {
                        for i in 0..theme::AVATARS.len() {
                            if color_swatch(ui, theme::AVATARS[i].0, *color == i).clicked() {
                                *color = i;
                            }
                        }
                    });
                    ui.add_space(16.0);
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    dialog_buttons(ui, |ui| {
                        let ok = !version.is_empty();
                        if Btn::primary("Create").icon(icon::ADD).height(38.0).enabled(ok).show(ui).clicked() || (enter && ok) {
                            self.actions.push(Action::CreateInstance { name: name.clone(), version: version.clone(), color: *color });
                            close = true;
                        }
                        if Btn::ghost("Cancel").height(38.0).show(ui).clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::ImportRegular { name, version, worlds } => {
                    let Some(r) = self.regular.clone() else {
                        close = true;
                        return;
                    };
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                        ui.painter().rect_filled(rect, 0, theme::alpha(theme::accent(), 0.14));
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::IMPORT, icons(18.0), theme::accent());
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Import Vintage Story").font(bold(18.0)).color(TEXT));
                            ui.label(faint(r.dir.display().to_string()));
                        });
                    });
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(dim(format!(
                        "Makes a new instance with your {} mod{}, mod settings and game settings. Your regular install stays as it is.",
                        r.mods,
                        if r.mods == 1 { "" } else { "s" }
                    ))).wrap());
                    ui.add_space(12.0);
                    ui.label(strong("Name", 13.5));
                    ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)).font(regular(14.5)));
                    ui.add_space(8.0);
                    ui.label(strong("Game version", 13.5));
                    let mut list: Vec<(String, bool)> = self.found_installs.iter().map(|i| (i.version.clone(), true)).collect();
                    for c in &choices {
                        if !list.iter().any(|(v, _)| *v == c.0) {
                            list.push(c.clone());
                        }
                    }
                    version_combo(ui, "import-version", version, &list);
                    if r.worlds > 0 {
                        ui.add_space(8.0);
                        ui.label(strong(format!("Worlds ({}, {})", r.worlds, util::fmt_bytes(r.worlds_bytes)), 13.5));
                        let modes = [instance::WorldsMode::Copy, instance::WorldsMode::Move, instance::WorldsMode::Skip];
                        let cur = modes.iter().position(|m| m == worlds).unwrap_or(0);
                        if let Some(i) = segmented(ui, &["Copy", "Move", "Skip"], cur) {
                            *worlds = modes[i];
                        }
                        ui.label(faint(match worlds {
                            instance::WorldsMode::Copy => "Your regular install keeps its worlds too.",
                            instance::WorldsMode::Move => "Faster, but your regular install won't have these worlds anymore.",
                            instance::WorldsMode::Skip => "The instance starts without worlds.",
                        }));
                    }
                    ui.add_space(16.0);
                    dialog_buttons(ui, |ui| {
                        let ok = !version.is_empty();
                        if Btn::primary("Import").icon(icon::IMPORT).height(38.0).enabled(ok).show(ui).clicked() {
                            self.actions.push(Action::ImportRegular { name: name.clone(), version: version.clone(), worlds: *worlds });
                            close = true;
                        }
                        if Btn::ghost("Cancel").height(38.0).show(ui).clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::ConfirmDeleteInstance(id) => {
                    let name = self.instance(id).map(|i| i.name.clone()).unwrap_or_default();
                    if confirm(ui, &format!("Delete {name}?"), "This permanently deletes the instance's mods, worlds, configs and logs. This can't be undone.", "Delete", &mut close) {
                        self.actions.push(Action::DeleteInstance(id.clone()));
                    }
                }
                Dialog::ConfirmUninstallGame(v) => {
                    if confirm(ui, &format!("Uninstall Vintage Story {v}?"), "Instances using this version keep their mods and worlds, and the game will be downloaded again when you play them.", "Uninstall", &mut close) {
                        self.actions.push(Action::UninstallGame(v.clone()));
                    }
                }
                Dialog::ConfirmRemoveMod { instance, file, libs } => {
                    let mods = self.mods.get(instance.as_str());
                    let name_of = |f: &str| {
                        mods.and_then(|v| v.iter().find(|m| m.file == f))
                            .map(|m| m.display_name().to_string())
                            .unwrap_or(f.to_string())
                    };
                    let name = name_of(file);
                    let lib_names: Vec<String> = libs.iter().map(|(f, _)| name_of(f)).collect();
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                        ui.painter().rect_filled(rect, 0, theme::alpha(DANGER, 0.14));
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::WARNING, icons(18.0), DANGER);
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(egui::RichText::new(format!("Remove {name}?")).font(bold(18.0)).color(TEXT)).wrap());
                    });
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(dim("The mod file is deleted from this instance. Worlds that use it may lose content from this mod.")).wrap());
                    if !libs.is_empty() {
                        ui.add_space(12.0);
                        ui.label(strong("Also remove libraries nothing else needs", 13.5));
                        ui.add_space(4.0);
                        for ((_, keep), lib) in libs.iter_mut().zip(&lib_names) {
                            ui.horizontal(|ui| {
                                toggle(ui, keep);
                                ui.label(dim(lib.as_str()));
                            });
                        }
                    }
                    ui.add_space(16.0);
                    dialog_buttons(ui, |ui| {
                        if Btn::new("Remove").kind(Kind::Danger).icon(icon::DELETE).height(38.0).show(ui).clicked() {
                            let mut files = vec![file.clone()];
                            files.extend(libs.iter().filter(|(_, on)| *on).map(|(f, _)| f.clone()));
                            self.actions.push(Action::RemoveMods { instance: instance.clone(), files });
                            close = true;
                        }
                        if Btn::ghost("Cancel").height(38.0).show(ui).clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::ConfirmDependencies { instance, needs, never } => {
                    let dep_label = |(id, min): &(String, String)| {
                        let n = self.dep_name(id);
                        if min.is_empty() || min == "*" || n.contains(min.as_str()) { n } else { format!("{n} {min}") }
                    };
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                        ui.painter().rect_filled(rect, 0, theme::alpha(theme::accent(), 0.14));
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::DOWNLOAD, icons(18.0), theme::accent());
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(egui::RichText::new("Download dependencies?").font(bold(18.0)).color(TEXT)).wrap());
                    });
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical().max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                    for n in needs.iter() {
                        let deps: Vec<String> = n.deps.iter().map(dep_label).collect();
                        let list = match deps.len() {
                            1 => deps[0].clone(),
                            _ => format!("{} and {}", deps[..deps.len() - 1].join(", "), deps[deps.len() - 1]),
                        };
                        let mut job = egui::text::LayoutJob::default();
                        let fmt = |c| egui::TextFormat { font_id: regular(14.0), color: c, ..Default::default() };
                        let owner = if n.version.is_empty() || n.owner.contains(n.version.as_str()) {
                            n.owner.clone()
                        } else {
                            format!("{} {}", n.owner, n.version)
                        };
                        job.append(&owner, 0.0, fmt(TEXT));
                        job.append(" needs ", 0.0, fmt(TEXT_DIM));
                        job.append(&list, 0.0, fmt(theme::accent()));
                        job.append(" to work.", 0.0, fmt(TEXT_DIM));
                        ui.add(egui::Label::new(job).wrap());
                        ui.add_space(4.0);
                    }
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        toggle(ui, never);
                        ui.add_space(2.0);
                        ui.label(dim("Never ask me again (always download dependencies)"));
                    });
                    ui.add_space(16.0);
                    dialog_buttons(ui, |ui| {
                        if Btn::new("Proceed").icon(icon::DOWNLOAD).height(38.0).show(ui).clicked() {
                            if *never {
                                self.cfg.ask_dependencies = false;
                                self.cfg.save();
                            }
                            let files = needs.iter().map(|n| n.file.clone()).collect();
                            self.actions.push(Action::InstallDependencies { instance: instance.clone(), only: Some(files) });
                            close = true;
                        }
                        if Btn::ghost("Cancel").height(38.0).show(ui).clicked() {
                            if *never {
                                self.cfg.ask_dependencies = false;
                                self.cfg.save();
                            }
                            close = true;
                        }
                    });
                }
                Dialog::ConfirmDeleteWorld { instance, path } => {
                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    if confirm(ui, &format!("Delete world \"{name}\"?"), "The save file is permanently deleted. This can't be undone.", "Delete", &mut close) {
                        self.actions.push(Action::DeleteWorld { instance: instance.clone(), path: path.clone() });
                    }
                }
                Dialog::MissingRuntime { message } => {
                    ui.label(egui::RichText::new(".NET runtime required").font(bold(20.0)).color(TEXT));
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(dim(message.clone())).wrap());
                    ui.add(egui::Label::new(dim("Install it from Microsoft, then press Play again.")).wrap());
                    ui.add_space(14.0);
                    dialog_buttons(ui, |ui| {
                        if Btn::primary("Download .NET").icon(icon::OPEN_EXT).height(38.0).show(ui).clicked() {
                            self.actions.push(Action::OpenUrl(game::dotnet_download_url(message)));
                            close = true;
                        }
                        if Btn::ghost("Close").height(38.0).show(ui).clicked() {
                            close = true;
                        }
                    });
                }
                Dialog::EditInstallVersion { path, version } => {
                    ui.label(egui::RichText::new("Which version is this?").font(bold(20.0)).color(TEXT));
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(faint(path.display().to_string())).wrap());
                    ui.add_space(8.0);
                    ui.add(egui::TextEdit::singleline(version).hint_text("e.g. 1.22.7").desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
                    ui.add_space(14.0);
                    dialog_buttons(ui, |ui| {
                        let ok = !version.trim().is_empty();
                        if Btn::primary("Save").height(38.0).enabled(ok).show(ui).clicked() {
                            let v = version.trim().to_string();
                            let p = path.clone();
                            if let Some(e) = self.cfg.external_installs.iter_mut().find(|e| e.path == p) {
                                e.version = v;
                            } else {
                                self.cfg.external_installs.push(game::Install { version: v, path: p, managed: false });
                            }
                            self.cfg.save();
                            self.refresh_installs();
                            close = true;
                        }
                        if Btn::ghost("Cancel").height(38.0).show(ui).clicked() {
                            close = true;
                        }
                    });
                }
            }
        });
        if resp.should_close() {
            close = true;
        }
        if !close {
            self.dialog = Some(dialog);
        } else if !self.queued_dialogs.is_empty() {
            self.dialog = Some(self.queued_dialogs.remove(0));
        }
    }

    /// A dependency's display name from the catalog, or its mod id.
    pub(crate) fn dep_name(&self, modid: &str) -> String {
        self.catalog
            .as_ref()
            .and_then(|c| c.by_modidstr(modid))
            .map(|m| strip_version(&m.name).to_string())
            .unwrap_or_else(|| modid.to_string())
    }
}

/// Drops a version some ModDB names carry at the end ("A Culinary Artillery 2.0.0-dev.33"),
/// so a needed version isn't shown twice.
fn strip_version(name: &str) -> &str {
    match name.trim_end().rsplit_once(' ') {
        Some((head, last))
            if !head.trim().is_empty()
                && last.trim_start_matches(['v', 'V']).starts_with(|c: char| c.is_ascii_digit())
                && last.contains('.') =>
        {
            head.trim_end()
        }
        _ => name,
    }
}

#[cfg(all(test, local_tests))]
#[path = "../tests/versions.rs"]
mod tests;

fn confirm(ui: &mut Ui, title: &str, body: &str, action: &str, close: &mut bool) -> bool {
    let mut yes = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        ui.painter().rect_filled(rect, 0, theme::alpha(DANGER, 0.14));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::WARNING, icons(18.0), DANGER);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.add(egui::Label::new(egui::RichText::new(title).font(bold(18.0)).color(TEXT)).wrap());
        });
    });
    ui.add_space(8.0);
    ui.add(egui::Label::new(dim(body)).wrap());
    ui.add_space(16.0);
    dialog_buttons(ui, |ui| {
        if Btn::new(action).kind(Kind::Danger).icon(icon::DELETE).height(38.0).show(ui).clicked() {
            yes = true;
            *close = true;
        }
        if Btn::ghost("Cancel").height(38.0).show(ui).clicked() {
            *close = true;
        }
    });
    yes
}

fn initials_of(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let s: String = match words.len() {
        0 => "?".into(),
        1 => words[0].chars().take(2).collect(),
        _ => words.iter().take(2).filter_map(|w| w.chars().next()).collect(),
    };
    s.to_uppercase()
}

fn pill(ui: &Ui, pos: egui::Pos2, text: &str, fg: egui::Color32, bg: egui::Color32) -> f32 {
    let g = ui.painter().layout_no_wrap(text.to_string(), semibold(11.0), fg);
    let r = Rect::from_min_size(pos2(pos.x, pos.y - 9.5), vec2(g.size().x + 14.0, 19.0));
    ui.painter().rect_filled(r, 0, bg);
    ui.painter().galley(r.center() - g.size() / 2.0, g, fg);
    r.right()
}
