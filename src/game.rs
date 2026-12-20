//! Game versions: the official release list, launcher-managed installs and
//! existing ("external") installs the user already has.
//!
//! Vintage Story ships a Windows *installer* (Inno Setup) rather than a zip, so a
//! managed install runs that installer silently into `versions/<version>`.
//! Because the installer also registers itself (uninstall entry, URL protocol
//! handlers, shortcuts), we snapshot those before and restore them afterwards so
//! a regular Vintage Story install on the same machine is left untouched.

use crate::{net, paths, util};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const VERSIONS_URL: &str = "https://api.vintagestory.at/stable-unstable.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
    Stable,
    Unstable,
}

#[derive(Clone, Debug)]
pub struct GameRelease {
    pub version: String,
    pub channel: Channel,
    pub url: String,
    pub md5: String,
    pub size_label: String,
    pub file_name: String,
}

#[derive(Deserialize)]
struct PlatformFile {
    filename: String,
    #[serde(default)]
    filesize: String,
    #[serde(default)]
    md5: String,
    urls: BTreeMap<String, String>,
}

/// Fetches all official versions that have a Windows installer, newest first.
pub fn fetch_releases() -> Result<Vec<GameRelease>, String> {
    let map: BTreeMap<String, BTreeMap<String, serde_json::Value>> = net::get_json(VERSIONS_URL)?;
    let mut out = Vec::new();
    for (version, platforms) in map {
        let Some(win) = platforms.get("windows") else { continue };
        let Ok(f) = serde_json::from_value::<PlatformFile>(win.clone()) else { continue };
        let Some(url) = f.urls.get("cdn").or_else(|| f.urls.values().next()).cloned() else { continue };
        let channel = if url.contains("/unstable/") || version.contains("-rc") || version.contains("-pre") {
            Channel::Unstable
        } else {
            Channel::Stable
        };
        out.push(GameRelease {
            version,
            channel,
            url,
            md5: f.md5.to_lowercase(),
            size_label: f.filesize,
            file_name: f.filename,
        });
    }
    out.sort_by(|a, b| util::cmp_versions(&b.version, &a.version));
    Ok(out)
}

/// A game install the launcher can start.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Install {
    pub version: String,
    pub path: PathBuf,
    /// Managed installs live in the launcher's `versions` folder and can be uninstalled by it.
    pub managed: bool,
}

impl Install {
    pub fn exe(&self) -> PathBuf {
        exe_in(&self.path)
    }
}

pub fn exe_in(dir: &Path) -> PathBuf {
    let a = dir.join("Vintagestory.exe");
    if a.exists() {
        return a;
    }
    let b = dir.join("VintageStory.exe");
    if b.exists() {
        return b;
    }
    a
}

pub fn managed_dir(version: &str) -> PathBuf {
    paths::versions_dir().join(version)
}

/// Lists launcher-managed installs (folders in `versions/` that contain the game).
pub fn scan_managed() -> Vec<Install> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(paths::versions_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && exe_in(&p).exists() {
                out.push(Install {
                    version: e.file_name().to_string_lossy().to_string(),
                    path: p,
                    managed: true,
                });
            }
        }
    }
    out.sort_by(|a, b| util::cmp_versions(&b.version, &a.version));
    out
}

/// Detects the version of an existing install from the executable's version resource.
pub fn detect_version(dir: &Path) -> Option<String> {
    let exe = exe_in(dir);
    if !exe.exists() {
        return None;
    }
    #[cfg(windows)]
    {
        if let Some(v) = win::product_version(&exe) {
            return Some(v);
        }
    }
    None
}

/// The default install of the official installer, if present.
pub fn detect_default_install() -> Option<Install> {
    let dir = paths::default_vs_install()?;
    if !exe_in(&dir).exists() {
        return None;
    }
    let version = detect_version(&dir).unwrap_or_else(|| "unknown".into());
    Some(Install { version, path: dir, managed: false })
}

/// regular vs installs (default folder, uninstall list, program files).
/// launcher-managed versions are left out.
pub fn detect_installs() -> Vec<Install> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    dirs.extend(paths::default_vs_install());
    #[cfg(windows)]
    dirs.extend(win::registered_install_dirs());
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(var) {
            dirs.push(PathBuf::from(&pf).join("Vintagestory"));
            dirs.push(PathBuf::from(pf).join("Vintage Story"));
        }
    }
    let managed = paths::versions_dir();
    let mut out: Vec<Install> = Vec::new();
    for dir in dirs {
        if dir.starts_with(&managed) || !exe_in(&dir).exists() {
            continue;
        }
        let key = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
        if out.iter().any(|i| key(&i.path) == key(&dir)) {
            continue;
        }
        let version = detect_version(&dir).unwrap_or_else(|| "unknown".into());
        out.push(Install { version, path: dir, managed: false });
    }
    out.sort_by(|a, b| util::cmp_versions(&b.version, &a.version));
    out
}

/// Checks whether the .NET runtime the game needs is installed.
/// Returns `Some(message)` when something is missing.
pub fn check_runtime(install_dir: &Path) -> Option<String> {
    let cfg_path = std::fs::read_dir(install_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .is_some_and(|n| n.starts_with("vintagestory") && n.ends_with(".runtimeconfig.json"))
        })?;
    let text = std::fs::read_to_string(cfg_path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let opts = v.get("runtimeOptions")?;
    if opts.get("includedFrameworks").is_some() {
        return None; // self-contained
    }
    let mut frameworks: Vec<serde_json::Value> = Vec::new();
    if let Some(f) = opts.get("framework") {
        frameworks.push(f.clone());
    }
    if let Some(serde_json::Value::Array(fs)) = opts.get("frameworks") {
        frameworks.extend(fs.iter().cloned());
    }
    let roll_forward_major = opts
        .get("rollForward")
        .and_then(|r| r.as_str())
        .is_some_and(|r| r.eq_ignore_ascii_case("major") || r.eq_ignore_ascii_case("latestmajor"));
    for f in frameworks {
        let name = f.get("name").and_then(|n| n.as_str()).unwrap_or("");
        let version = f.get("version").and_then(|n| n.as_str()).unwrap_or("");
        let major = version.split('.').next().unwrap_or("");
        if name.is_empty() || major.is_empty() {
            continue;
        }
        let installed = installed_runtime_majors(name);
        let need: u32 = major.parse().unwrap_or(0);
        let ok = installed.iter().any(|&m| m == need || (roll_forward_major && m > need));
        if !ok {
            return Some(format!(
                "This version of Vintage Story needs the .NET {major} runtime ({name}), which isn't installed."
            ));
        }
    }
    None
}

fn installed_runtime_majors(framework: &str) -> Vec<u32> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("DOTNET_ROOT") {
        roots.push(PathBuf::from(d));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        roots.push(PathBuf::from(pf).join("dotnet"));
    }
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".dotnet"));
    }
    let mut majors = Vec::new();
    for r in roots {
        if let Ok(rd) = std::fs::read_dir(r.join("shared").join(framework)) {
            for e in rd.flatten() {
                if let Some(m) = e.file_name().to_string_lossy().split('.').next().and_then(|m| m.parse().ok()) {
                    majors.push(m);
                }
            }
        }
    }
    majors
}

pub fn dotnet_download_url(message: &str) -> String {
    let major = message
        .split(".NET ")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .unwrap_or("");
    if major.is_empty() {
        "https://dotnet.microsoft.com/download/dotnet".into()
    } else {
        format!("https://dotnet.microsoft.com/download/dotnet/{major}.0")
    }
}

/// Downloads and silently installs a game version into `versions/<version>`.
pub fn install_release(
    rel: &GameRelease,
    cancel: &AtomicBool,
    mut progress: impl FnMut(&str, Option<f32>),
) -> Result<Install, String> {
    #[cfg(not(windows))]
    {
        let _ = (rel, cancel, &mut progress);
        return Err("Installing game versions is only supported on Windows for now.".into());
    }
    #[cfg(windows)]
    {
        let installer = paths::installers_dir().join(&rel.file_name);
        let have = installer.exists()
            && !rel.md5.is_empty()
            && net::md5_file(&installer).map(|m| m == rel.md5).unwrap_or(false);
        if !have {
            progress("Starting download…", Some(0.0));
            let md5 = net::download_file(&rel.url, &installer, Some(cancel), |done, total| {
                let frac = total.map(|t| done as f32 / t.max(1) as f32);
                let label = match total {
                    Some(t) => format!("Downloading {} / {}", util::fmt_bytes(done), util::fmt_bytes(t)),
                    None => format!("Downloading {}", util::fmt_bytes(done)),
                };
                progress(&label, frac.map(|f| f * 0.85));
            })?;
            if !rel.md5.is_empty() && md5 != rel.md5 {
                let _ = std::fs::remove_file(&installer);
                return Err("The downloaded installer is corrupt (checksum mismatch). Please try again.".into());
            }
        }

        let dir = managed_dir(&rel.version);
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        progress("Installing (this takes a minute)…", Some(0.88));

        let snapshot = win::SystemSnapshot::take();
        let log = paths::installers_dir().join(format!("install-{}.log", rel.version));
        let result = win::run_inno_silent(&installer, &dir, &log);
        snapshot.restore();
        result?;

        if !exe_in(&dir).exists() {
            return Err(format!(
                "The installer finished but the game wasn't found in {}. See {} for details.",
                dir.display(),
                log.display()
            ));
        }
        // Don't keep 600 MB installers around.
        let _ = std::fs::remove_file(&installer);
        progress("Installed", Some(1.0));
        Ok(Install { version: rel.version.clone(), path: dir, managed: true })
    }
}

pub fn uninstall_managed(version: &str) -> Result<(), String> {
    let dir = managed_dir(version);
    if !dir.starts_with(paths::versions_dir()) {
        return Err("Refusing to delete a folder outside the launcher's versions folder".into());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not remove {}: {e}", dir.display()))
}

#[cfg(windows)]
pub mod win {
    use std::collections::BTreeMap;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use winreg::RegKey;
    use winreg::enums::*;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn run_inno_silent(installer: &Path, dir: &Path, log: &Path) -> Result<(), String> {
        let status = std::process::Command::new(installer)
            .raw_arg("/VERYSILENT")
            .raw_arg("/SUPPRESSMSGBOXES")
            .raw_arg("/NORESTART")
            .raw_arg("/SP-")
            .raw_arg("/NOICONS")
            .raw_arg("/TASKS=\"\"")
            .raw_arg("/NOCANCEL")
            .raw_arg(format!("/DIR=\"{}\"", dir.display()))
            .raw_arg(format!("/LOG=\"{}\"", log.display()))
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Could not start the installer: {e}"))?;
        if !status.success() {
            return Err(format!(
                "The installer exited with code {}. See {} for details.",
                status.code().unwrap_or(-1),
                log.display()
            ));
        }
        Ok(())
    }

    // ---- registry subtree snapshot ------------------------------------------------

    #[derive(Debug, Default)]
    struct KeySnap {
        values: Vec<(String, winreg::RegValue<'static>)>,
        children: BTreeMap<String, KeySnap>,
    }

    fn snap_key(key: &RegKey) -> KeySnap {
        let mut s = KeySnap::default();
        for (name, value) in key.enum_values().flatten() {
            s.values.push((name, value));
        }
        for child in key.enum_keys().flatten() {
            if let Ok(k) = key.open_subkey_with_flags(&child, KEY_READ) {
                s.children.insert(child, snap_key(&k));
            }
        }
        s
    }

    fn write_key(parent: &RegKey, name: &str, snap: &KeySnap) {
        if let Ok((k, _)) = parent.create_subkey(name) {
            for (n, v) in &snap.values {
                let _ = k.set_raw_value(n, v);
            }
            for (cn, cs) in &snap.children {
                write_key(&k, cn, cs);
            }
        }
    }

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const CLASSES: &str = r"Software\Classes";

    fn is_vs_uninstall(hkcu: &RegKey, name: &str) -> bool {
        hkcu.open_subkey(format!(r"{UNINSTALL}\{name}"))
            .ok()
            .and_then(|k| k.get_value::<String, _>("DisplayName").ok())
            .is_some_and(|d| d.to_lowercase().contains("vintage story") || d.to_lowercase().contains("vintagestory"))
    }

    /// vs install folders from the windows uninstall list
    pub fn registered_install_dirs() -> Vec<PathBuf> {
        let mut out = Vec::new();
        let roots = [
            (HKEY_CURRENT_USER, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL),
            (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        ];
        for (hive, path) in roots {
            let Ok(list) = RegKey::predef(hive).open_subkey(path) else { continue };
            for name in list.enum_keys().flatten() {
                let Ok(k) = list.open_subkey(&name) else { continue };
                let display: String = k.get_value("DisplayName").unwrap_or_default();
                let d = display.to_lowercase();
                if !(d.contains("vintage story") || d.contains("vintagestory")) {
                    continue;
                }
                if let Ok(loc) = k.get_value::<String, _>("InstallLocation") {
                    let loc = loc.trim().trim_matches('"');
                    if !loc.is_empty() {
                        out.push(PathBuf::from(loc));
                    }
                }
            }
        }
        out
    }

    fn vs_class_keys(hkcu: &RegKey) -> Vec<String> {
        hkcu.open_subkey(CLASSES)
            .map(|k| {
                k.enum_keys()
                    .flatten()
                    .filter(|n| n.to_lowercase().starts_with("vintagestory"))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn vs_uninstall_keys(hkcu: &RegKey) -> Vec<String> {
        hkcu.open_subkey(UNINSTALL)
            .map(|k| k.enum_keys().flatten().filter(|n| is_vs_uninstall(hkcu, n)).collect())
            .unwrap_or_default()
    }

    /// Everything a Vintage Story installer might change outside its install folder.
    pub struct SystemSnapshot {
        uninstall: BTreeMap<String, KeySnap>,
        classes: BTreeMap<String, KeySnap>,
        files: BTreeMap<PathBuf, Vec<u8>>,
        dirs: Vec<PathBuf>,
    }

    fn shortcut_roots() -> Vec<PathBuf> {
        let mut v = Vec::new();
        if let Some(d) = dirs::data_dir() {
            v.push(d.join(r"Microsoft\Windows\Start Menu\Programs"));
        }
        if let Some(d) = dirs::desktop_dir() {
            v.push(d);
        }
        v
    }

    fn vs_shortcut_entries() -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut files = Vec::new();
        let mut dirs_ = Vec::new();
        for root in shortcut_roots() {
            let Ok(rd) = std::fs::read_dir(&root) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if !name.contains("vintage") {
                    continue;
                }
                let p = e.path();
                if p.is_dir() {
                    dirs_.push(p.clone());
                    if let Ok(rd2) = std::fs::read_dir(&p) {
                        files.extend(rd2.flatten().map(|e| e.path()).filter(|p| p.is_file()));
                    }
                } else {
                    files.push(p);
                }
            }
        }
        (files, dirs_)
    }

    impl SystemSnapshot {
        pub fn take() -> Self {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let mut uninstall = BTreeMap::new();
            for n in vs_uninstall_keys(&hkcu) {
                if let Ok(k) = hkcu.open_subkey(format!(r"{UNINSTALL}\{n}")) {
                    uninstall.insert(n, snap_key(&k));
                }
            }
            let mut classes = BTreeMap::new();
            for n in vs_class_keys(&hkcu) {
                if let Ok(k) = hkcu.open_subkey(format!(r"{CLASSES}\{n}")) {
                    classes.insert(n, snap_key(&k));
                }
            }
            let (files, dirs) = vs_shortcut_entries();
            let files = files.into_iter().filter_map(|p| std::fs::read(&p).ok().map(|b| (p, b))).collect();
            SystemSnapshot { uninstall, classes, files, dirs }
        }

        pub fn restore(&self) {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            if let Ok(un) = hkcu.open_subkey_with_flags(UNINSTALL, KEY_ALL_ACCESS) {
                for n in vs_uninstall_keys(&hkcu) {
                    let _ = un.delete_subkey_all(&n);
                }
                for (n, s) in &self.uninstall {
                    write_key(&un, n, s);
                }
            }
            if let Ok(cl) = hkcu.open_subkey_with_flags(CLASSES, KEY_ALL_ACCESS) {
                for n in vs_class_keys(&hkcu) {
                    let _ = cl.delete_subkey_all(&n);
                }
                for (n, s) in &self.classes {
                    write_key(&cl, n, s);
                }
            }
            let (files_now, dirs_now) = vs_shortcut_entries();
            for f in files_now {
                if !self.files.contains_key(&f) {
                    let _ = std::fs::remove_file(&f);
                }
            }
            for (p, bytes) in &self.files {
                let _ = std::fs::write(p, bytes);
            }
            for d in dirs_now {
                if !self.dirs.contains(&d) {
                    let _ = std::fs::remove_dir(&d); // only if empty
                }
            }
        }
    }

    // ---- version resource -----------------------------------------------------------

    pub fn product_version(exe: &Path) -> Option<String> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
        let wide: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            let mut handle = 0u32;
            let size = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
            if size == 0 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            if GetFileVersionInfoW(wide.as_ptr(), 0, size, data.as_mut_ptr() as *mut _) == 0 {
                return None;
            }
            // Find the language/codepage of the string table.
            let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut len = 0u32;
            let q: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
            let mut langs = vec![(0x0409u16, 0x04b0u16), (0x0000, 0x04b0)];
            if VerQueryValueW(data.as_ptr() as *const _, q.as_ptr(), &mut ptr, &mut len) != 0 && len >= 4 {
                let p = ptr as *const u16;
                langs.insert(0, (*p, *p.add(1)));
            }
            for (lang, cp) in langs {
                let key = format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\ProductVersion\0");
                let k: Vec<u16> = key.encode_utf16().collect();
                if VerQueryValueW(data.as_ptr() as *const _, k.as_ptr(), &mut ptr, &mut len) != 0 && len > 0 {
                    let s = std::slice::from_raw_parts(ptr as *const u16, len as usize);
                    let v = String::from_utf16_lossy(s).trim_end_matches('\0').trim().to_string();
                    let v = v.split('+').next().unwrap_or("").trim().to_string();
                    if !v.is_empty() {
                        return Some(normalize_version(&v));
                    }
                }
            }
            None
        }
    }

    fn normalize_version(v: &str) -> String {
        // "1.22.7.0" → "1.22.7"; keep pre-release suffixes.
        let (core, rest) = match v.find('-') {
            Some(i) => (&v[..i], &v[i..]),
            None => (v, ""),
        };
        let mut parts: Vec<&str> = core.split('.').collect();
        while parts.len() > 3 && parts.last() == Some(&"0") {
            parts.pop();
        }
        format!("{}{}", parts.join("."), rest)
    }
}
