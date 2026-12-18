//! Logs and crash reports, in `<launcher folder>/logs`:
//!
//! - `launcher.log`: what happened, in plain words (the messages the launcher shows, games
//!   started and closed). Meant to be readable by anyone.
//! - `debug.log`: everything in launcher.log plus technical detail (web requests, game
//!   command lines, error causes). Meant for bug reports.
//! - `crash.log`: written when the launcher crashes, with an explanation and the details.
//!
//! The previous run's logs are kept as `launcher.prev.log` and `debug.prev.log`.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct Files {
    plain: Option<File>,
    debug: Option<File>,
}

static FILES: OnceLock<Mutex<Files>> = OnceLock::new();

pub fn dir() -> PathBuf {
    crate::paths::root().join("logs")
}

/// Opens fresh log files (keeping the last run's) and installs the crash handler.
pub fn init() {
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    let open = |name: &str| {
        let path = d.join(format!("{name}.log"));
        let _ = std::fs::rename(&path, d.join(format!("{name}.prev.log")));
        File::create(path).ok()
    };
    let _ = FILES.set(Mutex::new(Files { plain: open("launcher"), debug: open("debug") }));
    std::panic::set_hook(Box::new(on_panic));

    info(format!("Saga Launcher {} started", env!("CARGO_PKG_VERSION")));
    debug(format!(
        "{} {}, data folder {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        crate::paths::root().display()
    ));
}

/// A plain-language line for launcher.log (also copied to debug.log).
pub fn info(msg: impl AsRef<str>) {
    write(msg.as_ref(), true);
}

/// A technical line for debug.log only.
pub fn debug(msg: impl AsRef<str>) {
    write(msg.as_ref(), false);
}

fn write(msg: &str, plain: bool) {
    let Some(m) = FILES.get() else { return };
    // try_lock: never block (or deadlock inside the crash handler) on a log line.
    let Ok(mut f) = m.try_lock() else { return };
    let line = format!("[{}] {}\n", stamp(), msg.trim_end());
    if plain && let Some(p) = f.plain.as_mut() {
        let _ = p.write_all(line.as_bytes());
    }
    if let Some(d) = f.debug.as_mut() {
        let _ = d.write_all(line.as_bytes());
    }
}

/// Local date and time, "2026-12-18 14:03:27".
fn stamp() -> String {
    #[cfg(windows)]
    {
        let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }
    #[cfg(not(windows))]
    {
        let s = crate::util::now_unix();
        let (d, r) = (s.div_euclid(86_400), s.rem_euclid(86_400));
        format!("day {d} {:02}:{:02}:{:02} UTC", r / 3600, r / 60 % 60, r % 60)
    }
}

fn on_panic(info: &std::panic::PanicHookInfo<'_>) {
    let what = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown error".into());
    let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
    let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    let trace = std::backtrace::Backtrace::force_capture();

    write(&format!("The launcher crashed: {what}"), true);
    write(&format!("Panic at {place} on thread {thread}\n{trace}"), false);

    let path = dir().join("crash.log");
    let report = format!(
        "Saga Launcher crashed\n\
         =====================\n\
         Time:    {}\n\
         Version: {}\n\n\
         Something went wrong inside the launcher and it had to close.\n\
         Your instances, mods and worlds are not affected.\n\n\
         To help get this fixed, open an issue at\n\
         https://github.com/ay01337/saga_launcher/issues\n\
         and attach this file and debug.log from the same folder.\n\n\
         Technical details\n\
         -----------------\n\
         Error:  {what}\n\
         Where:  {place}\n\
         Thread: {thread}\n\n\
         {trace}\n",
        stamp(),
        env!("CARGO_PKG_VERSION"),
    );
    let _ = std::fs::write(&path, report);
    eprintln!("Saga Launcher crashed: {what} at {place}");

    #[cfg(windows)]
    if std::env::var_os("SAGA_NO_CRASH_DIALOG").is_none() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let text = wide(&format!(
            "Saga Launcher ran into a problem and has to close.\n\n\
             Your instances, mods and worlds are safe.\n\n\
             A crash report was saved to:\n{}",
            path.display()
        ));
        let title = wide("Saga Launcher crashed");
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
    }
}
