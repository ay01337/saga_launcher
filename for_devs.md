# Saga Launcher: technical details

![Rust](https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/UI-egui%20%2F%20OpenGL-6b6a3a)
![License](https://img.shields.io/badge/license-GPL--3.0-352a1e)

Everything technical about Saga Launcher: how to build it, where data lives, how it works around
Vintage Story's limits, and how releases work. For the normal overview see the [README](README.md).

- [Building from source](#building-from-source)
- [Where data lives](#where-data-lives)
- [How it works with Vintage Story](#how-it-works-with-vintage-story)
- [Logs and crash reports](#logs-and-crash-reports)
- [Update check](#update-check)
- [Tech stack](#tech-stack)
- [Project layout](#project-layout)
- [Development](#development)
- [Releasing](#releasing)
- [Contributing](#contributing)
- [License](#license)

## Building from source

You need the [Rust toolchain](https://rustup.rs/) (stable) and, on Windows, the
*Desktop development with C++* workload of Visual Studio Build Tools (it also provides `rc.exe`,
which puts the icon and version details into the exe).

```powershell
git clone https://github.com/ay01337/saga_launcher.git
cd saga_launcher
cargo build --release
```

The exe is written to `target\release\saga-launcher.exe`. It is a single self-contained file.

## Where data lives

Everything is stored in `%APPDATA%\Saga Launcher`, or in the folder picked in the first-start
setup (saved as a path in `%APPDATA%\Saga Launcher\location.txt`). The `SAGA_HOME` environment
variable overrides both:

```
config.json        launcher settings
account.json       shared login (only after you log in)
instances\<id>\    instance.json, data\ (the game's data folder), disabled-mods\
versions\<ver>\    game versions installed by the launcher
cache\             ModDB catalogue and thumbnails
logs\              launcher.log, debug.log, crash.log (+ .prev.log of the last run)
```

Your regular Vintage Story install and its `%APPDATA%\VintagestoryData` folder are never written
to. The one exception: importing it with "Move" for the worlds takes `Saves`, `Backups` and `Maps`
out of it.

The launcher also keeps `Saga Launcher.lnk` in the Start menu
(`%APPDATA%\Microsoft\Windows\Start Menu\Programs`) so Windows search finds it. It's made with
Windows' own shortcut maker (WScript.Shell, run hidden through PowerShell), remade when the exe
moves, and removed when the setting is turned off.

### Importing a regular install

"Import Vintage Story" (Library, or the first-start setup) makes a new instance from
`%APPDATA%\VintagestoryData`. Everything is copied into the instance's `data\` folder except
`Logs`, `Cache` and `CrashReports`. The worlds (`Saves`, `Backups`, `Maps`) are copied, moved or
left out, as chosen. A move is a rename on the same drive; across drives the worlds are copied
first and only removed from the old place once every copy worked, and anything already moved goes
back if something fails. The regular game install is added as an existing install, found in the
default folder, the Windows uninstall list and Program Files. If no shared login exists yet, the
regular install's login is taken over.

## How it works with Vintage Story

Unlike Minecraft, Vintage Story has no built-in concept of profiles, so Saga Launcher uses a few
workarounds:

| Problem | Solution |
| --- | --- |
| The game uses one global data folder (`%APPDATA%\VintagestoryData`). | Each instance starts the game with `--dataPath <instance>\data`, which gives it its own `Mods`, `Saves`, `ModConfig`, `Logs` and `clientsettings.json`. |
| The login session lives inside `clientsettings.json`. | The launcher keeps one copy of the login (`account.json`), copies it into an instance before launch and back afterwards. |
| A login can end up only inside one instance (game started outside the launcher, launcher closed meanwhile). | On startup and when an instance is created or deleted, the logins in all sharing instances are compared and the newest one becomes the shared login. "Forget login" removes it from every instance too, so it isn't picked up again. |
| `clientsettings.json` stores absolute mod paths. | Before launch, absolute `…\Mods` entries in `modPaths` are rewritten to the instance's own Mods folder. |
| New instances would start with default graphics and controls. | A new instance's settings are copied from your most recently used instance, or from your regular install, with that place's login removed. |
| There is no way to switch a mod off. | Disabled mods are moved to `<instance>\disabled-mods\`, outside the folder the game scans. |
| Mods declare dependencies, but nothing installs them. | `modinfo.json` (zip, folder) or the `[ModInfo]`/`[ModDependency]` attributes (compiled `.dll`) are read, missing or too old dependencies are looked up on the ModDB and installed after asking. The mods list shows which installed mods need each dependency. |
| On Windows the game only ships as an installer. | The official installer runs silently into `versions\<version>\`. Its registry entries and shortcuts are snapshotted first and restored afterwards, so a regular install keeps working. The download is checked against the official MD5. |
| ModDB text search is fuzzy and unordered. | The whole catalogue (~4.5 MB) is cached for 6 hours and searched and ranked locally. Some ModDB entries contain `null` in their tag lists; those entries are skipped instead of failing the whole response. |

**Mod sort dates.** "Recent" uses the install date the launcher records in the instance's
manifest (kept across updates), falling back to the file's creation time. "Updated" uses the
file's last write time: the download time for launcher-installed mods, the mod's build time for
files copied in by hand.

## Logs and crash reports

All in `<data folder>\logs` (Settings → Storage → Logs → Open):

- `launcher.log`: short, plain-language lines (games started and closed, every message the
  launcher shows). Meant for anyone.
- `debug.log`: the same plus technical detail: every web request and its status, the game's
  command line, task failures, JSON errors. Never contains login data.
- `crash.log`: written by the panic hook, with a plain explanation, version, error, location
  and a backtrace. A message box tells the user where it is.

The previous run's logs are kept as `*.prev.log`. Release builds use `panic = "abort"`; the hook
still runs before the process ends.

To check the crash handler: `SAGA_TEST_CRASH=1` panics right after start, and
`SAGA_NO_CRASH_DIALOG=1` skips the message box (use a scratch `SAGA_HOME`).

## Update check

On startup (unless turned off in Settings) the launcher asks
`api.github.com/repos/ay01337/saga_launcher/releases/latest`. If the release tag (`v` prefix
optional) is newer than the exe's version, an "Update available" button appears in the title bar
and opens the release page. Drafts and pre-releases are ignored, failures only go to `debug.log`.
It only works while the repository is public and has a published release.

## Tech stack

| Part | Choice | Why |
| --- | --- | --- |
| Language | **Rust** (2024 edition) | Fast, memory-safe, one self-contained exe. |
| UI | **[egui](https://github.com/emilk/egui) / eframe** on OpenGL (glow) | Native, immediate-mode GPU rendering. Redraws only on input or animation, so it uses no CPU while idle. No browser engine. |
| Fonts | Nunito (bundled, SIL Open Font License; see `assets/fonts/OFL.txt`), plus Windows' Segoe Fluent Icons and Segoe UI Emoji | A soft, rounded sans that stays readable at small sizes; one variable font file covers every weight. |
| Networking | `ureq` with native TLS | Small, blocking HTTP client run on worker threads. |
| Mod metadata | own ECMA-335 reader (`src/dotnet.rs`) | Reads `[ModInfo]` and `[ModDependency]` attributes straight from compiled mods, no .NET needed. |
| Exe resources | `build.rs` with `embed-resource` and `image` | Builds a multi-size `.ico` from `assets/saga-icon.png` and adds version info. |
| Other crates | `serde`, `json5`, `zip`, `image`, `rfd`, `tray-icon`, `winreg`, `windows-sys` | JSON(5), mod archives, thumbnails, file dialogs, tray, registry, window chrome. |

The app icon is drawn in `docs/saga-icon.svg` (rounded square, edge highlight as its own ring);
`assets/saga-icon.png` is a 256 px render of it.

## Project layout

```
src/
  main.rs        window setup, starts logging
  app.rs         app state, actions and background events
  views/         one file per page (home, browse, instance, versions/settings)
  widgets.rs     shared widgets (buttons, dropdowns, search box, Strip, …)
  theme.rs       colours, fonts, icons, brand textures
  window.rs      custom title bar, edge resizing, tray
  jobs.rs        background work: downloads, installs, update checks
  instance.rs    instances, installed mods, dependency checks
  launch.rs      starting the game, shared login
  moddb.rs       ModDB API and local search
  game.rs        game versions and installer
  dotnet.rs      reads mod info from compiled .dll mods
  log.rs         logs and crash handler
  config.rs      launcher settings
  paths.rs       data folder layout
  net.rs         HTTP helpers
  thumbs.rs      thumbnail loading and cache
  util.rs        formatting, version compare, small helpers
  shortcut.rs    Start menu shortcut
build.rs         exe icon and version info
```

## Development

```powershell
cargo run                 # debug build
```

Set `SAGA_HOME` to a scratch folder to run the launcher without touching your real data
(`%APPDATA%\Saga Launcher`).

**Layout conventions.** Rows with content on both sides use `widgets::Strip` (fixed height,
both sides centred, right side placed first so nothing overlaps). Dialog buttons use
`widgets::dialog_buttons`, and settings rows use `views::instance::row`. Corners are square
everywhere; the app icon is the only rounded thing.

## Releasing

Releases are built by GitHub Actions (`.github/workflows/release.yml`) on a clean Windows machine:

1. Set the new version in `Cargo.toml` (for example `0.2.0`).
2. In `CHANGELOG.md`, rename `## unreleased` to `## 0.2.0`.
3. Commit, then tag and push:

```powershell
git tag v0.2.0
git push origin main v0.2.0
```

The workflow checks that the tag matches `Cargo.toml`, builds
`saga-launcher.exe` and creates the GitHub release with the exe, a `SHA256.txt` and that
version's changelog section as release notes. The launcher's update check then finds it
(once the repository is public).

## Contributing

Before opening a PR, please try your change in the launcher, and for UI changes look at the
pages you touched in normal and compact mode. Add a line to [CHANGELOG.md](CHANGELOG.md) for anything
users will notice.

## License

[GNU General Public License v3.0 or later](LICENSE). The Saga name, logo and icon are not covered
by the license.
