//! Application state, event handling and the action queue.
//!
//! Views never mutate shared state while iterating it: they push [`Action`]s which are
//! applied at the end of the frame.

use crate::config::Config;
use crate::game::{self, GameRelease, Install};
use crate::instance::{self, Instance, LocalMod, World};
use crate::jobs::{self, Bus, Event, UpdateInfo};
use crate::moddb::{Catalog, GameVersionTag, ModDetail, Query};
use crate::theme::{self, *};
use crate::thumbs::Thumbs;
use crate::{launch, paths, util, widgets::*};
use crossbeam_channel::Receiver;
use egui::{Align, Align2, Sense, Ui, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, PartialEq, Debug)]
pub enum View {
    Home,
    Library,
    Instance(String),
    Browse,
    Mod(String),
    Versions,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstTab {
    Mods,
    Worlds,
    Logs,
    Settings,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TaskKind {
    InstallMod { instance: String, mod_key: String },
    InstallGame { version: String },
    CheckUpdates { instance: String },
    Import { instance: String },
    InstallDeps { instance: String },
    ImportRegular,
}

pub struct Task {
    pub id: u64,
    pub kind: TaskKind,
    pub title: String,
    pub detail: String,
    pub progress: Option<f32>,
    pub cancel: Option<Arc<AtomicBool>>,
}

pub struct Running {
    pub started: std::time::Instant,
    pub kill: Arc<AtomicBool>,
    pub confirmed: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub kind: ToastKind,
    pub title: String,
    pub body: String,
    pub born: f64,
    pub ttl: f64,
    pub link: Option<(String, String)>,
    /// Unique per toast (birth times collide when two toasts arrive in one frame).
    pub seq: u64,
}

pub enum Dialog {
    CreateInstance { name: String, version: String, color: usize },
    ConfirmDeleteInstance(String),
    ConfirmUninstallGame(String),
    /// `libs`: unused libraries offered for removal too, with whether they're ticked.
    ConfirmRemoveMod { instance: String, file: String, libs: Vec<(String, bool)> },
    ConfirmDeleteWorld { instance: String, path: PathBuf },
    MissingRuntime { message: String },
    EditInstallVersion { path: PathBuf, version: String },
    /// Newly installed mods need libraries: download them? `never` is the opt-out tick.
    ConfirmDependencies { instance: String, needs: Vec<jobs::NeededDeps>, never: bool },
    /// import the regular install
    ImportRegular { name: String, version: String, worlds: instance::WorldsMode },
}

pub enum Action {
    Navigate(View),
    Back,
    Launch(String),
    Stop(String),
    /// Don't start the instance once its game finishes installing (and stop that install
    /// if nothing else is waiting for it).
    CancelLaunch(String),
    CreateInstance { name: String, version: String, color: usize },
    /// import the regular install as a new instance
    ImportRegular { name: String, version: String, worlds: instance::WorldsMode },
    DeleteInstance(String),
    DuplicateInstance(String),
    SaveInstance(String),
    InstallMod { instance: String, mod_key: String, release: Option<i64> },
    ToggleMod { instance: String, file: String },
    RemoveMods { instance: String, files: Vec<String> },
    /// Installs/upgrades the dependencies of the instance's mods (or of one mod file).
    InstallDependencies { instance: String, only: Option<Vec<String>> },
    UpdateAll(String),
    CheckUpdates(String),
    ImportFiles { instance: String, files: Vec<PathBuf> },
    PickModFiles(String),
    /// Opens Browse showing every mod by this author.
    ShowAuthor(String),
    /// Asks for a picture file and makes it the instance's badge.
    PickInstanceIcon(String),
    ClearInstanceIcon(String),
    InstallGame(String),
    UninstallGame(String),
    AddExternalInstall,
    RemoveExternalInstall(PathBuf),
    OpenPath(PathBuf),
    OpenUrl(String),
    RefreshCatalog,
    Rescan(String),
    DeleteWorld { instance: String, path: PathBuf },
    CancelTask(u64),
    Toast(ToastKind, String, String),
}

pub struct App {
    pub cfg: Config,
    tray: Option<crate::window::Tray>,
    pub bus: Bus,
    rx: Receiver<Event>,
    pub thumbs: Thumbs,
    /// Home backdrop: (which instance/session it was looked up for, the screenshot found).
    pub backdrop: Option<(String, Option<std::path::PathBuf>)>,

    pub instances: Vec<Instance>,
    pub mods: HashMap<String, Vec<LocalMod>>,
    pub scanning: HashSet<String>,
    pub updates: HashMap<String, HashMap<String, UpdateInfo>>,
    pub worlds: HashMap<String, Vec<World>>,

    pub catalog: Option<Arc<Catalog>>,
    pub catalog_loading: bool,
    pub catalog_error: Option<String>,
    pub version_tags: Vec<GameVersionTag>,
    pub compat: HashMap<String, Arc<HashSet<i64>>>,
    pub compat_loading: HashSet<String>,
    pub details: HashMap<String, Arc<ModDetail>>,
    pub details_loading: HashSet<String>,
    pub details_error: HashMap<String, String>,

    pub releases: Vec<GameRelease>,
    pub releases_loading: bool,
    pub releases_error: Option<String>,
    pub installs: Vec<Install>,

    pub tasks: Vec<Task>,
    next_task: u64,
    pub running: HashMap<String, Running>,
    pub pending_launch: HashSet<String>,
    pub toasts: Vec<Toast>,
    pub account: Option<String>,
    /// A newer launcher release, shown as a button in the title bar.
    pub launcher_update: Option<jobs::LauncherRelease>,
    /// regular vs data folder, if found
    pub regular: Option<instance::RegularData>,
    /// regular game installs found on this pc
    pub found_installs: Vec<Install>,
    /// regular install search is done
    pub regular_checked: bool,
    /// first-start setup while shown
    pub setup: Option<crate::views::setup::Setup>,

    pub view: View,
    pub history: Vec<View>,
    pub view_changed: f64,
    pub dialog: Option<Dialog>,
    pub actions: Vec<Action>,

    // Browse state
    pub browse_text: String,
    pub browse_tags: Vec<String>,
    /// Browse shows only this author's mods (set by clicking an author's name).
    pub browse_author: Option<String>,
    pub browse_results: Vec<usize>,
    pub browse_key: Option<Query>,
    pub browse_scroll_reset: bool,
    pub tag_filter: String,
    /// Dialogs that arrived while another was open; shown one after another.
    pub queued_dialogs: Vec<Dialog>,
    toast_seq: u64,
    pub detail_tab: usize,

    // Instance page state
    pub inst_tab: InstTab,
    pub mod_filter: String,
    pub log_file: Option<String>,
    pub log_text: String,
    pub log_for: Option<(String, String)>,

    first_frame: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::paths::ensure_dirs();
        let cfg = Config::load();
        theme::set_accent(cfg.accent);
        theme::set_compact(cfg.compact);
        theme::install_fonts(&cc.egui_ctx);
        theme::install_square_corners(&cc.egui_ctx);
        theme::apply_style(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(cfg.ui_scale.clamp(0.7, 2.0));

        let (tx, rx) = crossbeam_channel::unbounded();
        let bus = Bus::new(tx, cc.egui_ctx.clone());
        let instances = instance::load_all();
        // A login made while the launcher wasn't watching lives only inside an instance.
        if launch::sync_login(&instances) {
            crate::log::info("Found a newer Vintage Story login inside an instance and saved it for all instances");
        }
        crate::log::debug(format!("{} instances", instances.len()));
        let mut app = App {
            thumbs: Thumbs::new(cc.egui_ctx.clone()),
            backdrop: None,
            cfg,
            bus,
            rx,
            instances,
            mods: HashMap::new(),
            scanning: HashSet::new(),
            updates: HashMap::new(),
            worlds: HashMap::new(),
            catalog: None,
            catalog_loading: true,
            catalog_error: None,
            version_tags: vec![],
            compat: HashMap::new(),
            compat_loading: HashSet::new(),
            details: HashMap::new(),
            details_loading: HashSet::new(),
            details_error: HashMap::new(),
            releases: vec![],
            releases_loading: true,
            releases_error: None,
            installs: vec![],
            tasks: vec![],
            next_task: 1,
            running: HashMap::new(),
            pending_launch: HashSet::new(),
            toasts: vec![],
            account: launch::account_name(),
            launcher_update: None,
            regular: None,
            found_installs: vec![],
            regular_checked: false,
            setup: None,
            view: View::Home,
            history: vec![],
            view_changed: 0.0,
            dialog: None,
            actions: vec![],
            browse_text: String::new(),
            browse_tags: vec![],
            browse_author: None,
            browse_results: vec![],
            browse_key: None,
            browse_scroll_reset: false,
            tag_filter: String::new(),
            queued_dialogs: vec![],
            toast_seq: 0,
            detail_tab: 0,
            inst_tab: InstTab::Mods,
            mod_filter: String::new(),
            log_file: None,
            log_text: String::new(),
            log_for: None,
            first_frame: true,
            tray: None,
        };
        app.refresh_installs();
        jobs::load_catalog(&app.bus, false);
        jobs::load_game_releases(&app.bus);
        if app.cfg.check_updates {
            jobs::check_launcher_update(&app.bus);
        }
        jobs::load_version_tags(&app.bus);
        jobs::find_regular(&app.bus);
        if !app.cfg.setup_done {
            app.setup = Some(crate::views::setup::Setup::new(&app));
        } else {
            app.sync_shortcut();
        }
        for inst in app.instances.clone() {
            app.rescan(&inst.id);
        }
        // Make sure a target instance is selected for the mod browser.
        if app.cfg.browse_target.as_ref().is_none_or(|t| app.instance(t).is_none()) {
            app.cfg.browse_target = app.instances.first().map(|i| i.id.clone());
        }
        app
    }

    // ---- lookups -----------------------------------------------------------------------

    pub fn instance(&self, id: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }
    pub fn instance_mut(&mut self, id: &str) -> Option<&mut Instance> {
        self.instances.iter_mut().find(|i| i.id == id)
    }

    pub fn install_for(&self, version: &str) -> Option<&Install> {
        self.installs.iter().find(|i| i.version == version)
    }

    pub fn release_for(&self, version: &str) -> Option<&GameRelease> {
        self.releases.iter().find(|r| r.version == version)
    }

    pub fn refresh_installs(&mut self) {
        let mut v = game::scan_managed();
        for e in &self.cfg.external_installs {
            if game::exe_in(&e.path).exists() && !v.iter().any(|i| i.path == e.path) {
                v.push(e.clone());
            }
        }
        v.sort_by(|a, b| util::cmp_versions(&b.version, &a.version).then(b.managed.cmp(&a.managed)));
        self.installs = v;
    }

    /// Game versions offered when creating an instance: installed first, then downloadable.
    pub fn version_choices(&self) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = Vec::new();
        for i in &self.installs {
            if !out.iter().any(|(v, _)| v == &i.version) {
                out.push((i.version.clone(), true));
            }
        }
        for r in &self.releases {
            if (self.cfg.show_unstable || r.channel == game::Channel::Stable) && !out.iter().any(|(v, _)| v == &r.version) {
                out.push((r.version.clone(), false));
            }
        }
        out.sort_by(|a, b| util::cmp_versions(&b.0, &a.0));
        out
    }

    pub fn default_version(&self) -> String {
        let newest_stable = self.releases.iter().find(|r| r.channel == game::Channel::Stable).map(|r| r.version.clone());
        let newest_installed = self.installs.first().map(|i| i.version.clone());
        match (newest_installed, newest_stable) {
            (Some(i), Some(s)) => {
                if util::cmp_versions(&i, &s).is_ge() { i } else { s }
            }
            (Some(i), None) => i,
            (None, Some(s)) => s,
            (None, None) => String::new(),
        }
    }

    pub fn task_for(&self, kind: &TaskKind) -> Option<&Task> {
        self.tasks.iter().find(|t| &t.kind == kind)
    }

    /// Asks before removing a mod, offering the libraries only it needed.
    pub fn confirm_remove_mod(&mut self, instance: &str, file: &str) {
        let libs = match (self.instance(instance), self.mods.get(instance)) {
            (Some(inst), Some(mods)) => instance::unused_libraries(inst, mods, file).into_iter().map(|f| (f, true)).collect(),
            _ => vec![],
        };
        self.dialog = Some(Dialog::ConfirmRemoveMod { instance: instance.to_string(), file: file.to_string(), libs });
    }

    pub fn is_installing_mod(&self, instance: &str, mod_key: &str) -> bool {
        self.tasks.iter().any(|t| matches!(&t.kind, TaskKind::InstallMod { instance: i, mod_key: k } if i == instance && k == mod_key))
    }

    /// Lower-cased mod ids present in an instance.
    pub fn installed_modids(&self, instance: &str) -> HashSet<String> {
        self.mods
            .get(instance)
            .map(|v| v.iter().map(|m| m.info.modid.to_lowercase()).collect())
            .unwrap_or_default()
    }

    pub fn tag_id_for(&self, version: &str) -> Option<i64> {
        self.version_tags.iter().find(|t| t.name == version).map(|t| t.tagid)
    }

    /// Compatible-mod set for a game version, loading it if necessary.
    pub fn compat_for(&mut self, version: &str) -> Option<Arc<HashSet<i64>>> {
        if let Some(c) = self.compat.get(version) {
            return Some(c.clone());
        }
        if !self.compat_loading.contains(version) {
            if let Some(tag) = self.tag_id_for(version) {
                self.compat_loading.insert(version.to_string());
                jobs::load_compat(&self.bus, version.to_string(), tag);
            }
        }
        None
    }

    pub fn detail(&mut self, key: &str) -> Option<Arc<ModDetail>> {
        if let Some(d) = self.details.get(key) {
            return Some(d.clone());
        }
        if !self.details_loading.contains(key) && !self.details_error.contains_key(key) {
            self.details_loading.insert(key.to_string());
            jobs::load_mod_detail(&self.bus, key.to_string());
        }
        None
    }

    pub fn rescan(&mut self, id: &str) {
        if let Some(inst) = self.instance(id).cloned() {
            self.scanning.insert(id.to_string());
            jobs::scan_mods(&self.bus, inst);
            self.worlds.insert(id.to_string(), instance::scan_worlds(self.instance(id).unwrap()));
        }
    }

    fn new_task(&mut self, kind: TaskKind, title: String, cancel: Option<Arc<AtomicBool>>) -> u64 {
        let id = self.next_task;
        self.next_task += 1;
        self.tasks.push(Task { id, kind, title, detail: "Starting…".into(), progress: None, cancel });
        id
    }

    pub fn toast(&mut self, kind: ToastKind, title: impl Into<String>, body: impl Into<String>) {
        let ttl = if kind == ToastKind::Error { 9.0 } else { 4.5 };
        let (title, body) = (title.into(), body.into());
        log_toast(kind, &title, &body);
        self.toasts.push(Toast { kind, title, body, born: -1.0, ttl, link: None, seq: 0 });
    }

    pub fn open_import_dialog(&mut self) {
        let version = self.found_installs.first().map(|i| i.version.clone()).unwrap_or_default();
        let taken = |n: &str| self.instances.iter().any(|i| i.name == n);
        let mut name = "Vintage Story".to_string();
        let mut n = 2;
        while taken(&name) {
            name = format!("Vintage Story {n}");
            n += 1;
        }
        self.dialog = Some(Dialog::ImportRegular { name, version, worlds: instance::WorldsMode::Copy });
    }

    /// keeps the start menu shortcut in sync with the setting and this exe
    pub fn sync_shortcut(&mut self) {
        if !cfg!(windows) || cfg!(test) || paths::root_from_env() {
            return;
        }
        if !self.cfg.start_menu_shortcut {
            if !self.cfg.shortcut_target.is_empty() {
                crate::shortcut::remove();
                self.cfg.shortcut_target.clear();
                self.cfg.save();
            }
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let exe_s = exe.display().to_string();
        let exists = crate::shortcut::start_menu_path().is_some_and(|p| p.exists());
        if exists && self.cfg.shortcut_target == exe_s {
            return;
        }
        // runs in the background. if it fails it's retried next start
        self.cfg.shortcut_target = exe_s.clone();
        self.cfg.save();
        std::thread::spawn(move || match crate::shortcut::create(&exe) {
            Ok(()) => crate::log::info(format!("Start menu shortcut points to {exe_s}")),
            Err(e) => crate::log::info(format!("Couldn't create the Start menu shortcut: {e}")),
        });
    }

    pub fn navigate(&mut self, v: View) {
        if self.view != v {
            let prev = std::mem::replace(&mut self.view, v);
            self.history.push(prev);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
            self.view_changed = -1.0;
            if matches!(self.view, View::Mod(_)) {
                self.detail_tab = 0;
            }
            if let View::Instance(id) = &self.view {
                let id = id.clone();
                self.mod_filter.clear();
                self.rescan(&id);
            }
        }
    }

    // ---- events from workers -----------------------------------------------------------

    fn pump_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ev);
        }
    }

    fn handle_event(&mut self, ev: Event) {
        match ev {
            Event::Catalog(r) => {
                self.catalog_loading = false;
                match r {
                    Ok(c) => {
                        self.catalog = Some(Arc::new(c));
                        self.catalog_error = None;
                        self.browse_key = None; // re-run search
                    }
                    Err(e) => {
                        if self.catalog.is_none() {
                            self.catalog_error = Some(e);
                        }
                    }
                }
            }
            Event::GameReleases(r) => {
                self.releases_loading = false;
                match r {
                    Ok(v) => {
                        self.releases = v;
                        self.releases_error = None;
                    }
                    Err(e) => self.releases_error = Some(e),
                }
            }
            Event::VersionTags(r) => {
                if let Ok(v) = r {
                    self.version_tags = v;
                }
            }
            Event::Compat { version, result } => {
                self.compat_loading.remove(&version);
                match result {
                    Ok(set) => {
                        self.compat.insert(version, Arc::new(set));
                        self.browse_key = None;
                    }
                    Err(e) => self.toast(ToastKind::Error, "Couldn't load compatibility info", e),
                }
            }
            Event::ModDetail { key, result } => {
                self.details_loading.remove(&key);
                match result {
                    Ok(d) => {
                        self.details.insert(key, Arc::new(d));
                    }
                    Err(e) => {
                        self.details_error.insert(key, e);
                    }
                }
            }
            Event::TaskProgress { id, detail, progress } => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    t.detail = detail;
                    t.progress = progress;
                }
            }
            Event::TaskDone { id, result } => {
                let Some(pos) = self.tasks.iter().position(|t| t.id == id) else { return };
                let task = self.tasks.remove(pos);
                match result {
                    Ok(msg) => {
                        let (title, body) = match msg.split_once('\n') {
                            Some((a, b)) => (a.to_string(), b.to_string()),
                            None => (msg, String::new()),
                        };
                        self.toast(ToastKind::Success, title, body);
                    }
                    Err(e) => {
                        crate::log::debug(format!("Task \"{}\" failed: {e}", task.title));
                        if e != "Cancelled" {
                            self.toast(ToastKind::Error, format!("{} failed", task.title), e);
                        }
                        if let TaskKind::InstallGame { version } = &task.kind {
                            let v = version.clone();
                            self.pending_launch.retain(|id| self.instances.iter().find(|i| &i.id == id).is_none_or(|i| i.game_version != v));
                        }
                    }
                }
            }
            Event::RegularFound { data, installs } => {
                self.regular = data;
                self.found_installs = installs;
                self.regular_checked = true;
                if let Some(s) = &mut self.setup {
                    s.found(self.regular.as_ref(), &self.found_installs);
                }
            }
            Event::InstanceImported(inst) => {
                let id = inst.id.clone();
                self.instances.insert(0, inst);
                // take over the regular login if there's none yet
                if self.account.is_none() {
                    if let Ok(name) = launch::import_default_login() {
                        crate::log::info(format!("Took over the login of the regular install ({name})"));
                    }
                    self.account = launch::account_name();
                }
                if self.cfg.browse_target.as_ref().is_none_or(|t| self.instance(t).is_none()) {
                    self.cfg.browse_target = Some(id.clone());
                    self.cfg.save();
                }
                // worlds may have moved, look again
                jobs::find_regular(&self.bus);
                self.rescan(&id);
                self.navigate(View::Instance(id));
            }
            Event::DepsNeeded { instance, mut needs } => {
                // Several installs finishing together (e.g. "Update all") share one prompt.
                let open = std::iter::once(&mut self.dialog).flatten().chain(self.queued_dialogs.iter_mut());
                for d in open {
                    if let Dialog::ConfirmDependencies { instance: i, needs: n, .. } = d {
                        if *i == instance {
                            needs.retain(|x| !n.iter().any(|y| y.file == x.file));
                            n.append(&mut needs);
                            return;
                        }
                    }
                }
                let d = Dialog::ConfirmDependencies { instance, needs, never: false };
                if self.dialog.is_none() {
                    self.dialog = Some(d);
                } else {
                    self.queued_dialogs.push(d);
                }
            }
            Event::ModsScanned { instance, mods } => {
                self.scanning.remove(&instance);
                // Drop manifest entries for files that no longer exist.
                if let Some(inst) = self.instance_mut(&instance) {
                    let files: HashSet<&str> = mods.iter().map(|m| m.file.as_str()).collect();
                    let before = inst.manifest.len();
                    inst.manifest.retain(|f, _| files.contains(f.as_str()));
                    if inst.manifest.len() != before {
                        let _ = inst.save();
                    }
                }
                if let Some(ups) = self.updates.get_mut(&instance) {
                    ups.retain(|file, u| mods.iter().any(|m| &m.file == file && m.info.version == u.current));
                }
                self.mods.insert(instance, mods);
            }
            Event::Manifest { instance, add, remove } => {
                if let Some(inst) = self.instance_mut(&instance) {
                    for f in remove {
                        inst.manifest.remove(&f);
                    }
                    for (f, e) in add {
                        inst.manifest.insert(f, e);
                    }
                    let _ = inst.save();
                }
            }
            Event::Updates { instance, updates } => {
                self.updates.insert(instance, updates);
            }
            Event::GameInstalled { install } => {
                let version = install.version.clone();
                self.refresh_installs();
                let waiting: Vec<String> = self
                    .pending_launch
                    .iter()
                    .filter(|id| self.instance(id).is_some_and(|i| i.game_version == version))
                    .cloned()
                    .collect();
                for id in waiting {
                    self.pending_launch.remove(&id);
                    self.actions.push(Action::Launch(id));
                }
            }
            Event::GameStarted { instance } => {
                if let Some(r) = self.running.get_mut(&instance) {
                    r.confirmed = true;
                }
                if let Some(inst) = self.instance_mut(&instance) {
                    inst.last_played = util::now_unix();
                    let _ = inst.save();
                    crate::log::info(format!("Started {} (Vintage Story {})", inst.name, inst.game_version));
                }
                self.instances.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(b.created.cmp(&a.created)));
            }
            Event::GameExited { instance, secs, code } => {
                self.running.remove(&instance);
                let mut name = String::new();
                if let Some(inst) = self.instance_mut(&instance) {
                    inst.playtime_secs += secs;
                    name = inst.name.clone();
                    // Remember the newest screenshot of this session for the Home backdrop.
                    let now = util::now_unix();
                    if let Some(shot) = instance::newest_screenshot(inst, inst.last_played - 5, now + 5) {
                        inst.last_screenshot = shot.display().to_string();
                    }
                    let _ = inst.save();
                }
                crate::log::info(format!("{name} closed after {}", util::fmt_duration(secs)));
                crate::log::debug(format!("Game exit code: {code:?}"));
                self.account = launch::account_name();
                if code.is_some_and(|c| c != 0) && secs < 120 {
                    let logs = self.instance(&instance).map(|i| i.logs_dir());
                    log_toast(ToastKind::Error, &format!("{name} closed unexpectedly"), "check the Logs tab of the instance");
                    self.toasts.push(Toast {
                        kind: ToastKind::Error,
                        title: format!("{name} closed unexpectedly"),
                        body: format!("Exit code {}. Check the Logs tab for details.", code.unwrap_or(-1)),
                        born: -1.0,
                        ttl: 12.0,
                        link: logs.map(|l| ("Open logs".to_string(), l.display().to_string())),
                        seq: 0,
                    });
                }
                if let Some(inst) = self.instance(&instance) {
                    self.worlds.insert(instance.clone(), instance::scan_worlds(inst));
                }
                self.log_for = None;
            }
            Event::LauncherUpdate(r) => self.launcher_update = Some(r),
            Event::LaunchFailed { instance, error } => {
                self.running.remove(&instance);
                self.toast(ToastKind::Error, "Couldn't start the game", error);
            }
        }
    }

    // ---- actions ---------------------------------------------------------------------

    fn process_actions(&mut self, ctx: &egui::Context) {
        let actions = std::mem::take(&mut self.actions);
        for a in actions {
            self.apply(a, ctx);
        }
    }

    fn apply(&mut self, a: Action, ctx: &egui::Context) {
        match a {
            Action::Navigate(v) => self.navigate(v),
            Action::Back => {
                if let Some(v) = self.history.pop() {
                    self.view = v;
                    self.view_changed = -1.0;
                }
            }
            Action::Launch(id) => self.launch(&id, ctx),
            Action::Stop(id) => {
                if let Some(r) = self.running.get(&id) {
                    r.kill.store(true, Ordering::Relaxed);
                }
            }
            Action::CreateInstance { name, version, color } => {
                let name = if name.trim().is_empty() { format!("Vintage Story {version}") } else { name };
                match instance::create(&name, &version, color) {
                    Ok(inst) => {
                        let id = inst.id.clone();
                        self.instances.insert(0, inst);
                        if launch::sync_login(&self.instances) {
                            self.account = launch::account_name();
                        }
                        if self.cfg.browse_target.is_none() {
                            self.cfg.browse_target = Some(id.clone());
                            self.cfg.save();
                        }
                        self.rescan(&id);
                        self.navigate(View::Instance(id));
                        self.toast(ToastKind::Success, "Instance created", format!("{name} is ready. Add some mods!"));
                    }
                    Err(e) => self.toast(ToastKind::Error, "Couldn't create instance", e),
                }
            }
            Action::DeleteInstance(id) => {
                if self.running.contains_key(&id) {
                    self.toast(ToastKind::Error, "Instance is running", "Close the game before deleting it.");
                    return;
                }
                if let Some(inst) = self.instance(&id).cloned() {
                    // Keep the login if this instance holds the newest one.
                    if launch::sync_login(&self.instances) {
                        self.account = launch::account_name();
                    }
                    match instance::delete(&inst) {
                        Ok(()) => {
                            self.instances.retain(|i| i.id != id);
                            self.mods.remove(&id);
                            self.updates.remove(&id);
                            self.worlds.remove(&id);
                            self.pending_launch.remove(&id);
                            if self.cfg.browse_target.as_deref() == Some(id.as_str()) {
                                self.cfg.browse_target = self.instances.first().map(|i| i.id.clone());
                                self.cfg.save();
                            }
                            self.history.retain(|v| v != &View::Instance(id.clone()));
                            if self.view == View::Instance(id) {
                                self.view = View::Library;
                            }
                            self.toast(ToastKind::Info, "Instance deleted", inst.name);
                        }
                        Err(e) => self.toast(ToastKind::Error, "Couldn't delete instance", e),
                    }
                }
            }
            Action::ImportRegular { name, version, worlds } => {
                let Some(data) = self.regular.as_ref().map(|r| r.dir.clone()) else { return };
                // reuse the regular game install instead of downloading
                if self.install_for(&version).is_none() {
                    if let Some(found) = self.found_installs.iter().find(|i| i.version == version).cloned() {
                        self.cfg.external_installs.push(found);
                        self.cfg.save();
                        self.refresh_installs();
                    }
                }
                let name = if name.trim().is_empty() { "Vintage Story".to_string() } else { name.trim().to_string() };
                let color = self.instances.len() % theme::AVATARS.len();
                let task = self.new_task(TaskKind::ImportRegular, "Import Vintage Story".into(), None);
                jobs::import_regular(&self.bus, task, data, name, version, color, worlds);
            }
            Action::DuplicateInstance(id) => {
                if let Some(inst) = self.instance(&id).cloned() {
                    match instance::duplicate(&inst) {
                        Ok(dup) => {
                            let nid = dup.id.clone();
                            self.instances.insert(0, dup);
                            self.rescan(&nid);
                            self.navigate(View::Instance(nid));
                            self.toast(ToastKind::Success, "Instance duplicated", "Mods and settings were copied (worlds were not).");
                        }
                        Err(e) => self.toast(ToastKind::Error, "Couldn't duplicate instance", e),
                    }
                }
            }
            Action::SaveInstance(id) => {
                if let Some(inst) = self.instance(&id) {
                    if let Err(e) = inst.save() {
                        self.toast(ToastKind::Error, "Couldn't save instance", e);
                    }
                }
            }
            Action::InstallMod { instance, mod_key, release } => {
                let Some(inst) = self.instance(&instance).cloned() else { return };
                if self.is_installing_mod(&instance, &mod_key) {
                    return;
                }
                let title = self
                    .catalog
                    .as_ref()
                    .and_then(|c| mod_key.parse::<i64>().ok().and_then(|id| c.by_modid(id)).or_else(|| c.by_modidstr(&mod_key)))
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| mod_key.clone());
                let task = self.new_task(
                    TaskKind::InstallMod { instance: instance.clone(), mod_key: mod_key.clone() },
                    format!("Install {title}"),
                    None,
                );
                jobs::install_mod(
                    &self.bus,
                    jobs::ModInstall {
                        task,
                        instance: inst,
                        mod_key,
                        release_id: release,
                        allow_pre: self.cfg.allow_prerelease_mods,
                        ask_deps: self.cfg.ask_dependencies,
                    },
                );
            }
            Action::ToggleMod { instance, file } => {
                let Some(inst) = self.instance(&instance).cloned() else { return };
                if let Some(m) = self.mods.get(&instance).and_then(|v| v.iter().find(|m| m.file == file)).cloned() {
                    match instance::set_enabled(&inst, &m, !m.enabled) {
                        Ok(()) => {
                            // Optimistic update so the switch reacts instantly.
                            if let Some(mm) = self.mods.get_mut(&instance).and_then(|v| v.iter_mut().find(|x| x.file == file)) {
                                mm.enabled = !mm.enabled;
                                let dir = if mm.enabled { inst.mods_dir() } else { inst.disabled_dir() };
                                mm.path = dir.join(&mm.file);
                            }
                        }
                        Err(e) => self.toast(ToastKind::Error, "Couldn't toggle mod", e),
                    }
                }
            }
            Action::RemoveMods { instance, files } => {
                let list: Vec<LocalMod> = self
                    .mods
                    .get(&instance)
                    .map(|v| v.iter().filter(|m| files.contains(&m.file)).cloned().collect())
                    .unwrap_or_default();
                let mut removed = vec![];
                for m in &list {
                    match instance::remove_mod(m) {
                        Ok(()) => removed.push(m),
                        Err(e) => self.toast(ToastKind::Error, "Couldn't remove mod", e),
                    }
                }
                if removed.is_empty() {
                    return;
                }
                if let Some(v) = self.mods.get_mut(&instance) {
                    v.retain(|x| !removed.iter().any(|r| r.file == x.file));
                }
                if let Some(inst) = self.instance_mut(&instance) {
                    for r in &removed {
                        inst.manifest.remove(&r.file);
                    }
                    let _ = inst.save();
                }
                let body = match removed.len() {
                    1 => removed[0].display_name().to_string(),
                    n => format!("{} and {} unused librar{}", removed[0].display_name(), n - 1, if n == 2 { "y" } else { "ies" }),
                };
                self.toast(ToastKind::Info, if removed.len() == 1 { "Mod removed" } else { "Mods removed" }, body);
            }
            Action::InstallDependencies { instance, only } => {
                let Some(inst) = self.instance(&instance).cloned() else { return };
                let kind = TaskKind::InstallDeps { instance: instance.clone() };
                if self.task_for(&kind).is_some() {
                    return;
                }
                let task = self.new_task(kind, format!("Install dependencies for {}", inst.name), None);
                jobs::install_dependencies(&self.bus, task, inst, self.cfg.allow_prerelease_mods, only);
            }
            Action::CheckUpdates(id) => {
                let Some(inst) = self.instance(&id).cloned() else { return };
                if self.task_for(&TaskKind::CheckUpdates { instance: id.clone() }).is_some() {
                    return;
                }
                let mods = self.mods.get(&id).cloned().unwrap_or_default();
                let task = self.new_task(TaskKind::CheckUpdates { instance: id.clone() }, format!("Check updates for {}", inst.name), None);
                jobs::check_updates(&self.bus, task, inst, mods, self.cfg.allow_prerelease_mods);
            }
            Action::UpdateAll(id) => {
                let ups: Vec<(String, UpdateInfo)> =
                    self.updates.get(&id).map(|m| m.iter().map(|(f, u)| (f.clone(), u.clone())).collect()).unwrap_or_default();
                for (file, u) in ups {
                    let key = self
                        .instance(&id)
                        .and_then(|i| i.manifest.get(&file))
                        .filter(|e| e.moddb_modid > 0)
                        .map(|e| e.moddb_modid.to_string())
                        .unwrap_or(u.modid.clone());
                    self.actions.push(Action::InstallMod { instance: id.clone(), mod_key: key, release: Some(u.releaseid) });
                }
            }
            Action::ImportFiles { instance, files } => {
                let Some(inst) = self.instance(&instance).cloned() else { return };
                let task = self.new_task(TaskKind::Import { instance: instance.clone() }, "Add mod files".into(), None);
                jobs::import_files(&self.bus, task, inst, files, self.cfg.allow_prerelease_mods, self.cfg.ask_dependencies);
            }
            Action::PickModFiles(instance) => {
                if let Some(files) = rfd::FileDialog::new()
                    .set_title("Add mod files")
                    .add_filter("Vintage Story mods", &["zip", "dll", "cs"])
                    .pick_files()
                {
                    self.actions.push(Action::ImportFiles { instance, files });
                }
            }
            Action::ShowAuthor(author) => {
                self.browse_author = Some(author);
                self.browse_text.clear();
                self.browse_tags.clear();
                self.browse_scroll_reset = true;
                self.navigate(View::Browse);
            }
            Action::PickInstanceIcon(id) => {
                if let Some(file) = rfd::FileDialog::new()
                    .set_title("Choose a picture for the instance")
                    .add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
                    .pick_file()
                {
                    if let Some(Err(e)) = self.instance_mut(&id).map(|inst| instance::set_icon(inst, &file)) {
                        self.toast(ToastKind::Error, "Couldn't use that picture", e);
                    }
                }
            }
            Action::ClearInstanceIcon(id) => {
                if let Some(Err(e)) = self.instance_mut(&id).map(instance::clear_icon) {
                    self.toast(ToastKind::Error, "Couldn't remove the picture", e);
                }
            }
            Action::InstallGame(version) => {
                if self.task_for(&TaskKind::InstallGame { version: version.clone() }).is_some() {
                    return;
                }
                let Some(rel) = self.release_for(&version).cloned() else {
                    self.toast(ToastKind::Error, "Unknown version", format!("Vintage Story {version} isn't available for download."));
                    return;
                };
                let cancel = Arc::new(AtomicBool::new(false));
                let task = self.new_task(TaskKind::InstallGame { version: version.clone() }, format!("Install Vintage Story {version}"), Some(cancel.clone()));
                jobs::install_game(&self.bus, task, rel, cancel);
            }
            Action::UninstallGame(version) => {
                let used: Vec<String> = self.instances.iter().filter(|i| i.game_version == version).map(|i| i.name.clone()).collect();
                match game::uninstall_managed(&version) {
                    Ok(()) => {
                        self.refresh_installs();
                        let body = if used.is_empty() {
                            String::new()
                        } else {
                            format!("{} instance(s) will reinstall it when launched.", used.len())
                        };
                        self.toast(ToastKind::Info, format!("Vintage Story {version} uninstalled"), body);
                    }
                    Err(e) => self.toast(ToastKind::Error, "Couldn't uninstall", e),
                }
            }
            Action::AddExternalInstall => {
                if let Some(dir) = rfd::FileDialog::new().set_title("Select your Vintage Story folder").pick_folder() {
                    if !game::exe_in(&dir).exists() {
                        self.toast(ToastKind::Error, "Not a Vintage Story folder", "Vintagestory.exe wasn't found in that folder.");
                        return;
                    }
                    let version = game::detect_version(&dir).unwrap_or_default();
                    if self.cfg.external_installs.iter().any(|e| e.path == dir) {
                        return;
                    }
                    if version.is_empty() {
                        self.dialog = Some(Dialog::EditInstallVersion { path: dir, version: String::new() });
                        return;
                    }
                    self.cfg.external_installs.push(Install { version: version.clone(), path: dir, managed: false });
                    self.cfg.save();
                    self.refresh_installs();
                    self.toast(ToastKind::Success, "Install added", format!("Vintage Story {version}"));
                }
            }
            Action::RemoveExternalInstall(path) => {
                self.cfg.external_installs.retain(|e| e.path != path);
                self.cfg.save();
                self.refresh_installs();
            }
            Action::OpenPath(p) => {
                let _ = std::fs::create_dir_all(&p);
                if let Err(e) = open::that_detached(&p) {
                    self.toast(ToastKind::Error, "Couldn't open folder", e.to_string());
                }
            }
            Action::OpenUrl(u) => {
                let _ = open::that_detached(&u);
            }
            Action::RefreshCatalog => {
                self.catalog_loading = true;
                jobs::load_catalog(&self.bus, true);
                jobs::load_version_tags(&self.bus);
                self.compat.clear();
            }
            Action::Rescan(id) => self.rescan(&id),
            Action::DeleteWorld { instance, path } => {
                let ok = path.starts_with(self.instance(&instance).map(|i| i.saves_dir()).unwrap_or_default());
                if ok && std::fs::remove_file(&path).is_ok() {
                    self.toast(ToastKind::Info, "World deleted", path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                } else {
                    self.toast(ToastKind::Error, "Couldn't delete world", path.display().to_string());
                }
                self.rescan(&instance);
            }
            Action::CancelLaunch(id) => {
                if !self.pending_launch.remove(&id) {
                    return;
                }
                let Some(version) = self.instance(&id).map(|i| i.game_version.clone()) else { return };
                let still_wanted = self
                    .pending_launch
                    .iter()
                    .any(|p| self.instances.iter().any(|i| &i.id == p && i.game_version == version));
                if !still_wanted {
                    let kind = TaskKind::InstallGame { version: version.clone() };
                    if let Some(t) = self.tasks.iter().find(|t| t.kind == kind) {
                        if let Some(c) = &t.cancel {
                            c.store(true, Ordering::Relaxed);
                        }
                    }
                }
                self.toast(ToastKind::Info, "Startup cancelled", format!("Vintage Story {version} won't be started."));
            }
            Action::CancelTask(id) => {
                if let Some(t) = self.tasks.iter().find(|t| t.id == id) {
                    if let Some(c) = &t.cancel {
                        c.store(true, Ordering::Relaxed);
                    }
                }
            }
            Action::Toast(k, t, b) => self.toast(k, t, b),
        }
    }

    fn launch(&mut self, id: &str, ctx: &egui::Context) {
        if self.running.contains_key(id) {
            return;
        }
        let Some(inst) = self.instance(id).cloned() else { return };
        let Some(install) = self.install_for(&inst.game_version).cloned() else {
            if self.release_for(&inst.game_version).is_some() {
                self.pending_launch.insert(id.to_string());
                self.actions.push(Action::InstallGame(inst.game_version.clone()));
                self.toast(
                    ToastKind::Info,
                    format!("Installing Vintage Story {}", inst.game_version),
                    "The game will start as soon as it's installed.",
                );
            } else if self.releases_loading {
                self.toast(ToastKind::Info, "One moment", "Still loading the list of game versions…");
            } else {
                self.toast(
                    ToastKind::Error,
                    format!("Vintage Story {} isn't installed", inst.game_version),
                    "Pick another game version in the instance settings, or add an existing install under Game versions.",
                );
            }
            return;
        };
        if let Some(message) = game::check_runtime(&install.path) {
            self.dialog = Some(Dialog::MissingRuntime { message });
            return;
        }
        let kill = Arc::new(AtomicBool::new(false));
        self.running.insert(id.to_string(), Running { started: std::time::Instant::now(), kill: kill.clone(), confirmed: false });
        jobs::run_game(&self.bus, inst, install.exe(), kill);
        if self.cfg.close_on_launch {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    // ---- frame ---------------------------------------------------------------------

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if dropped.is_empty() {
            return;
        }
        let target = match &self.view {
            View::Instance(id) => Some(id.clone()),
            _ => self.cfg.browse_target.clone(),
        };
        match target {
            Some(instance) => self.actions.push(Action::ImportFiles { instance, files: dropped }),
            None => self.toast(ToastKind::Error, "No instance", "Create an instance first, then drop mods onto it."),
        }
    }

    fn content(&mut self, ui: &mut Ui) {
        crate::views::home::lamp_background(ui.painter(), ui.max_rect());
        let now = ui.input(|i| i.time);
        if self.view_changed < 0.0 {
            self.view_changed = now;
        }
        let t = ((now - self.view_changed) / 0.16).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        ui.set_opacity(ease);
        match self.view.clone() {
            View::Home => self.ui_home(ui),
            View::Library => self.ui_library(ui),
            View::Instance(id) => self.ui_instance(ui, &id),
            View::Browse => self.ui_browse(ui),
            View::Mod(key) => self.ui_mod_detail(ui, &key),
            View::Versions => self.ui_versions(ui),
            View::Settings => self.ui_settings(ui),
        }
    }

    fn ui_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        for t in &mut self.toasts {
            if t.born < 0.0 {
                t.born = now;
                self.toast_seq += 1;
                t.seq = self.toast_seq;
            }
        }
        self.toasts.retain(|t| now - t.born < t.ttl);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let mut dismiss = None;
        let mut open_link = None;
        let screen = ctx.content_rect();
        let mut y = screen.bottom() - 18.0;
        for (i, t) in self.toasts.iter().enumerate().rev().take(4) {
            let age = now - t.born;
            let fade_in = (age / 0.18).clamp(0.0, 1.0) as f32;
            let fade_out = ((t.ttl - age) / 0.35).clamp(0.0, 1.0) as f32;
            let a = fade_in.min(fade_out);
            if a < 1.0 {
                ctx.request_repaint();
            }
            // Keyed by a per-toast number: the index shifts as toasts come and go, and two
            // toasts can be born in the same frame.
            let resp = egui::Area::new(egui::Id::unique(("toast", t.seq)))
                .order(egui::Order::Tooltip)
                .pivot(Align2::RIGHT_BOTTOM)
                .fixed_pos(egui::pos2(screen.right() - 18.0 + (1.0 - fade_in) * 24.0, y))
                .interactable(true)
                .show(ctx, |ui| {
                    ui.set_opacity(a);
                    egui::Frame::new()
                        .fill(SURFACE_HI)
                        .stroke(egui::Stroke::new(1.0, BORDER_HI))
                        .corner_radius(0)
                        .inner_margin(egui::Margin { left: 14, right: 8, top: 8, bottom: 8 })
                        .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(100) })
                        .show(ui, |ui| {
                            let (ic, col) = match t.kind {
                                ToastKind::Info => (icon::INFO, theme::accent()),
                                ToastKind::Success => (icon::CHECK, SUCCESS),
                                ToastKind::Error => (icon::ERROR, DANGER),
                            };
                            const ROW: f32 = 28.0; // the close button's height: every line centers on it
                            const TEXT_W: f32 = 292.0;
                            const ICON_W: f32 = 22.0;
                            // Title row: icon, title and close button share one centre line.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.set_min_height(ROW);
                                let (ir, _) = ui.allocate_exact_size(vec2(ICON_W, ROW), Sense::hover());
                                ui.painter().text(pos2(ir.left(), ir.center().y), Align2::LEFT_CENTER, ic, icons(16.0), col);
                                ui.allocate_ui_with_layout(vec2(TEXT_W, ROW), egui::Layout::left_to_right(Align::Center), |ui| {
                                    ui.set_min_size(vec2(TEXT_W, ROW));
                                    ui.add(egui::Label::new(strong(&t.title, 14.0)).wrap());
                                });
                                ui.add_space(6.0);
                                if Btn::ghost("").icon(icon::CLOSE).height(ROW).show(ui).clicked() {
                                    dismiss = Some(i);
                                }
                            });
                            if !t.body.is_empty() || t.link.is_some() {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(ICON_W);
                                    ui.vertical(|ui| {
                                        ui.set_width(TEXT_W);
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        if !t.body.is_empty() {
                                            ui.add(egui::Label::new(dim(&t.body).font(regular(13.0))).wrap());
                                        }
                                        if let Some((label, target)) = &t.link {
                                            if ui.link(egui::RichText::new(label).font(semibold(13.0)).color(theme::accent())).clicked() {
                                                open_link = Some(target.clone());
                                            }
                                        }
                                        ui.add_space(4.0);
                                    });
                                });
                            }
                        });
                });
            y -= resp.response.rect.height() + 10.0;
        }
        if let Some(i) = dismiss {
            self.toasts.remove(i);
        }
        if let Some(l) = open_link {
            self.actions.push(Action::OpenPath(PathBuf::from(l)));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.first_frame {
            self.first_frame = false;
            crate::window::init(frame);
        }
        self.pump_events();
        self.thumbs.pump(&ctx);
        self.handle_dropped_files(&ctx);

        if !self.running.is_empty() || !self.tasks.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        // Global shortcuts
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra1) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft))) {
            self.actions.push(Action::Back);
        }

        // Closing: either quit, or hide to the tray (also for Alt+F4 / taskbar close).
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && self.cfg.close_to_tray && !crate::window::quit_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_to_tray(&ctx);
        }

        egui::Panel::top("titlebar")
            .exact_size(crate::window::title_height())
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::TITLEBAR))
            .show(ui, |ui| {
                let update = self.launcher_update.as_ref().map(|r| format!("Update available  v{} → v{}", env!("CARGO_PKG_VERSION"), r.version));
                match crate::window::title_bar(ui, update.as_deref()) {
                    crate::window::TitleAction::Close => {
                        if self.cfg.close_to_tray {
                            self.hide_to_tray(&ctx);
                        } else {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    crate::window::TitleAction::Update => {
                        if let Some(r) = &self.launcher_update {
                            let _ = open::that_detached(&r.url);
                        }
                    }
                    crate::window::TitleAction::None => {}
                }
            });

        egui::Panel::left("sidebar")
            .exact_size(crate::window::SIDEBAR_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(SIDEBAR))
            .show(ui, |ui| self.ui_sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG))
            .show(ui, |ui| self.content(ui));

        self.ui_dialogs(&ctx);
        self.ui_setup(&ctx);
        self.ui_toasts(&ctx);
        self.ui_drop_overlay(&ctx);
        self.process_actions(&ctx);
        crate::window::resize_edges(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        BG.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cfg.save();
    }
}

impl App {
    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        if self.tray.is_none() {
            self.tray = crate::window::create_tray(ctx);
        }
        if self.tray.is_some() {
            crate::window::hide();
        } else {
            // No tray available: minimize instead of losing the window.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    fn ui_drop_overlay(&mut self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let t = ctx.animate_bool_with_time(egui::Id::unique("drop-overlay"), hovering, 0.15);
        if t <= 0.0 {
            return;
        }
        let target = match &self.view {
            View::Instance(id) => self.instance(id).map(|i| i.name.clone()),
            _ => self.cfg.browse_target.as_ref().and_then(|id| self.instance(id)).map(|i| i.name.clone()),
        };
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("drop-area")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let p = ui.painter();
            p.rect_filled(screen, 0, theme::alpha(BG, 0.85 * t));
            let inner = screen.shrink(24.0);
            p.rect_stroke(inner, 0, egui::Stroke::new(2.0, theme::alpha(theme::accent(), t)), egui::StrokeKind::Inside);
            p.text(inner.center() - vec2(0.0, 22.0), Align2::CENTER_CENTER, icon::IMPORT, icons(40.0), theme::alpha(theme::accent(), t));
            let msg = match &target {
                Some(n) => format!("Drop mod files to add them to {n}"),
                None => "Create an instance first".into(),
            };
            p.text(inner.center() + vec2(0.0, 28.0), Align2::CENTER_CENTER, msg, semibold(18.0), theme::alpha(TEXT, t));
        });
    }
}

/// Every message the launcher shows also goes to launcher.log.
fn log_toast(kind: ToastKind, title: &str, body: &str) {
    let lead = match kind {
        ToastKind::Error => "Problem: ",
        _ => "",
    };
    if body.is_empty() {
        crate::log::info(format!("{lead}{title}"));
    } else {
        crate::log::info(format!("{lead}{title}: {body}"));
    }
}
