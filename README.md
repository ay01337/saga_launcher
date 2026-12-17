<div align="center">

<img src="docs/saga-icon.svg" alt="Saga Launcher icon" width="88">

# Saga Launcher

**An instance-based mod launcher for [Vintage Story](https://www.vintagestory.at/).**
Create separate instances, fill each one with mods from the official ModDB, and press Play:
the game starts with exactly that instance's mods, worlds and settings.

![Rust](https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/UI-egui%20%2F%20OpenGL-6b6a3a)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-352a1e)
![Status](https://img.shields.io/badge/status-early%20development-a5603a)

<img src="docs/screenshots/home.png" alt="Saga Launcher's home page with recently played instances and trending mods" width="860">

</div>

---

## Contents

- [Why “Saga”?](#why-saga)
- [Features](#features)
- [Screenshots](#screenshots)
- [Getting started](#getting-started)
- [Usage](#usage)
- [How it works with Vintage Story](#how-it-works-with-vintage-story)
- [Design](#design)
- [Tech stack](#tech-stack)
- [Project structure](#project-structure)
- [Development](#development)
- [Known limitations](#known-limitations)
- [Contributing](#contributing)
- [License](#license)

---

## Why “Saga”?

A **saga** is one of the oldest kinds of Germanic storytelling: the long prose tales of
Scandinavia, about families, settlers and heroes, passed down over generations. The German
*Sage* (legend) comes from the same root.

That fits Vintage Story well:

- **The game is about the past.** You start with flint and sticks in the ruins of an older world,
  and every playthrough becomes a story of its own.
- **Every instance is a saga.** One might be a cozy farming run with fifty quality-of-life mods,
  another a hardcore expedition with only a handful. The launcher keeps each of them, with its
  mods, worlds and settings, in one place.
- **It's short and easy to say** in German and English alike, and easy to remember.

## Features

| | |
| --- | --- |
| 🗂️ **Instances** | Each instance has its own mods, worlds, mod configs, game settings and logs. Duplicate, colour-code, rename or delete them, give them their own picture, and add extra launch arguments. |
| 🏠 **Home** | Your recently played instances and what's trending on the ModDB, over a backdrop of the newest screenshot from your last session. |
| 🔎 **Mod browser** | The full ModDB catalogue (~10,000 mods), searched locally so results update as you type. Sort by relevance, downloads, follows, trending, recently updated or name. Filter by categories (searchable, several at once), client/server side and **compatibility with the instance's game version**. |
| 📦 **One-click installs** | Pick any release of a mod, read changelogs and browse the gallery. |
| 🔗 **Dependency resolution** | Required libraries are read from `modinfo.json`, or straight from the metadata of `.dll` and `.cs` code mods, and installed from the ModDB. Minimum versions are honoured; a pre-release is used only when nothing else is new enough. The launcher asks first ("*Carry On needs CarryOnLib 1.0.0 to work. Download dependencies?*") unless you turn that off. |
| 🧹 **Clean removal** | Removing a mod offers to remove libraries nothing else needs any more. |
| 🔄 **Updates** | Checks every mod of an instance for updates, with “Update all”. |
| ⚠️ **Problem detection** | Warns about missing, disabled or too-old dependencies, with one-click fixes. |
| 📥 **Drag & drop** | Drop `.zip`, `.dll` or `.cs` files onto the window to add local mods. |
| 🎮 **Game versions** | Downloads and installs any official Vintage Story version on demand (the first time you press Play), or uses installs you already have. |
| 🔑 **Shared login** | Log in once in any instance and every instance is logged in. Can be imported from your normal Vintage Story install. |
| ▶️ **Quick launch** | Start an instance straight from the sidebar: swipe the play knob across the row (default), a short slide, or a single click. |
| 🪶 **Lightweight** | Native app, single ~9 MB exe, no Electron, no web view, no background CPU use while idle. |
| 🎨 **Polish** | Warm, earthy dark theme with square corners and selectable accent colour, compact mode, interface scaling, custom title bar, and an X button that can either quit or hide the launcher in the tray. |

## Screenshots

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/browse.png" alt="Browsing mods on the ModDB" width="420"><br><sub>Browse the ModDB</sub></td>
    <td align="center"><img src="docs/screenshots/categories.png" alt="Searchable category filter" width="420"><br><sub>Filter by several categories at once</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/dependencies.png" alt="Dependency download prompt" width="420"><br><sub>Dependencies are installed for you</sub></td>
    <td align="center"><img src="docs/screenshots/quick-launch.png" alt="Quick launch from the sidebar" width="420"><br><sub>Quick launch: swipe the play knob across the row</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/instance-settings.png" alt="Instance settings with name, colour and picture" width="420"><br><sub>Instance settings</sub></td>
    <td align="center"><img src="docs/screenshots/settings.png" alt="Launcher settings" width="420"><br><sub>Launcher settings</sub></td>
  </tr>
</table>

## Getting started

### Requirements

- **Windows 10 or 11** (64-bit)
- The **.NET runtime** that your Vintage Story version needs. If it's missing, the launcher
  tells you which one and links to the download.
- A **Vintage Story account**, to download the game and log in.

### Install

There are no prebuilt downloads yet, so build it yourself (see [Building from source](#building-from-source)).
The result is a single `saga-launcher.exe` that needs no installer; put it anywhere and run it.

### Building from source

You need the [Rust toolchain](https://rustup.rs/) (stable) and, on Windows, the
*Desktop development with C++* workload of Visual Studio Build Tools.

```powershell
git clone https://github.com/ay01337/saga_launcher.git
cd saga_launcher
cargo build --release
```

The exe is written to `target\release\saga-launcher.exe`.

## Usage

1. **Create an instance.** Click **+** next to *Instances* in the sidebar, give it a name and
   pick a game version.
2. **Add mods.** Open *Browse mods*, pick the instance under *Installing to* and click
   **Install** on anything you like. Dependencies come along automatically. You can also drag
   mod files onto the window.
3. **Play.** Press **Install & Play** on the instance page. The first time, the launcher
   downloads and installs that game version; after that it starts straight away.
4. **Log in once.** Log in inside the game the first time, or use
   *Settings → Import from Vintage Story* to reuse the login from your regular install. Every
   instance shares it from then on.

### Quick launch styles

*Settings → Launching → Fast launch instance behaviour*:

| Style | How it works |
| --- | --- |
| **Long slide** (default) | Hover an instance in the sidebar and its icon turns into a play knob. Hold it and swipe across the row to start the game. Hard to trigger by accident. |
| **Small slide** | Drag the knob a short way to the right. |
| **Single click** | A plain play button. |

While a game version is still downloading, the same control cancels the startup.

### Where your data lives

Everything is stored in `%APPDATA%\Saga Launcher` (set the `SAGA_HOME` environment variable to
use another folder):

```
config.json        launcher settings
account.json       shared login (only after you log in)
instances\<id>\    instance.json, data\ (the game's data folder), disabled-mods\
versions\<ver>\    game versions installed by the launcher
cache\             ModDB catalogue and thumbnails
```

Your regular Vintage Story install and its `%APPDATA%\VintagestoryData` folder are never touched.

## How it works with Vintage Story

Unlike Minecraft, Vintage Story has no built-in concept of profiles, so Saga Launcher uses a few
workarounds:

| Problem | Solution |
| --- | --- |
| The game uses one global data folder (`%APPDATA%\VintagestoryData`). | Each instance starts the game with `--dataPath <instance>\data`, which gives it its own `Mods`, `Saves`, `ModConfig`, `Logs` and `clientsettings.json`. |
| The login session lives inside `clientsettings.json`. | The launcher keeps one copy of the login (`account.json`), copies it into an instance before launch and back afterwards. |
| `clientsettings.json` stores absolute mod paths. | Before launch, absolute `…\Mods` entries in `modPaths` are rewritten to the instance's own Mods folder. |
| New instances would start with default graphics and controls. | A new instance's settings are copied from your most recently used instance, or from your regular install. |
| There is no way to switch a mod off. | Disabled mods are moved to `<instance>\disabled-mods\`, outside the folder the game scans. |
| On Windows the game only ships as an installer. | The official installer runs silently into `versions\<version>\`. Its registry entries and shortcuts are snapshotted first and restored afterwards, so a regular install keeps working. The download is checked against the official MD5. |
| ModDB text search is fuzzy and unordered. | The whole catalogue (~4.5 MB) is cached for 6 hours and searched and ranked locally. |

## Design

The look and feel of Saga Launcher (the warm brown palette, the slide-to-play instance rows,
the sidebar, buttons and dialogs) was **designed by me**, the author of this project, in Figma.
The app's UI is built from those designs.

🎨 **Figma file:** [Saga Launcher UI on Figma](https://www.figma.com/design/PLACEHOLDER/Saga-Launcher) *(placeholder link)*

<div align="center">
<img src="docs/design-preview.svg" alt="Saga Launcher design preview (placeholder)" width="760">
<br><sub>Placeholder: a preview of the Figma design will go here.</sub>
</div>

## Tech stack

| Part | Choice | Why |
| --- | --- | --- |
| Language | **Rust** (2024 edition) | Fast, memory-safe, one self-contained exe. |
| UI | **[egui](https://github.com/emilk/egui) / eframe** on OpenGL (glow) | Native, immediate-mode GPU rendering. Redraws only on input or animation, so it uses no CPU while idle. No browser engine. |
| Fonts | Nunito (bundled, SIL Open Font License; see `assets/fonts/OFL.txt`), plus Windows' Segoe Fluent Icons and Segoe UI Emoji | A soft, rounded sans that stays readable at small sizes; one variable font file covers every weight. |
| Networking | `ureq` with native TLS | Small, blocking HTTP client run on worker threads. |
| Mod metadata | own ECMA-335 reader (`src/dotnet.rs`) | Reads `[ModInfo]` and `[ModDependency]` attributes straight from compiled mods, no .NET needed. |
| Other crates | `serde`, `json5`, `zip`, `image`, `rfd`, `tray-icon`, `winreg`, `windows-sys` | JSON(5), mod archives, thumbnails, file dialogs, tray, registry, window chrome. |

## Project structure

```
saga_launcher/
├── Cargo.toml
├── assets/                  logo and icon PNGs and the Nunito font, built into the exe
├── docs/                    README images (screenshots, icon, design preview)
├── design/brand/            logo and icon sources (SVG)
└── src/
    ├── main.rs              entry point, window setup
    ├── app.rs               app state, worker events, action queue
    ├── config.rs            launcher settings
    ├── paths.rs             data folder layout
    ├── jobs.rs              background work: installs, dependencies, updates, running the game
    ├── moddb.rs             ModDB API, catalogue index, search ranking, release selection
    ├── game.rs              official version list, silent installs, .NET runtime check
    ├── instance.rs          instances, mod scanning, dependency problems, worlds, logs
    ├── dotnet.rs            reads mod metadata from .NET assemblies and C# sources
    ├── launch.rs            --dataPath launch, shared login, modPaths fix-up
    ├── net.rs               HTTP helpers
    ├── thumbs.rs            async image loading with disk cache
    ├── theme.rs             colours, fonts, icons, logo, the no-rounded-corners rule (the app icon is the one exception)
    ├── widgets.rs           custom widgets (buttons, switches, search box, layout strips)
    ├── window.rs            custom title bar, window controls, edge resizing, tray
    ├── util.rs              small helpers (versions, sizes, durations)
    ├── ui_shots.rs          off-screen renders of every screen (tests only)
    └── views/
        ├── home.rs          home page, library, sidebar and quick launch
        ├── instance.rs      instance page: mods, worlds, logs, settings
        ├── browse.rs        mod browser and mod detail page
        └── versions.rs      game versions, launcher settings, dialogs
```

The UI thread never blocks: anything slow (network, disk, installs) runs in `jobs.rs` on worker
threads and reports back through a channel as events. Views don't change state directly; they
queue actions that `app.rs` handles once per frame.

## Development

```powershell
cargo run                 # debug build
cargo test                # unit tests
```

Some tests are opt-in (`--ignored`) because they need the network or a scratch data folder.

**Live ModDB dependency test.** Installs real mods into a throwaway instance:

```powershell
$env:SAGA_HOME = "$env:TEMP\saga-test-home"
cargo test live_dependency_flow -- --ignored --nocapture
```

**Off-screen UI renders.** Renders the real app without a window, with simulated mouse input,
and saves a PNG of every page, tab and dialog in normal, compact and smallest window sizes. The
run fails if two widgets share an ID, a common cause of flickering hover effects.

```powershell
$env:SAGA_HOME = "$env:TEMP\saga-shots-home"
$env:SAGA_SHOT_DIR = "$env:TEMP\saga-shots"
cargo test ui_shots -- --ignored --nocapture --test-threads=1
```

**Layout conventions.** Rows with content on both sides use `widgets::Strip` (fixed height,
both sides centred, right side placed first so nothing overlaps). Dialog buttons use
`widgets::dialog_buttons`, and settings rows use `views::instance::row`.

## Known limitations

- **Windows only** for now. The game installer handling and window chrome are Windows-specific.
- **Dependencies hosted outside the ModDB** (GitHub, Discord) can't be downloaded. The launcher
  names them so you can get them yourself.
- **Chinese, Japanese and Korean text** in a handful of mod names shows as boxes, to keep memory
  use low.
- **No prebuilt releases** yet.

## Contributing

Issues and pull requests are welcome. Before opening a PR, please run `cargo test`. For UI
changes, also run the off-screen renders above and look at the pages you touched.

## License

No license has been chosen yet. Until one is added, all rights are reserved by the author.

---

<div align="center">
<sub>Saga Launcher is a fan project and is not affiliated with or endorsed by Anego Studios.
Vintage Story is a trademark of Anego Studios.</sub>
</div>
