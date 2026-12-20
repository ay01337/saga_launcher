//! start menu shortcut, so windows search finds saga.
//! made with windows' own shortcut maker through a hidden powershell.

use std::path::{Path, PathBuf};

/// where the shortcut goes
pub fn start_menu_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs\Saga Launcher.lnk"))
}

/// makes or replaces the shortcut
pub fn create(exe: &Path) -> Result<(), String> {
    let path = start_menu_path().ok_or("No Start menu folder")?;
    write_link(&path, exe, "Instance-based mod launcher for Vintage Story")
}

/// removes the shortcut
pub fn remove() {
    if let Some(p) = start_menu_path() {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(windows)]
pub fn write_link(path: &Path, target: &Path, description: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Can't create {}: {e}", dir.display()))?;
    }
    let script = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:SAGA_LNK); \
                  $s.TargetPath = $env:SAGA_TARGET; \
                  $s.WorkingDirectory = $env:SAGA_WORKDIR; \
                  $s.IconLocation = $env:SAGA_TARGET + ',0'; \
                  $s.Description = $env:SAGA_DESC; \
                  $s.Save()";
    let workdir = target.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("SAGA_LNK", path)
        .env("SAGA_TARGET", target)
        .env("SAGA_WORKDIR", workdir)
        .env("SAGA_DESC", description)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Couldn't run PowerShell: {e}"))?;
    if !out.status.success() || !path.exists() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "PowerShell didn't create the shortcut".into() } else { err });
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn write_link(_path: &Path, _target: &Path, _description: &str) -> Result<(), String> {
    Err("Shortcuts are only made on Windows".into())
}

#[cfg(all(test, local_tests))]
#[path = "tests/shortcut.rs"]
mod tests;
