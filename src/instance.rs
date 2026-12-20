//! Instances: an isolated Vintage Story data folder (mods, saves, settings, logs)
//! bound to a game version.

use crate::{paths, util};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

/// What the launcher remembers about a mod it installed from the ModDB.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct ManifestEntry {
    pub modid: String,
    #[serde(default)]
    pub moddb_modid: i64,
    #[serde(default)]
    pub assetid: i64,
    #[serde(default)]
    pub releaseid: i64,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub name: String,
    /// Installed automatically as a dependency of another mod.
    #[serde(default)]
    pub dependency: bool,
    /// When the mod was first installed (unix seconds); kept across updates. 0 = unknown.
    #[serde(default)]
    pub added: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub game_version: String,
    #[serde(default)]
    pub color: usize,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub last_played: i64,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub extra_args: String,
    #[serde(default = "yes")]
    pub share_login: bool,
    /// A custom picture for the instance's badge: a file in the instance folder
    /// ("icon-<time>.png"). Empty shows the colored badge with initials.
    #[serde(default)]
    pub icon: String,
    /// The newest in-game screenshot taken while this instance was running.
    #[serde(default)]
    pub last_screenshot: String,
    /// Keyed by mod file name (as found in the Mods folder).
    #[serde(default)]
    pub manifest: BTreeMap<String, ManifestEntry>,
}

fn yes() -> bool {
    true
}

impl Instance {
    pub fn dir(&self) -> PathBuf {
        paths::instances_dir().join(&self.id)
    }
    /// Thumbnail key of the custom badge picture, if there is one.
    pub fn icon_key(&self) -> Option<String> {
        (!self.icon.is_empty()).then(|| format!("file://{}", self.dir().join(&self.icon).display()))
    }
    pub fn data_dir(&self) -> PathBuf {
        self.dir().join("data")
    }
    pub fn mods_dir(&self) -> PathBuf {
        self.data_dir().join("Mods")
    }
    pub fn disabled_dir(&self) -> PathBuf {
        self.dir().join("disabled-mods")
    }
    pub fn saves_dir(&self) -> PathBuf {
        self.data_dir().join("Saves")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir().join("Logs")
    }

    pub fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(self.dir()).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = self.dir().join("instance.json.tmp");
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.dir().join("instance.json")).map_err(|e| e.to_string())
    }

    pub fn initials(&self) -> String {
        let words: Vec<&str> = self.name.split_whitespace().collect();
        let s: String = match words.len() {
            0 => "?".into(),
            1 => words[0].chars().take(2).collect(),
            _ => words.iter().take(2).filter_map(|w| w.chars().next()).collect(),
        };
        s.to_uppercase()
    }
}

pub fn create(name: &str, game_version: &str, color: usize) -> Result<Instance, String> {
    let inst = Instance {
        id: util::new_id(),
        name: name.trim().to_string(),
        game_version: game_version.to_string(),
        color,
        created: util::now_unix(),
        last_played: 0,
        playtime_secs: 0,
        extra_args: String::new(),
        share_login: true,
        icon: String::new(),
        last_screenshot: String::new(),
        manifest: BTreeMap::new(),
    };
    std::fs::create_dir_all(inst.mods_dir()).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(inst.disabled_dir()).map_err(|e| e.to_string())?;
    inst.save()?;
    Ok(inst)
}

pub fn load_all() -> Vec<Instance> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(paths::instances_dir()) {
        for e in rd.flatten() {
            let p = e.path().join("instance.json");
            if let Ok(text) = std::fs::read_to_string(&p) {
                if let Ok(mut inst) = serde_json::from_str::<Instance>(&text) {
                    // Folder name is the source of truth for the id.
                    inst.id = e.file_name().to_string_lossy().to_string();
                    out.push(inst);
                }
            }
        }
    }
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(b.created.cmp(&a.created)));
    out
}

pub fn delete(inst: &Instance) -> Result<(), String> {
    let dir = inst.dir();
    if !dir.starts_with(paths::instances_dir()) || inst.id.is_empty() {
        return Err("Refusing to delete a folder outside the instances folder".into());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not delete {}: {e}", dir.display()))
}

/// Copies mods, mod configs and settings (not worlds or logs) into a new instance.
pub fn duplicate(src: &Instance) -> Result<Instance, String> {
    let mut dup = create(&format!("{} (copy)", src.name), &src.game_version, (src.color + 1) % 8)?;
    dup.extra_args = src.extra_args.clone();
    dup.share_login = src.share_login;
    dup.manifest = src.manifest.clone();
    let copy = |a: PathBuf, b: PathBuf| -> Result<(), String> {
        if a.exists() {
            util::copy_dir(&a, &b).map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    copy(src.mods_dir(), dup.mods_dir())?;
    copy(src.disabled_dir(), dup.disabled_dir())?;
    copy(src.data_dir().join("ModConfig"), dup.data_dir().join("ModConfig"))?;
    let cs = src.data_dir().join("clientsettings.json");
    if cs.exists() {
        let _ = std::fs::copy(&cs, dup.data_dir().join("clientsettings.json"));
    }
    if !src.icon.is_empty() && std::fs::copy(src.dir().join(&src.icon), dup.dir().join(&src.icon)).is_ok() {
        dup.icon = src.icon.clone();
    }
    dup.save()?;
    Ok(dup)
}

/// what happens to the worlds on import
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldsMode {
    Copy,
    /// taken out of the regular install
    Move,
    Skip,
}

/// a regular vs data folder that can be imported
#[derive(Clone, Debug)]
pub struct RegularData {
    pub dir: PathBuf,
    pub mods: usize,
    pub worlds: usize,
    pub worlds_bytes: u64,
}

/// world folders
const WORLD_DIRS: [&str; 3] = ["saves", "backups", "maps"];
/// never imported
const SKIP_DIRS: [&str; 3] = ["logs", "cache", "crashreports"];

/// finds the regular vs data folder
pub fn find_regular_data() -> Option<RegularData> {
    find_regular_data_in(&paths::default_vs_data()?)
}

pub fn find_regular_data_in(dir: &Path) -> Option<RegularData> {
    let has = |n: &str| dir.join(n).exists();
    if !(has("clientsettings.json") || has("Mods") || has("Saves")) {
        return None;
    }
    let mods = std::fs::read_dir(dir.join("Mods"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    n.ends_with(".zip") || n.ends_with(".dll") || n.ends_with(".cs")
                })
                .count()
        })
        .unwrap_or(0);
    let worlds = std::fs::read_dir(dir.join("Saves"))
        .map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".vcdbs")).count())
        .unwrap_or(0);
    let worlds_bytes = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| WORLD_DIRS.contains(&e.file_name().to_string_lossy().to_lowercase().as_str()))
                .map(|e| util::dir_size(&e.path()))
                .sum()
        })
        .unwrap_or(0);
    Some(RegularData { dir: dir.to_path_buf(), mods, worlds, worlds_bytes })
}

/// copies a file or folder and reports progress
fn copy_tree(src: &Path, dst: &Path, done: &mut u64, report: &mut dyn FnMut(u64, &Path)) -> std::io::Result<()> {
    if src.is_file() {
        std::fs::copy(src, dst)?;
        *done += std::fs::metadata(dst).map(|m| m.len()).unwrap_or(0);
        report(*done, src);
        return Ok(());
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        copy_tree(&entry.path(), &dst.join(entry.file_name()), done, report)?;
    }
    Ok(())
}

fn size_of(p: &Path) -> u64 {
    if p.is_file() { std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) } else { util::dir_size(p) }
}

/// makes a new instance from a regular vs data folder.
/// the regular install only changes when worlds are moved.
pub fn import_regular(
    src: &Path,
    name: &str,
    game_version: &str,
    color: usize,
    worlds: WorldsMode,
    progress: &mut dyn FnMut(String, Option<f32>),
) -> Result<Instance, String> {
    let inst = create(name, game_version, color)?;
    if let Err(e) = import_into(&inst.data_dir(), src, worlds, progress) {
        // never delete a folder that might still hold moved worlds
        let has_worlds = std::fs::read_dir(inst.data_dir())
            .map(|rd| rd.flatten().any(|e| WORLD_DIRS.contains(&e.file_name().to_string_lossy().to_lowercase().as_str())))
            .unwrap_or(false);
        if worlds != WorldsMode::Move || !has_worlds {
            let _ = std::fs::remove_dir_all(inst.dir());
        }
        return Err(e);
    }
    Ok(inst)
}

fn import_into(data: &Path, src: &Path, worlds: WorldsMode, progress: &mut dyn FnMut(String, Option<f32>)) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let mut copy_items = Vec::new();
    let mut world_items = Vec::new();
    for e in std::fs::read_dir(src).map_err(|e| format!("Can't read {}: {e}", src.display()))?.flatten() {
        let lower = e.file_name().to_string_lossy().to_lowercase();
        if SKIP_DIRS.contains(&lower.as_str()) {
            continue;
        }
        if WORLD_DIRS.contains(&lower.as_str()) {
            world_items.push(e.path());
        } else {
            copy_items.push(e.path());
        }
    }
    if worlds == WorldsMode::Skip {
        world_items.clear();
    }
    let total: u64 = copy_items.iter().chain(&world_items).map(|p| size_of(p)).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut report = |done: u64, file: &Path| {
        if last.elapsed() >= std::time::Duration::from_millis(100) {
            last = std::time::Instant::now();
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            progress(format!("Copying {name}"), Some((done as f64 / total as f64).min(1.0) as f32));
        }
    };
    let target = |p: &Path| data.join(p.file_name().unwrap_or_default());

    // everything but worlds is always copied
    for p in &copy_items {
        copy_tree(p, &target(p), &mut done, &mut report).map_err(|e| format!("Copying {} failed: {e}", p.display()))?;
    }
    if worlds == WorldsMode::Copy {
        for p in &world_items {
            copy_tree(p, &target(p), &mut done, &mut report).map_err(|e| format!("Copying {} failed: {e}", p.display()))?;
        }
    }
    if worlds == WorldsMode::Move {
        // moved last. same drive = rename, else copy then delete.
        // if something fails, moved worlds go back.
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut copied: Vec<PathBuf> = Vec::new();
        let mut failure = None;
        for p in &world_items {
            let to = target(p);
            if std::fs::rename(p, &to).is_ok() {
                done += size_of(&to);
                moved.push((p.clone(), to));
                continue;
            }
            if let Err(e) = copy_tree(p, &to, &mut done, &mut report) {
                failure = Some(format!("Moving {} failed: {e}", p.display()));
                break;
            }
            copied.push(p.clone());
        }
        if let Some(e) = failure {
            for (from, to) in moved.iter().rev() {
                let _ = std::fs::rename(to, from);
            }
            return Err(e);
        }
        for p in &copied {
            let _ = std::fs::remove_dir_all(p);
        }
    }
    progress("Finishing".into(), Some(1.0));
    Ok(())
}

/// Makes `src` (PNG, JPEG, GIF, WebP or BMP) the instance's badge picture: center-cropped to
/// a square and stored in the instance folder as a 256 px PNG.
pub fn set_icon(inst: &mut Instance, src: &Path) -> Result<(), String> {
    let img = image::open(src).map_err(|e| format!("Can't read that image: {e}"))?;
    let side = img.width().min(img.height()).max(1);
    let img = img
        .crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side)
        .resize_exact(256, 256, image::imageops::FilterType::Lanczos3);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    // A new name each time, so the cached texture of the old picture is never reused.
    let name = format!("icon-{stamp}.png");
    img.to_rgba8().save_with_format(inst.dir().join(&name), image::ImageFormat::Png).map_err(|e| format!("Can't save the picture: {e}"))?;
    let old = std::mem::replace(&mut inst.icon, name);
    if !old.is_empty() {
        let _ = std::fs::remove_file(inst.dir().join(old));
    }
    inst.save()
}

/// Removes the badge picture (the colored badge with initials is shown again).
pub fn clear_icon(inst: &mut Instance) -> Result<(), String> {
    let old = std::mem::take(&mut inst.icon);
    if !old.is_empty() {
        let _ = std::fs::remove_file(inst.dir().join(old));
    }
    inst.save()
}

/// Where the game saves screenshots: Pictures\Vintagestory (shared by every install), and
/// the data folder's Screenshots folder in case a version keeps them per data path.
pub fn screenshot_dirs(inst: &Instance) -> Vec<PathBuf> {
    let mut v = vec![inst.data_dir().join("Screenshots")];
    if let Some(p) = dirs::picture_dir() {
        v.push(p.join("Vintagestory"));
    }
    v
}

/// The newest screenshot whose file time lies in `from..=to` (unix seconds).
pub fn newest_screenshot(inst: &Instance, from: i64, to: i64) -> Option<PathBuf> {
    let mut best: Option<(i64, PathBuf)> = None;
    for dir in screenshot_dirs(inst) {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                continue;
            }
            let Some(t) = e.metadata().ok().and_then(|m| m.modified().ok()) else { continue };
            let t = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            if t >= from && t <= to && best.as_ref().is_none_or(|(bt, _)| t > *bt) {
                best = Some((t, path));
            }
        }
    }
    best.map(|(_, p)| p)
}

// ---------------------------------------------------------------------------------------
// Mods on disk

#[derive(Clone, Debug, Default)]
pub struct ModInfo {
    pub modid: String,
    pub name: String,
    pub version: String,
    pub authors: Vec<String>,
    pub description: String,
    pub side: String,
    pub kind: String,
    pub website: String,
    pub dependencies: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct LocalMod {
    pub file: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub is_dir: bool,
    pub size: u64,
    pub info: ModInfo,
    pub has_icon: bool,
    /// Whether `info` came from a modinfo.json (vs. guessed from the file name).
    pub has_info: bool,
    /// When the file appeared in the instance (unix seconds; creation time where the
    /// system keeps one, else the last write).
    pub created: i64,
    /// Last write of the file (unix seconds).
    pub modified: i64,
}

impl LocalMod {
    pub fn display_name(&self) -> &str {
        if self.info.name.is_empty() { &self.file } else { &self.info.name }
    }
    /// Thumbnail key for the mod's embedded icon.
    pub fn icon_key(&self) -> Option<String> {
        if !self.has_icon {
            return None;
        }
        Some(if self.is_dir {
            format!("file://{}", self.path.join("modicon.png").display())
        } else {
            format!("zip://{}!modicon.png", self.path.display())
        })
    }
}

/// Built-in "mods" that are part of the game and never need installing.
pub fn is_builtin_dependency(modid: &str) -> bool {
    matches!(modid.to_lowercase().as_str(), "game" | "survival" | "creative" | "essentials")
}

fn get_ci<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    v.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}

fn str_ci(v: &serde_json::Value, key: &str) -> String {
    match get_ci(v, key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub fn parse_modinfo(text: &str) -> Option<ModInfo> {
    let text = text.trim_start_matches('\u{feff}');
    let v: serde_json::Value = json5::from_str(text).or_else(|_| serde_json::from_str(text)).ok()?;
    let authors = match get_ci(&v, "authors") {
        Some(serde_json::Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(serde_json::Value::String(s)) => vec![s.clone()],
        _ => {
            let a = str_ci(&v, "author");
            if a.is_empty() { vec![] } else { vec![a] }
        }
    };
    let dependencies = match get_ci(&v, "dependencies") {
        Some(serde_json::Value::Object(m)) => m
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
            .collect(),
        _ => vec![],
    };
    let name = str_ci(&v, "name");
    let mut modid = str_ci(&v, "modid");
    if modid.is_empty() {
        // The game derives a mod id from the name when none is given.
        modid = name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    }
    Some(ModInfo {
        modid,
        name,
        version: str_ci(&v, "version"),
        authors,
        description: str_ci(&v, "description"),
        side: str_ci(&v, "side"),
        kind: str_ci(&v, "type"),
        website: str_ci(&v, "website"),
        dependencies,
    })
}

/// Reads mod metadata from a zip file: its modinfo.json, or else the `[ModInfo]`
/// attribute of a code mod's .dll / .cs inside it.
pub fn read_zip_info(path: &Path) -> (Option<ModInfo>, bool) {
    let Ok(f) = std::fs::File::open(path) else { return (None, false) };
    let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return (None, false) };
    let mut info = None;
    let mut has_icon = false;
    let names: Vec<String> = zip.file_names().filter_map(|r| r.ok().map(|c| c.to_string())).collect();
    for n in &names {
        let lower = n.to_lowercase();
        if lower == "modinfo.json" {
            if let Ok(mut e) = zip.by_name(n) {
                let mut s = String::new();
                if e.read_to_string(&mut s).is_ok() {
                    info = parse_modinfo(&s);
                }
            }
        } else if lower == "modicon.png" {
            has_icon = true;
        }
    }
    if info.is_none() {
        // Code mods without modinfo.json: look at assemblies/sources at the zip root.
        for n in &names {
            let lower = n.to_lowercase();
            let root = !lower.contains('/') || lower.starts_with("src/");
            if !root || !(lower.ends_with(".dll") || lower.ends_with(".cs")) {
                continue;
            }
            let Ok(mut e) = zip.by_name(n) else { continue };
            if e.size() > 64 * 1024 * 1024 {
                continue;
            }
            let mut buf = Vec::new();
            if e.read_to_end(&mut buf).is_err() {
                continue;
            }
            info = if lower.ends_with(".dll") {
                crate::dotnet::read_dll_info(&buf)
            } else {
                crate::dotnet::read_cs_info(&String::from_utf8_lossy(&buf))
            };
            if info.is_some() {
                break;
            }
        }
    }
    (info, has_icon)
}

/// Reads mod metadata from any mod on disk (zip, dll, cs or folder).
pub fn read_mod_info(path: &Path) -> Option<ModInfo> {
    if path.is_dir() {
        return std::fs::read_to_string(path.join("modinfo.json")).ok().and_then(|t| parse_modinfo(&t));
    }
    let lower = path.to_string_lossy().to_lowercase();
    if lower.ends_with(".zip") {
        read_zip_info(path).0
    } else if lower.ends_with(".dll") {
        crate::dotnet::read_dll_info(&std::fs::read(path).ok()?)
    } else if lower.ends_with(".cs") {
        crate::dotnet::read_cs_info(&std::fs::read_to_string(path).ok()?)
    } else {
        None
    }
}

pub fn read_zip_entry(path: &Path, entry: &str) -> Option<Vec<u8>> {
    let f = std::fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(f)).ok()?;
    let name = zip.file_names().filter_map(|r| r.ok().map(|c| c.to_string())).find(|n| n.eq_ignore_ascii_case(entry))?;
    let mut e = zip.by_name(&name).ok()?;
    let mut buf = Vec::new();
    e.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// (created, modified) of a file in unix seconds; 0 where unknown.
pub fn file_times(path: &Path) -> (i64, i64) {
    let secs = |t: std::io::Result<std::time::SystemTime>| {
        t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
    };
    match std::fs::metadata(path) {
        Ok(m) => {
            let modified = secs(m.modified());
            let created = secs(m.created());
            (if created > 0 { created } else { modified }, modified)
        }
        Err(_) => (0, 0),
    }
}

/// For each installed mod's modid (lowercase), the names of the other installed mods that
/// list it as a dependency. The game itself ("game", "survival", "creative") is left out.
pub fn required_by(mods: &[LocalMod]) -> std::collections::HashMap<String, Vec<String>> {
    let mut out: std::collections::HashMap<String, Vec<String>> = Default::default();
    for m in mods {
        for (dep, _) in &m.info.dependencies {
            let d = dep.to_lowercase();
            if matches!(d.as_str(), "game" | "survival" | "creative") || d == m.info.modid.to_lowercase() {
                continue;
            }
            let list = out.entry(d).or_default();
            let name = m.display_name().to_string();
            if !list.contains(&name) {
                list.push(name);
            }
        }
    }
    for v in out.values_mut() {
        v.sort_by_key(|n| n.to_lowercase());
    }
    out
}

fn is_mod_file(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".zip") || l.ends_with(".dll") || l.ends_with(".cs")
}

fn scan_dir(dir: &Path, enabled: bool, out: &mut Vec<LocalMod>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        let file = e.file_name().to_string_lossy().to_string();
        if file.starts_with('.') {
            continue;
        }
        let is_dir = path.is_dir();
        if !is_dir && !is_mod_file(&file) {
            continue;
        }
        let (info, has_icon, size) = if is_dir {
            let info = std::fs::read_to_string(path.join("modinfo.json")).ok().and_then(|t| parse_modinfo(&t));
            if info.is_none() {
                continue; // not a mod folder
            }
            (info, path.join("modicon.png").exists(), util::dir_size(&path))
        } else if file.to_lowercase().ends_with(".zip") {
            let (i, icon) = read_zip_info(&path);
            (i, icon, e.metadata().map(|m| m.len()).unwrap_or(0))
        } else {
            (read_mod_info(&path), false, e.metadata().map(|m| m.len()).unwrap_or(0))
        };
        let has_info = info.is_some();
        let info = info.unwrap_or_else(|| {
            let stem = Path::new(&file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            ModInfo { name: stem.clone(), modid: stem.to_lowercase(), ..Default::default() }
        });
        let (created, modified) = file_times(&path);
        out.push(LocalMod { file, path, enabled, is_dir, size, info, has_icon, has_info, created, modified });
    }
}

/// Lists every mod of an instance, enabled and disabled.
pub fn scan_mods(inst: &Instance) -> Vec<LocalMod> {
    let mut out = Vec::new();
    scan_dir(&inst.mods_dir(), true, &mut out);
    scan_dir(&inst.disabled_dir(), false, &mut out);
    // Prefer the launcher's manifest for mods whose zip has no readable modinfo (e.g. dll mods).
    for m in &mut out {
        if let Some(entry) = inst.manifest.get(&m.file) {
            if !m.has_info {
                if !entry.modid.is_empty() {
                    m.info.modid = entry.modid.clone();
                }
                if !entry.name.is_empty() {
                    m.info.name = entry.name.clone();
                }
                m.info.version = entry.version.clone();
            }
        }
    }
    out.sort_by(|a, b| a.display_name().to_lowercase().cmp(&b.display_name().to_lowercase()));
    out
}

/// A dependency problem of an enabled mod.
#[derive(Clone, Debug, PartialEq)]
pub enum DepIssue {
    /// Not in the instance at all.
    Missing,
    /// Present but disabled (the file name of the disabled copy).
    Disabled(String),
    /// Present but older than required.
    Outdated { have: String },
}

#[derive(Clone, Debug)]
pub struct DepProblem {
    pub modid: String,
    pub min: String,
    /// Display name and file of the mod that needs it.
    pub needed_by: String,
    pub needed_by_file: String,
    pub issue: DepIssue,
}

/// Every unmet dependency of the enabled mods.
pub fn dependency_problems(mods: &[LocalMod]) -> Vec<DepProblem> {
    let mut out: Vec<DepProblem> = vec![];
    for m in mods.iter().filter(|m| m.enabled) {
        for (dep, min) in &m.info.dependencies {
            let d = dep.to_lowercase();
            if is_builtin_dependency(&d) {
                continue;
            }
            let enabled = mods.iter().find(|x| x.enabled && x.info.modid.eq_ignore_ascii_case(&d));
            let issue = match enabled {
                Some(x) if util::meets_min(&x.info.version, min) => continue,
                Some(x) => DepIssue::Outdated { have: x.info.version.clone() },
                None => match mods.iter().find(|x| !x.enabled && x.info.modid.eq_ignore_ascii_case(&d)) {
                    Some(x) => DepIssue::Disabled(x.file.clone()),
                    None => DepIssue::Missing,
                },
            };
            // One row per dependency, keeping the strictest requirement.
            if let Some(prev) = out.iter_mut().find(|p| p.modid == d) {
                if util::cmp_versions(min, &prev.min) == std::cmp::Ordering::Greater {
                    prev.min = min.clone();
                    prev.needed_by = m.display_name().to_string();
                    prev.needed_by_file = m.file.clone();
                    prev.issue = issue;
                }
                continue;
            }
            out.push(DepProblem {
                modid: d,
                min: min.clone(),
                needed_by: m.display_name().to_string(),
                needed_by_file: m.file.clone(),
                issue,
            });
        }
    }
    out
}

/// Libraries the launcher installed as dependencies that nothing would need any more
/// once `removing` is gone. Includes libraries only those libraries needed.
pub fn unused_libraries(inst: &Instance, mods: &[LocalMod], removing: &str) -> Vec<String> {
    let mut gone: Vec<String> = vec![removing.to_string()];
    let mut found = vec![];
    loop {
        let needed_by = |pred: &dyn Fn(&LocalMod) -> bool| -> HashSet<String> {
            mods.iter()
                .filter(|m| pred(m))
                .flat_map(|m| m.info.dependencies.iter().map(|(d, _)| d.to_lowercase()))
                .collect()
        };
        let still = needed_by(&|m| !gone.contains(&m.file));
        let freed = needed_by(&|m| gone.contains(&m.file));
        let more: Vec<String> = mods
            .iter()
            .filter(|m| !gone.contains(&m.file))
            .filter(|m| inst.manifest.get(&m.file).is_some_and(|e| e.dependency))
            .filter(|m| {
                let id = m.info.modid.to_lowercase();
                freed.contains(&id) && !still.contains(&id)
            })
            .map(|m| m.file.clone())
            .collect();
        if more.is_empty() {
            return found;
        }
        gone.extend(more.iter().cloned());
        found.extend(more);
    }
}

/// Moves a mod between the active Mods folder and the launcher's disabled folder.
pub fn set_enabled(inst: &Instance, m: &LocalMod, enabled: bool) -> Result<(), String> {
    if m.enabled == enabled {
        return Ok(());
    }
    let target_dir = if enabled { inst.mods_dir() } else { inst.disabled_dir() };
    std::fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
    let target = target_dir.join(&m.file);
    if target.exists() {
        return Err(format!("{} already exists in the target folder", m.file));
    }
    std::fs::rename(&m.path, &target).map_err(|e| format!("Could not move {}: {e}", m.file))
}

pub fn remove_mod(m: &LocalMod) -> Result<(), String> {
    if m.is_dir {
        std::fs::remove_dir_all(&m.path)
    } else {
        std::fs::remove_file(&m.path)
    }
    .map_err(|e| format!("Could not remove {}: {e}", m.file))
}

// ---------------------------------------------------------------------------------------
// Worlds

#[derive(Clone, Debug)]
pub struct World {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub modified: i64,
}

pub fn scan_worlds(inst: &Instance) -> Vec<World> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(inst.saves_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("vcdbs")) {
                let md = e.metadata().ok();
                out.push(World {
                    name: p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                    size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                    modified: md
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0),
                    path: p,
                });
            }
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

/// Last `max_lines` lines of the instance's main client log.
pub fn read_log_tail(inst: &Instance, file: &str, max_lines: usize) -> Option<String> {
    let text = std::fs::read(inst.logs_dir().join(file)).ok()?;
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    Some(lines[start..].join("\n"))
}

pub fn log_files(inst: &Instance) -> Vec<String> {
    let mut v: Vec<(String, i64)> = std::fs::read_dir(inst.logs_dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "log"))
                .map(|e| {
                    let m = e
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    (e.file_name().to_string_lossy().to_string(), m)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| {
        let pri = |n: &str| if n == "client-main.log" { 0 } else if n.contains("crash") { 1 } else { 2 };
        pri(&a.0).cmp(&pri(&b.0)).then(b.1.cmp(&a.1))
    });
    v.into_iter().map(|(n, _)| n).collect()
}

#[cfg(all(test, local_tests))]
#[path = "tests/instance.rs"]
mod tests;
