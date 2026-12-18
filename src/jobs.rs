//! Background work. Everything slow (network, disk scans, the game process) runs on
//! worker threads and reports back to the UI thread through [`Event`]s.

use crate::game::{self, GameRelease, Install};
use crate::instance::{self, Instance, LocalMod, ManifestEntry};
use crate::moddb::{self, Catalog, Compat, GameVersionTag, ModDetail};
use crate::{launch, net, util};
use crossbeam_channel::Sender;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub modid: String,
    pub current: String,
    pub latest: String,
    pub releaseid: i64,
}

pub enum Event {
    Catalog(Result<Catalog, String>),
    GameReleases(Result<Vec<GameRelease>, String>),
    VersionTags(Result<Vec<GameVersionTag>, String>),
    Compat { version: String, result: Result<HashSet<i64>, String> },
    ModDetail { key: String, result: Result<ModDetail, String> },
    TaskProgress { id: u64, detail: String, progress: Option<f32> },
    TaskDone { id: u64, result: Result<String, String> },
    ModsScanned { instance: String, mods: Vec<LocalMod> },
    Manifest { instance: String, add: Vec<(String, ManifestEntry)>, remove: Vec<String> },
    Updates { instance: String, updates: HashMap<String, UpdateInfo> },
    GameInstalled { install: Install },
    GameStarted { instance: String },
    GameExited { instance: String, secs: u64, code: Option<i32> },
    LaunchFailed { instance: String, error: String },
    /// Mods were installed whose dependencies are still missing; the user is asked first.
    DepsNeeded { instance: String, needs: Vec<NeededDeps> },
    /// A newer Saga Launcher release exists on GitHub.
    LauncherUpdate(LauncherRelease),
}

#[derive(Clone, Debug)]
pub struct LauncherRelease {
    pub version: String,
    pub url: String,
}

/// Checks GitHub for a newer release of the launcher. Quiet on failure (offline, rate
/// limited, no releases yet): it only writes a line to debug.log.
pub fn check_launcher_update(bus: &Bus) {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        html_url: String,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }
    bus.spawn(|bus| {
        let url = "https://api.github.com/repos/ay01337/saga_launcher/releases/latest";
        match net::get_json::<Release>(url) {
            Ok(r) if !r.draft && !r.prerelease => {
                let latest = r.tag_name.trim_start_matches(['v', 'V']).to_string();
                let current = env!("CARGO_PKG_VERSION");
                if util::cmp_versions(&latest, current) == std::cmp::Ordering::Greater {
                    crate::log::info(format!("Saga Launcher {latest} is available (you have {current})"));
                    bus.send(Event::LauncherUpdate(LauncherRelease { version: latest, url: r.html_url }));
                } else {
                    crate::log::debug(format!("Launcher is up to date ({current}, latest release {latest})"));
                }
            }
            Ok(_) => {}
            Err(e) => crate::log::debug(format!("Update check failed: {e}")),
        }
    });
}

/// A freshly installed mod and the dependencies (modid, minimum version) it still needs.
#[derive(Clone, Debug)]
pub struct NeededDeps {
    pub owner: String,
    pub version: String,
    pub file: String,
    pub deps: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct Bus {
    tx: Sender<Event>,
    ctx: egui::Context,
}

impl Bus {
    pub fn new(tx: Sender<Event>, ctx: egui::Context) -> Self {
        Bus { tx, ctx }
    }
    pub fn send(&self, e: Event) {
        let _ = self.tx.send(e);
        self.ctx.request_repaint();
    }
    pub fn progress(&self, id: u64, detail: impl Into<String>, progress: Option<f32>) {
        self.send(Event::TaskProgress { id, detail: detail.into(), progress });
    }
    pub fn spawn(&self, f: impl FnOnce(Bus) + Send + 'static) {
        let bus = self.clone();
        std::thread::spawn(move || f(bus));
    }
}

// ---------------------------------------------------------------------------------------
// Simple fetches

pub fn load_catalog(bus: &Bus, force_refresh: bool) {
    bus.spawn(move |bus| {
        if !force_refresh {
            if let Some(c) = moddb::load_cached_catalog() {
                let stale = util::now_unix() - c.fetched_at > 6 * 3600;
                bus.send(Event::Catalog(Ok(c)));
                if !stale {
                    return;
                }
            }
        }
        bus.send(Event::Catalog(moddb::refresh_catalog()));
    });
}

pub fn load_game_releases(bus: &Bus) {
    bus.spawn(|bus| bus.send(Event::GameReleases(game::fetch_releases())));
}

pub fn load_version_tags(bus: &Bus) {
    bus.spawn(|bus| bus.send(Event::VersionTags(moddb::fetch_game_version_tags())));
}

pub fn load_compat(bus: &Bus, version: String, tagid: i64) {
    bus.spawn(move |bus| {
        let result = moddb::fetch_compatible(tagid);
        bus.send(Event::Compat { version, result });
    });
}

pub fn load_mod_detail(bus: &Bus, key: String) {
    bus.spawn(move |bus| {
        let result = moddb::fetch_mod(&key);
        bus.send(Event::ModDetail { key, result });
    });
}

pub fn scan_mods(bus: &Bus, inst: Instance) {
    bus.spawn(move |bus| {
        let mods = instance::scan_mods(&inst);
        bus.send(Event::ModsScanned { instance: inst.id.clone(), mods });
    });
}

// ---------------------------------------------------------------------------------------
// Mod installation (with dependencies)

pub struct ModInstall {
    pub task: u64,
    pub instance: Instance,
    /// Numeric ModDB mod id, asset id or string mod id.
    pub mod_key: String,
    pub release_id: Option<i64>,
    pub allow_pre: bool,
    /// Ask before downloading dependencies instead of installing them right away.
    pub ask_deps: bool,
}

fn safe_file_name(name: &str, fallback: &str) -> String {
    let n: String = Path::new(name)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    if n.trim().is_empty() { fallback.to_string() } else { n }
}

/// Picks the release to install for a dependency that must be at least `min`.
/// Prefers the usual choice for the instance's game version; when that's too old, the
/// best release that meets the minimum (pre-releases allowed if nothing else does).
fn pick_with_min<'a>(
    releases: &'a [moddb::Release],
    gv: &str,
    allow_pre: bool,
    min: &str,
) -> Option<(&'a moddb::Release, Compat, bool)> {
    let usual = moddb::best_release(releases, gv, allow_pre);
    if let Some((r, c)) = usual {
        if util::meets_min(&r.modversion, min) {
            return Some((r, c, true));
        }
    }
    let ok: Vec<moddb::Release> = releases.iter().filter(|r| util::meets_min(&r.modversion, min)).cloned().collect();
    let pick = moddb::best_release(&ok, gv, allow_pre).or_else(|| moddb::best_release(&ok, gv, true));
    if let Some((r, c)) = pick {
        let r = releases.iter().find(|x| x.releaseid == r.releaseid)?;
        return Some((r, c, true));
    }
    // Nothing for this game version meets the minimum: the newest release that does.
    if let Some(r) = releases
        .iter()
        .filter(|r| !r.mainfile.is_empty() && util::meets_min(&r.modversion, min))
        .max_by(|a, b| util::cmp_versions(&a.modversion, &b.modversion))
    {
        return Some((r, Compat::Manual, true));
    }
    usual.map(|(r, c)| (r, c, false))
}

struct InstallCtx<'a> {
    bus: &'a Bus,
    task: u64,
    inst: &'a Instance,
    allow_pre: bool,
    local: Vec<LocalMod>,
    /// modid (lowercase) → version of every mod in the instance, including ones installed now.
    present: HashMap<String, String>,
    /// (modid, minimum) pairs already tried, so impossible requirements can't loop.
    attempted: HashSet<(String, String)>,
    add: Vec<(String, ManifestEntry)>,
    remove: Vec<String>,
    warnings: Vec<String>,
    installed_names: Vec<String>,
    /// When set, mods installed directly don't pull in dependencies; what they need is
    /// collected here instead so the user can be asked.
    ask_deps: bool,
    needs: Vec<NeededDeps>,
}

impl<'a> InstallCtx<'a> {
    fn new(bus: &'a Bus, task: u64, inst: &'a Instance, allow_pre: bool) -> Self {
        let local = instance::scan_mods(inst);
        let present = local.iter().map(|m| (m.info.modid.to_lowercase(), m.info.version.clone())).collect();
        InstallCtx {
            bus,
            task,
            inst,
            allow_pre,
            local,
            present,
            attempted: HashSet::new(),
            add: vec![],
            remove: vec![],
            warnings: vec![],
            installed_names: vec![],
            ask_deps: false,
            needs: vec![],
        }
    }

    fn install(&mut self, key: &str, release_id: Option<i64>, as_dependency: bool, min: &str) -> Result<(), String> {
        self.attempted.insert((key.to_lowercase(), min.to_string()));
        self.bus.progress(self.task, format!("Looking up {key}…"), None);
        let detail = moddb::fetch_mod(key)?;
        let gv = &self.inst.game_version;
        let (release, compat) = match release_id {
            Some(id) => (
                detail.releases.iter().find(|r| r.releaseid == id).ok_or("That release no longer exists")?,
                Compat::Manual,
            ),
            None => match pick_with_min(&detail.releases, gv, self.allow_pre, min) {
                Some((r, c, meets)) => {
                    if !meets {
                        self.warnings.push(format!(
                            "{} {min} or newer is required, but the newest release for {gv} is {}",
                            detail.name, r.modversion
                        ));
                    } else if c == Compat::Manual {
                        self.warnings.push(format!(
                            "{} {} is needed (requires {min}+), but it isn't marked for {gv}",
                            detail.name, r.modversion
                        ));
                    }
                    (r, c)
                }
                None if as_dependency => {
                    // Better a probably-working dependency than a broken mod.
                    let newest = detail
                        .releases
                        .iter()
                        .filter(|r| !r.mainfile.is_empty())
                        .max_by(|a, b| a.created.cmp(&b.created))
                        .ok_or_else(|| format!("{} has no downloadable files", detail.name))?;
                    self.warnings.push(format!("{} has no release for {gv}; installed {}", detail.name, newest.modversion));
                    (newest, Compat::Manual)
                }
                None => {
                    let newest = detail.releases.iter().map(|r| r.version_range()).next().unwrap_or_default();
                    return Err(format!(
                        "{} has no release for Vintage Story {gv} (latest supports {newest}). Pick a version manually from the mod's Versions tab.",
                        detail.name
                    ));
                }
            },
        };
        if compat == Compat::SameMinor {
            self.warnings.push(format!(
                "{} {} isn't marked for {gv}, but supports {}",
                detail.name,
                release.modversion,
                release.version_range()
            ));
        }
        let modid = if release.modidstr.is_empty() { detail.primary_modidstr() } else { release.modidstr.clone() };
        let modid_l = modid.to_lowercase();
        let file_name = safe_file_name(&release.filename, &format!("{modid}-{}.zip", release.modversion));
        // A dependency that's already at least as new as anything we could get stays as is.
        if as_dependency {
            if let Some(have) = self.present.get(&modid_l) {
                if util::cmp_versions(have, &release.modversion) != std::cmp::Ordering::Less {
                    return Ok(());
                }
            }
        }

        // Replace older copies of the same mod (enabled or disabled).
        let mut target_dir = self.inst.mods_dir();
        for m in self.local.iter().filter(|m| !modid_l.is_empty() && m.info.modid.to_lowercase() == modid_l) {
            if !m.enabled {
                target_dir = self.inst.disabled_dir();
            }
            if m.file != file_name || m.path.parent() != Some(target_dir.as_path()) {
                instance::remove_mod(m)?;
            }
            self.remove.push(m.file.clone());
        }
        self.local.retain(|m| modid_l.is_empty() || m.info.modid.to_lowercase() != modid_l);
        // A dependency that replaces a mod the user installed themselves stays theirs, and an
        // update or version change of a library stays a library.
        let previous: Vec<bool> = self
            .inst
            .manifest
            .values()
            .filter(|e| e.modid.eq_ignore_ascii_case(&modid))
            .map(|e| e.dependency)
            .collect();
        // An update keeps the date the mod was first added.
        let added = self
            .inst
            .manifest
            .values()
            .filter(|e| e.modid.eq_ignore_ascii_case(&modid) && e.added > 0)
            .map(|e| e.added)
            .min()
            .unwrap_or_else(util::now_unix);
        let is_dependency = if as_dependency {
            !previous.contains(&false)
        } else {
            release_id.is_some() && previous.contains(&true)
        };

        let dest = target_dir.join(&file_name);
        let label = format!("Downloading {} {}", detail.name, release.modversion);
        let bus = self.bus;
        let task = self.task;
        net::download_file(&release.download_url()?, &dest, None, |done, total| {
            let frac = total.map(|t| done as f32 / t.max(1) as f32);
            bus.progress(task, label.clone(), frac);
        })?;

        let info = instance::read_mod_info(&dest);
        self.remove.retain(|f| f != &file_name);
        self.add.push((
            file_name.clone(),
            ManifestEntry {
                modid: info.as_ref().map(|i| i.modid.clone()).filter(|s| !s.is_empty()).unwrap_or(modid.clone()),
                moddb_modid: detail.modid,
                assetid: detail.assetid,
                releaseid: release.releaseid,
                version: release.modversion.clone(),
                name: detail.name.clone(),
                dependency: is_dependency,
                added,
            },
        ));
        self.present.insert(modid_l, release.modversion.clone());
        if let Some(i) = &info {
            self.present.insert(i.modid.to_lowercase(), release.modversion.clone());
        }
        self.installed_names.push(detail.name.clone());
        // Track the new file so a later, stricter requirement in this run replaces it.
        self.local.push(LocalMod {
            file: file_name,
            path: dest.clone(),
            enabled: target_dir == self.inst.mods_dir(),
            is_dir: false,
            size: std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
            has_info: info.is_some(),
            info: info.clone().unwrap_or_else(|| instance::ModInfo {
                modid: modid.clone(),
                version: release.modversion.clone(),
                ..Default::default()
            }),
            has_icon: false,
            created: util::now_unix(),
            modified: util::now_unix(),
        });

        if let Some(info) = info {
            if self.ask_deps && !as_dependency {
                let deps = self.unmet(&info.dependencies);
                if !deps.is_empty() {
                    let file = self.local.last().map(|m| m.file.clone()).unwrap_or_default();
                    self.needs.push(NeededDeps { owner: detail.name.clone(), version: release.modversion.clone(), file, deps });
                }
            } else {
                self.resolve(&detail.name, &info.dependencies);
            }
        }
        Ok(())
    }

    /// The dependencies in `deps` that would have to be downloaded or upgraded.
    fn unmet(&self, deps: &[(String, String)]) -> Vec<(String, String)> {
        deps.iter()
            .filter(|(dep, min)| {
                let d = dep.to_lowercase();
                d != "game"
                    && !instance::is_builtin_dependency(&d)
                    && !self.present.get(&d).is_some_and(|have| util::meets_min(have, min))
            })
            .cloned()
            .collect()
    }

    /// Installs or upgrades whatever `deps` (modid, minimum version) needs.
    fn resolve(&mut self, owner: &str, deps: &[(String, String)]) {
        for (dep, min) in deps {
            let d = dep.to_lowercase();
            if d == "game" {
                if !util::meets_min(&self.inst.game_version, min) {
                    self.warnings.push(format!(
                        "{owner} needs Vintage Story {min} or newer (this instance uses {})",
                        self.inst.game_version
                    ));
                }
                continue;
            }
            if instance::is_builtin_dependency(&d) {
                continue;
            }
            if let Some(have) = self.present.get(&d) {
                if util::meets_min(have, min) {
                    if let Some(m) = self.local.iter().find(|m| m.info.modid.eq_ignore_ascii_case(&d) && !m.enabled) {
                        self.warnings.push(format!("{owner} needs {}, which is disabled", m.display_name()));
                    }
                    continue;
                }
            }
            if !self.attempted.insert((d.clone(), min.clone())) {
                continue;
            }
            if let Err(e) = self.install(dep, None, true, min) {
                self.warnings.push(format!("Dependency '{dep}' of {owner}: {e}"));
            }
        }
    }

    fn finish(self, result: Result<(), String>, summary: impl FnOnce(&[String]) -> String) -> Result<String, String> {
        let InstallCtx { bus, inst, add, remove, warnings, installed_names, needs, .. } = self;
        bus.send(Event::Manifest { instance: inst.id.clone(), add, remove });
        if !needs.is_empty() {
            bus.send(Event::DepsNeeded { instance: inst.id.clone(), needs });
        }
        scan_mods(bus, inst.clone());
        result.map(|_| {
            let mut s = summary(&installed_names);
            if !warnings.is_empty() {
                s.push('\n');
                s.push_str(&warnings.join("\n"));
            }
            s
        })
    }
}

fn plural_deps(n: usize) -> String {
    format!("{n} dependenc{}", if n == 1 { "y" } else { "ies" })
}

pub fn install_mod(bus: &Bus, req: ModInstall) {
    bus.spawn(move |bus| {
        let mut cx = InstallCtx::new(&bus, req.task, &req.instance, req.allow_pre);
        cx.ask_deps = req.ask_deps;
        let result = cx.install(&req.mod_key, req.release_id, false, "");
        let result = cx.finish(result, |names| match names.len() {
            0 => "Nothing to install".to_string(),
            1 => format!("Installed {}", names[0]),
            n => format!("Installed {} and {}", names[0], plural_deps(n - 1)),
        });
        bus.send(Event::TaskDone { id: req.task, result });
    });
}

/// Installs or upgrades the dependencies of mods already in the instance.
pub fn install_dependencies(bus: &Bus, task: u64, inst: Instance, allow_pre: bool, only: Option<Vec<String>>) {
    bus.spawn(move |bus| {
        let mut cx = InstallCtx::new(&bus, task, &inst, allow_pre);
        let owners: Vec<(String, Vec<(String, String)>)> = cx
            .local
            .iter()
            .filter(|m| m.enabled)
            .filter(|m| only.as_ref().is_none_or(|o| o.contains(&m.file)))
            .map(|m| (m.display_name().to_string(), m.info.dependencies.clone()))
            .collect();
        for (owner, deps) in owners {
            cx.resolve(&owner, &deps);
        }
        let result = cx.finish(Ok(()), |names| match names.len() {
            0 => "Nothing to install".to_string(),
            n => format!("Installed {}: {}", plural_deps(n), names.join(", ")),
        });
        bus.send(Event::TaskDone { id: task, result });
    });
}

/// Copies local mod files (drag & drop / file picker) into an instance, then installs
/// whatever they depend on.
pub fn import_files(bus: &Bus, task: u64, inst: Instance, files: Vec<std::path::PathBuf>, allow_pre: bool, ask_deps: bool) {
    bus.spawn(move |bus| {
        let mut copied = vec![];
        let mut errors = vec![];
        for f in &files {
            let Some(name) = f.file_name() else { continue };
            let lower = name.to_string_lossy().to_lowercase();
            if !(lower.ends_with(".zip") || lower.ends_with(".dll") || lower.ends_with(".cs")) {
                errors.push(format!("{} isn't a mod file (.zip, .dll or .cs)", name.to_string_lossy()));
                continue;
            }
            bus.progress(task, format!("Copying {}", name.to_string_lossy()), None);
            let dest = inst.mods_dir().join(name);
            match std::fs::copy(f, &dest) {
                Ok(_) => copied.push(dest),
                Err(e) => errors.push(format!("{}: {e}", name.to_string_lossy())),
            }
        }
        if copied.is_empty() {
            scan_mods(&bus, inst);
            let result = if errors.is_empty() { Ok("Nothing to add".into()) } else { Err(errors.join("\n")) };
            bus.send(Event::TaskDone { id: task, result });
            return;
        }
        let n = copied.len();
        let mut cx = InstallCtx::new(&bus, task, &inst, allow_pre);
        for path in &copied {
            if let Some(info) = instance::read_mod_info(path) {
                let owner = if info.name.is_empty() { info.modid.clone() } else { info.name.clone() };
                if ask_deps {
                    let deps = cx.unmet(&info.dependencies);
                    if !deps.is_empty() {
                        let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                        cx.needs.push(NeededDeps { owner, version: info.version.clone(), file, deps });
                    }
                } else {
                    cx.resolve(&owner, &info.dependencies);
                }
            }
        }
        cx.warnings.extend(errors);
        let result = cx.finish(Ok(()), |names| {
            let mut s = format!("Added {n} mod file{}", if n == 1 { "" } else { "s" });
            if !names.is_empty() {
                s.push_str(&format!(" and {}", plural_deps(names.len())));
            }
            s
        });
        bus.send(Event::TaskDone { id: task, result });
    });
}

// ---------------------------------------------------------------------------------------
// Update checks

pub fn check_updates(bus: &Bus, task: u64, inst: Instance, mods: Vec<LocalMod>, allow_pre: bool) {
    bus.spawn(move |bus| {
        let candidates: Vec<LocalMod> = mods.into_iter().filter(|m| !m.info.modid.is_empty()).collect();
        let total = candidates.len().max(1);
        let done = std::sync::atomic::AtomicUsize::new(0);
        let found = std::sync::Mutex::new(HashMap::new());
        let queue = std::sync::Mutex::new(candidates.into_iter());
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| loop {
                    let next = queue.lock().unwrap().next();
                    let Some(m) = next else { break };
                    let key = inst
                        .manifest
                        .get(&m.file)
                        .filter(|e| e.moddb_modid > 0)
                        .map(|e| e.moddb_modid.to_string())
                        .unwrap_or_else(|| m.info.modid.clone());
                    if let Ok(detail) = moddb::fetch_mod(&key) {
                        if let Some((rel, _)) = moddb::best_release(&detail.releases, &inst.game_version, allow_pre) {
                            let newer = util::cmp_versions(&rel.modversion, &m.info.version) == std::cmp::Ordering::Greater;
                            if newer && !m.info.version.is_empty() {
                                found.lock().unwrap().insert(
                                    m.file.clone(),
                                    UpdateInfo {
                                        modid: m.info.modid.clone(),
                                        current: m.info.version.clone(),
                                        latest: rel.modversion.clone(),
                                        releaseid: rel.releaseid,
                                    },
                                );
                            }
                        }
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    bus.progress(task, format!("Checked {d} of {total}"), Some(d as f32 / total as f32));
                });
            }
        });
        let updates = found.into_inner().unwrap();
        let n = updates.len();
        bus.send(Event::Updates { instance: inst.id.clone(), updates });
        bus.send(Event::TaskDone {
            id: task,
            result: Ok(match n {
                0 => "All mods are up to date".into(),
                1 => "1 update available".into(),
                n => format!("{n} updates available"),
            }),
        });
    });
}

// ---------------------------------------------------------------------------------------
// Game installs

pub fn install_game(bus: &Bus, task: u64, rel: GameRelease, cancel: Arc<AtomicBool>) {
    bus.spawn(move |bus| {
        let result = game::install_release(&rel, &cancel, |detail, p| bus.progress(task, detail, p));
        match result {
            Ok(install) => {
                bus.send(Event::GameInstalled { install });
                bus.send(Event::TaskDone { id: task, result: Ok(format!("Vintage Story {} installed", rel.version)) });
            }
            Err(e) => bus.send(Event::TaskDone { id: task, result: Err(e) }),
        }
    });
}

// ---------------------------------------------------------------------------------------
// Running the game

pub fn run_game(bus: &Bus, inst: Instance, exe: std::path::PathBuf, kill: Arc<AtomicBool>) {
    bus.spawn(move |bus| {
        let mut child = match launch::spawn(&inst, &exe) {
            Ok(c) => c,
            Err(error) => {
                bus.send(Event::LaunchFailed { instance: inst.id.clone(), error });
                return;
            }
        };
        bus.send(Event::GameStarted { instance: inst.id.clone() });
        let started = Instant::now();
        let code = loop {
            if kill.load(Ordering::Relaxed) {
                let _ = child.kill();
            }
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) => std::thread::sleep(Duration::from_millis(400)),
                Err(_) => break None,
            }
        };
        launch::capture_login(&inst);
        bus.send(Event::GameExited { instance: inst.id.clone(), secs: started.elapsed().as_secs(), code });
        scan_mods(&bus, inst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(id: i64, v: &str, tags: &[&str], created: &str) -> moddb::Release {
        moddb::Release {
            releaseid: id,
            mainfile: "x".into(),
            modversion: v.into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            created: created.into(),
            ..Default::default()
        }
    }

    #[test]
    fn picks_release_meeting_minimum() {
        let rs = vec![
            rel(1, "1.0.0", &["1.22.7"], "2025-01-01"),
            rel(2, "1.1.0-rc.1", &["1.22.7"], "2025-02-01"),
            rel(3, "1.2.0", &["1.23.0"], "2025-03-01"),
        ];
        // No minimum: the usual stable pick.
        assert_eq!(pick_with_min(&rs, "1.22.7", false, "").unwrap().0.releaseid, 1);
        // Needs a pre-release for this game version.
        let (r, c, ok) = pick_with_min(&rs, "1.22.7", false, "1.1.0-rc.1").unwrap();
        assert_eq!((r.releaseid, c, ok), (2, Compat::Exact, true));
        // Only a release for another game version meets it.
        let (r, c, ok) = pick_with_min(&rs, "1.22.7", false, "1.2.0").unwrap();
        assert_eq!((r.releaseid, c, ok), (3, Compat::Manual, true));
        // Nothing meets it: the usual pick, flagged.
        let (r, _, ok) = pick_with_min(&rs, "1.22.7", false, "9.0.0").unwrap();
        assert_eq!((r.releaseid, ok), (1, false));
    }

    #[test]
    fn minimum_versions() {
        assert!(util::meets_min("1.0.0", ""));
        assert!(util::meets_min("1.0.0", "*"));
        assert!(util::meets_min("", "2.0.0"));
        assert!(util::meets_min("1.0.0", "1.0.0-rc.1"));
        assert!(!util::meets_min("1.0.0-rc.1", "1.0.0"));
        assert!(!util::meets_min("1.9.9", "2.0"));
    }

    /// Applies events like the app would, until the task finishes.
    fn wait(rx: &crossbeam_channel::Receiver<Event>, inst: &mut Instance) -> Result<String, String> {
        wait_asked(rx, inst).0
    }

    /// Like `wait`, also returning the dependency prompts the job raised.
    fn wait_asked(rx: &crossbeam_channel::Receiver<Event>, inst: &mut Instance) -> (Result<String, String>, Vec<NeededDeps>) {
        let mut asked = vec![];
        loop {
            match rx.recv_timeout(Duration::from_secs(300)).expect("timed out") {
                Event::Manifest { add, remove, .. } => {
                    for f in remove {
                        inst.manifest.remove(&f);
                    }
                    inst.manifest.extend(add);
                }
                Event::TaskProgress { detail, .. } => eprintln!("  … {detail}"),
                Event::TaskDone { result, .. } => return (result, asked),
                Event::DepsNeeded { needs, .. } => asked.extend(needs),
                _ => {}
            }
        }
    }

    /// End to end against the live ModDB. Run with SAGA_HOME set to a scratch folder and
    /// SAGA_TEST_IMPORT to a folder with CarryOn-*.zip and the compiled TestMod.dll:
    /// `cargo test live_dependency_flow -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_dependency_flow() {
        assert!(std::env::var_os("SAGA_HOME").is_some(), "set SAGA_HOME to a scratch folder");
        let src = std::path::PathBuf::from(std::env::var("SAGA_TEST_IMPORT").unwrap());
        let (tx, rx) = crossbeam_channel::unbounded();
        let bus = Bus::new(tx, egui::Context::default());
        let mut inst = instance::create("Dep Test", "1.22.7", 0).unwrap();
        let files: Vec<_> = std::fs::read_dir(&src).unwrap().flatten().map(|e| e.path()).collect();

        // 1. Importing local files asks before pulling in their dependencies; proceeding
        //    installs them (CarryOnLib needs a pre-release).
        import_files(&bus, 1, inst.clone(), files, false, true);
        let (res, asked) = wait_asked(&rx, &mut inst);
        eprintln!("import: {res:?}\nasked: {asked:?}");
        assert!(!instance::scan_mods(&inst).iter().any(|m| m.info.modid == "carryonlib"), "nothing downloaded before asking");
        assert!(asked.iter().any(|n| n.deps.iter().any(|(d, _)| d == "carryonlib")));
        let only = asked.iter().map(|n| n.file.clone()).collect();
        install_dependencies(&bus, 3, inst.clone(), false, Some(only));
        eprintln!("proceed: {:?}", wait(&rx, &mut inst));
        let mods = instance::scan_mods(&inst);
        for m in &mods {
            eprintln!("  {} {} dep={:?}", m.file, m.info.version, inst.manifest.get(&m.file).map(|e| e.dependency));
        }
        let lib = mods.iter().find(|m| m.info.modid == "carryonlib").expect("carryonlib installed");
        assert!(util::meets_min(&lib.info.version, "1.0.0-rc.1"));
        assert!(inst.manifest.get(&lib.file).unwrap().dependency);
        let testmod = mods.iter().find(|m| m.info.modid == "testmod").expect("dll mod read");
        assert_eq!(testmod.info.version, "1.4.2");
        let problems = instance::dependency_problems(&mods);
        eprintln!("problems: {problems:?}");
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].modid, "optionalthing");

        // 2. Library cleanup: CarryOnLib is still needed by TestMod, then not.
        let carryon = mods.iter().find(|m| m.info.modid == "carryon").unwrap();
        assert!(instance::unused_libraries(&inst, &mods, &carryon.file).is_empty());
        let without: Vec<LocalMod> = mods.iter().filter(|m| m.file != testmod.file).cloned().collect();
        assert_eq!(instance::unused_libraries(&inst, &without, &carryon.file), vec![lib.file.clone()]);

        // 3. A stricter requirement upgrades the library (or explains why it can't).
        std::fs::write(
            inst.mods_dir().join("Strict.cs"),
            "[assembly: ModInfo(\"Strict\", \"strict\", Version = \"1.0.0\")]\n[assembly: ModDependency(\"carryonlib\", \"1.0.0\")]",
        )
        .unwrap();
        let mods = instance::scan_mods(&inst);
        let problems = instance::dependency_problems(&mods);
        eprintln!("problems: {problems:?}");
        install_dependencies(&bus, 2, inst.clone(), false, None);
        eprintln!("fix: {:?}", wait(&rx, &mut inst));
        for m in instance::scan_mods(&inst) {
            eprintln!("  {} {}", m.file, m.info.version);
        }
        let _ = instance::delete(&inst);
    }
}
