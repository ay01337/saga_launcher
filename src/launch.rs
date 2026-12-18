//! Starting the game for an instance.
//!
//! Each instance runs with `--dataPath <instance>/data`, which gives it its own Mods,
//! Saves, ModConfig, Logs and clientsettings.json. Because the game stores the login
//! session inside clientsettings.json, the launcher keeps one shared copy of the login
//! fields (`account.json`) and copies them into an instance before it starts, and back
//! out after it exits. Logging in once in any instance logs in every instance.

use crate::instance::Instance;
use crate::paths;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

/// clientsettings keys (lower-cased) that belong to the account login.
const AUTH_KEYS: &[&str] = &[
    "sessionkey",
    "sessionsignature",
    "useremail",
    "playeruid",
    "playername",
    "entitlements",
    "mptoken",
    "hasgameserver",
    "gameserverurl",
];

fn is_auth_key(k: &str) -> bool {
    AUTH_KEYS.contains(&k.to_lowercase().as_str())
}

/// Collects auth fields from a clientsettings document. Handles both a flat layout and
/// the typed-dictionary layout (`stringSettings`, `boolSettings`, …).
fn extract_auth(doc: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(obj) = doc.as_object() else { return out };
    for (k, v) in obj {
        if is_auth_key(k) {
            out.insert(format!("/{k}"), v.clone());
        } else if let Some(inner) = v.as_object() {
            if k.to_lowercase().ends_with("settings") {
                for (ik, iv) in inner {
                    if is_auth_key(ik) {
                        out.insert(format!("{k}/{ik}"), iv.clone());
                    }
                }
            }
        }
    }
    out
}

fn apply_auth(doc: &mut Value, auth: &Map<String, Value>) {
    if !doc.is_object() {
        *doc = Value::Object(Map::new());
    }
    let obj = doc.as_object_mut().unwrap();
    for (path, v) in auth {
        let (section, key) = path.split_once('/').unwrap_or(("", path));
        if section.is_empty() {
            obj.insert(key.to_string(), v.clone());
        } else {
            let entry = obj.entry(section.to_string()).or_insert_with(|| Value::Object(Map::new()));
            if let Some(m) = entry.as_object_mut() {
                m.insert(key.to_string(), v.clone());
            }
        }
    }
}

/// Removes every login field from a clientsettings document.
fn strip_auth(doc: &mut Value) {
    let Some(obj) = doc.as_object_mut() else { return };
    obj.retain(|k, _| !is_auth_key(k));
    for (k, v) in obj.iter_mut() {
        if k.to_lowercase().ends_with("settings") {
            if let Some(inner) = v.as_object_mut() {
                inner.retain(|ik, _| !is_auth_key(ik));
            }
        }
    }
}

fn has_session(auth: &Map<String, Value>) -> bool {
    auth.iter().any(|(k, v)| {
        k.to_lowercase().ends_with("sessionkey") && v.as_str().is_some_and(|s| !s.is_empty())
    })
}

fn read_json(p: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn write_json(p: &Path, v: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(p, text).map_err(|e| format!("Could not write {}: {e}", p.display()))
}

pub fn load_account() -> Map<String, Value> {
    read_json(&paths::account_file())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// The player name of the shared login, if one is stored.
pub fn account_name() -> Option<String> {
    let acc = load_account();
    if !has_session(&acc) {
        return None;
    }
    acc.iter()
        .find(|(k, _)| k.to_lowercase().ends_with("playername"))
        .and_then(|(_, v)| v.as_str().map(String::from))
        .filter(|s| !s.is_empty())
        .or(Some("Signed in".into()))
}

/// Signs out everywhere: removes the shared login and the login stored in every instance
/// that shares it, so the next startup check doesn't bring it back.
pub fn forget_login(instances: &[Instance]) {
    let _ = std::fs::remove_file(paths::account_file());
    for inst in instances.iter().filter(|i| i.share_login) {
        let path = inst.data_dir().join("clientsettings.json");
        if let Some(mut doc) = read_json(&path) {
            let before = doc.clone();
            strip_auth(&mut doc);
            if doc != before {
                let _ = write_json(&path, &doc);
            }
        }
    }
}

fn mtime(p: &Path) -> i64 {
    crate::instance::file_times(p).1
}

/// Of the shared login (`current`, with its file time) and the logins found in instances,
/// the one to keep: the newest login with a session, if it differs from the current one.
fn pick_login(current: (&Map<String, Value>, i64), found: Vec<(Map<String, Value>, i64)>) -> Option<Map<String, Value>> {
    let (cur, cur_t) = current;
    let best = found.into_iter().filter(|(a, _)| has_session(a)).max_by_key(|(_, t)| *t)?;
    if best.0 == *cur {
        return None;
    }
    (!has_session(cur) || best.1 > cur_t).then_some(best.0)
}

/// Makes sure no login is lost or stale: looks at the login inside every instance that
/// shares it and keeps the newest one as the shared login. Run on startup and when an
/// instance is created or deleted (logins made in a game started outside the launcher,
/// or while it wasn't running, are only stored inside that instance). Returns whether
/// the shared login changed.
pub fn sync_login(instances: &[Instance]) -> bool {
    let account = paths::account_file();
    let cur = load_account();
    let cur_t = if account.exists() { mtime(&account) } else { 0 };
    let found = instances
        .iter()
        .filter(|i| i.share_login)
        .filter_map(|i| {
            let p = i.data_dir().join("clientsettings.json");
            read_json(&p).map(|d| (extract_auth(&d), mtime(&p)))
        })
        .collect();
    match pick_login((&cur, cur_t), found) {
        Some(auth) => write_json(&account, &Value::Object(auth)).is_ok(),
        None => false,
    }
}

/// Imports the login from a normal Vintage Story install (`%APPDATA%\VintagestoryData`).
pub fn import_default_login() -> Result<String, String> {
    let p = paths::default_vs_data()
        .map(|d| d.join("clientsettings.json"))
        .ok_or("No default Vintage Story data folder")?;
    let doc = read_json(&p).ok_or("No clientsettings.json found in your Vintage Story data folder")?;
    let auth = extract_auth(&doc);
    if !has_session(&auth) {
        return Err("You're not logged in to your regular Vintage Story install".into());
    }
    write_json(&paths::account_file(), &Value::Object(auth))?;
    Ok(account_name().unwrap_or_default())
}

/// A clientsettings.json to start a brand-new instance from (keeps graphics/controls).
fn template_settings(exclude: &Path) -> Option<Value> {
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(paths::instances_dir()) {
        for e in rd.flatten() {
            let p = e.path().join("data").join("clientsettings.json");
            if p != exclude {
                if let Ok(t) = std::fs::metadata(&p).and_then(|m| m.modified()) {
                    candidates.push((t, p));
                }
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    if let Some(def) = paths::default_vs_data().map(|d| d.join("clientsettings.json")) {
        if def.exists() {
            candidates.push((std::time::UNIX_EPOCH, def));
        }
    }
    candidates.into_iter().find_map(|(_, p)| read_json(&p))
}

/// Points any absolute "…/Mods" entry of `modPaths` at this instance's Mods folder.
fn fix_mod_paths(v: &mut Value, mods_dir: &Path) {
    match v {
        Value::Object(m) => {
            for (k, val) in m.iter_mut() {
                if k.eq_ignore_ascii_case("modpaths") {
                    if let Value::Array(arr) = val {
                        let mut saw_own = false;
                        for item in arr.iter_mut() {
                            if let Some(s) = item.as_str() {
                                let p = Path::new(s);
                                if p.is_absolute() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods")) {
                                    *item = Value::String(mods_dir.display().to_string());
                                    saw_own = true;
                                }
                            }
                        }
                        if !saw_own {
                            arr.push(Value::String(mods_dir.display().to_string()));
                        }
                        let mut seen = std::collections::HashSet::new();
                        arr.retain(|x| seen.insert(x.to_string()));
                    }
                } else {
                    fix_mod_paths(val, mods_dir);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| fix_mod_paths(x, mods_dir)),
        _ => {}
    }
}

/// Prepares the instance's clientsettings.json before launch.
pub fn prepare_settings(inst: &Instance) -> Result<(), String> {
    let data = inst.data_dir();
    std::fs::create_dir_all(inst.mods_dir()).map_err(|e| e.to_string())?;
    let path = data.join("clientsettings.json");
    let existing = read_json(&path);
    let acc = if inst.share_login { load_account() } else { Map::new() };
    let shared = has_session(&acc);
    let mut doc = match existing.clone() {
        Some(d) => d,
        None => match template_settings(&path) {
            Some(mut t) => {
                // A template copied from elsewhere must not bring that place's login along.
                strip_auth(&mut t);
                t
            }
            // Nothing to copy settings from: start from an empty file holding just the
            // login (the game fills in the rest), or let the game create its own.
            None if shared => Value::Object(Map::new()),
            None => return Ok(()),
        },
    };
    if shared {
        apply_auth(&mut doc, &acc);
    }
    fix_mod_paths(&mut doc, &inst.mods_dir());
    if existing.as_ref() != Some(&doc) {
        write_json(&path, &doc)?;
    }
    Ok(())
}

/// After the game exits: save the (possibly new) login for the other instances.
pub fn capture_login(inst: &Instance) {
    if !inst.share_login {
        return;
    }
    if let Some(doc) = read_json(&inst.data_dir().join("clientsettings.json")) {
        let auth = extract_auth(&doc);
        if has_session(&auth) && auth != load_account() {
            let _ = write_json(&paths::account_file(), &Value::Object(auth));
        }
    }
}

pub fn spawn(inst: &Instance, exe: &Path) -> Result<Child, String> {
    if !exe.exists() {
        return Err(format!("Game executable not found: {}", exe.display()));
    }
    prepare_settings(inst)?;
    let mut cmd = Command::new(exe);
    cmd.arg("--dataPath").arg(inst.data_dir());
    for a in crate::util::split_args(&inst.extra_args) {
        cmd.arg(a);
    }
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    crate::log::debug(format!("Running {:?}", cmd));
    cmd.spawn().map_err(|e| {
        crate::log::debug(format!("Spawning the game failed: {e:?}"));
        format!("Could not start the game: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn auth_roundtrip_nested() {
        let src = json!({"stringSettings": {"sessionkey": "abc", "playername": "Tyron", "language": "en"}, "intSettings": {"fpslimit": 60}});
        let auth = extract_auth(&src);
        assert_eq!(auth.len(), 2);
        let mut dst = json!({"stringSettings": {"language": "de"}});
        apply_auth(&mut dst, &auth);
        assert_eq!(dst["stringSettings"]["sessionkey"], "abc");
        assert_eq!(dst["stringSettings"]["language"], "de");
    }

    #[test]
    fn newest_login_wins() {
        let login = |key: &str| {
            let mut m = Map::new();
            m.insert("/stringSettings/sessionkey".into(), Value::String(key.into()));
            m
        };
        let none = Map::new();
        // No shared login yet: any instance login is taken, the newest first.
        assert_eq!(pick_login((&none, 0), vec![(login("a"), 5), (login("b"), 9)]), Some(login("b")));
        // A newer login inside an instance replaces an older shared one...
        assert_eq!(pick_login((&login("old"), 3), vec![(login("new"), 9)]), Some(login("new")));
        // ...but an older one doesn't, and the same one is left alone.
        assert_eq!(pick_login((&login("cur"), 9), vec![(login("old"), 3)]), None);
        assert_eq!(pick_login((&login("cur"), 1), vec![(login("cur"), 9)]), None);
        // Instances without a session don't count.
        assert_eq!(pick_login((&none, 0), vec![(none.clone(), 9)]), None);
    }

    #[test]
    fn strip_then_apply_login() {
        let mut tpl = json!({"stringSettings": {"sessionkey": "other", "playername": "Someone", "language": "de"}, "boolSettings": {"hasGameServer": true}});
        strip_auth(&mut tpl);
        assert!(tpl["stringSettings"].get("sessionkey").is_none());
        assert_eq!(tpl["stringSettings"]["language"], "de");
        let acc = extract_auth(&json!({"stringSettings": {"sessionkey": "mine", "playername": "ay0"}}));
        let mut empty = Value::Object(Map::new());
        apply_auth(&mut empty, &acc);
        assert_eq!(empty["stringSettings"]["sessionkey"], "mine");
    }

    #[test]
    fn modpaths() {
        let mut v = json!({"stringListSettings": {"modPaths": ["Mods", "C:\\Users\\x\\AppData\\Roaming\\VintagestoryData\\Mods"]}});
        fix_mod_paths(&mut v, Path::new("D:\\inst\\data\\Mods"));
        assert_eq!(v["stringListSettings"]["modPaths"], json!(["Mods", "D:\\inst\\data\\Mods"]));
    }
}
