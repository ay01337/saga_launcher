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
            .or_else(|| dirs::data_dir().map(default_root))
            .unwrap_or_else(|| PathBuf::from("saga-data"));
        let _ = std::fs::create_dir_all(&p);
        p
    })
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

#[cfg(test)]
mod tests {
    #[test]
    fn moves_old_data_folder() {
        let base = std::env::temp_dir().join(format!("saga-root-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("Hearth/instances/abc")).unwrap();
        let root = super::default_root(base.clone());
        assert_eq!(root, base.join("Saga Launcher"));
        assert!(root.join("instances/abc").exists());
        assert!(!base.join("Hearth").exists());
        // Fresh installs just get the new folder.
        assert_eq!(super::default_root(base.clone()), base.join("Saga Launcher"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
