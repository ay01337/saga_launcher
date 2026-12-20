//! Where the launcher keeps its files.
//!
//! Layout (root defaults to `%APPDATA%\Saga Launcher`, override with `SAGA_HOME`):
//! ```text
//! root/
//!   config.json            launcher settings
//!   account.json           shared Vintage Story login (copied into instances)
//!   instances/<id>/
//!       instance.json      instance metadata + mod manifest
//!       data/              passed to the game as --dataPath (Mods, Saves, Logs, settings…)
//!       disabled-mods/     mods switched off in the launcher
//!   versions/<version>/    game installs managed by the launcher
//!   cache/                 ModDB catalog, thumbnails, downloaded installers
//! ```

use std::path::PathBuf;
use std::sync::OnceLock;

pub fn root() -> &'static PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let p = std::env::var_os("SAGA_HOME")
            .or_else(|| std::env::var_os("HEARTH_HOME"))
            .map(PathBuf::from)
            .or_else(|| {
                let default = dirs::data_dir().map(default_root)?;
                // folder picked in the setup, if usable
                match custom_root_in(&default) {
                    Some(c) if std::fs::create_dir_all(&c).is_ok() => Some(c),
                    _ => Some(default),
                }
            })
            .unwrap_or_else(|| PathBuf::from("saga-data"));
        let _ = std::fs::create_dir_all(&p);
        p
    })
}

/// saga_home is set, data folder can't change
pub fn root_from_env() -> bool {
    std::env::var_os("SAGA_HOME").is_some() || std::env::var_os("HEARTH_HOME").is_some()
}

/// default data folder, also holds the pointer to a custom one
pub fn default_root_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("Saga Launcher"))
}

fn pointer_file(default: &std::path::Path) -> PathBuf {
    default.join("location.txt")
}

fn custom_root_in(default: &std::path::Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(pointer_file(default)).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

/// use this data folder from the next start (none = default)
pub fn set_custom_root(dir: Option<&std::path::Path>) -> Result<(), String> {
    let default = default_root_dir().ok_or("No AppData folder")?;
    std::fs::create_dir_all(&default).map_err(|e| e.to_string())?;
    match dir {
        Some(d) => {
            std::fs::create_dir_all(d).map_err(|e| format!("Can't use {}: {e}", d.display()))?;
            std::fs::write(pointer_file(&default), d.display().to_string()).map_err(|e| e.to_string())
        }
        None => {
            let _ = std::fs::remove_file(pointer_file(&default));
            Ok(())
        }
    }
}

/// `%APPDATA%\Saga Launcher`. Data from before the rename (`%APPDATA%\Hearth`) is moved
/// there; if it can't be moved (e.g. an old copy is still running), it's used where it is.
fn default_root(appdata: PathBuf) -> PathBuf {
    let new = appdata.join("Saga Launcher");
    let old = appdata.join("Hearth");
    if !new.exists() && old.join("instances").exists() && std::fs::rename(&old, &new).is_err() {
        return old;
    }
    new
}

pub fn config_file() -> PathBuf {
    root().join("config.json")
}
pub fn account_file() -> PathBuf {
    root().join("account.json")
}
pub fn instances_dir() -> PathBuf {
    root().join("instances")
}
pub fn versions_dir() -> PathBuf {
    root().join("versions")
}
pub fn cache_dir() -> PathBuf {
    root().join("cache")
}
pub fn thumbs_dir() -> PathBuf {
    cache_dir().join("thumbs")
}
pub fn installers_dir() -> PathBuf {
    cache_dir().join("installers")
}

/// The data folder of a regular (non-launcher) Vintage Story install.
pub fn default_vs_data() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("VintagestoryData"))
}

/// The default install location used by the official installer.
pub fn default_vs_install() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("Vintagestory"))
}

pub fn ensure_dirs() {
    for d in [instances_dir(), versions_dir(), cache_dir(), thumbs_dir(), installers_dir()] {
        let _ = std::fs::create_dir_all(d);
    }
}

#[cfg(all(test, local_tests))]
#[path = "tests/paths.rs"]
mod tests;
