<div align="center">

<img src="docs/saga-icon.svg" alt="Saga Launcher icon" width="88">

## Saga Launcher

**An instance-based mod launcher for [Vintage Story](https://www.vintagestory.at/).**
Create separate instances, fill each one with mods from the official ModDB, and press Play.

![Rust](https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/UI-egui%20%2F%20OpenGL-6b6a3a)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-352a1e)
![Status](https://img.shields.io/badge/status-early%20development-a5603a)

<img src="docs/screenshots/home.png" alt="Saga Launchers home page with recently played instances and trending mods" width="860">

</div>

---

> **AI Transparency:** Parts of this project were created with AI assistance. In line with the voluntary [EU Code of Practice on Transparency of AI-generated Content](https://digital-strategy.ec.europa.eu/en/policies/code-practice-ai-generated-content) (EU AI Act, Article 50), AI-assisted work is disclosed here for transparency.

I did fully design the GUI myself and was originally planning to even implement it by hand (before LLMs, I only ever had my hands on shitty Electron stuff lol, so designing them was never hard) so I could practice and try out egui myself. But Im gonna be honest.. I have so much stuff to do, other projects, irl stuff etc and not enough free time to do this all by hand, so I just made the mockup and stuff in Figma and then let an LLM build it.

### Contents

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

I always struggle really hard to find fitting names for projects. This time it was so bad that I even started thinking about German names, lol.

"Saga" is an old Germanic word for storytelling.. to be specific, about tales and stuff. The word is still used in German to this day, though you rarely hear it. I thought the name was quite fitting for Vintage Story because in each world and each playthrough, you basically create your own tale, your own "Saga."

Its easy to pronounce even for English speakers, so I was sold on the idea and just went with it.

### Features

| | |
| --- | --- |
| Instances | Isolated mods, worlds, configs, and launch args. |
| Home | Recent instances and trending mods over your latest screenshot. |
| Mod browser | Instant local search, filters, sorting, and version checks. |
| One-click installs | Pick versions, changelogs, and galleries. |
| Auto-dependencies | Finds and installs needed libraries (asks first by default). |
| Clean removal | Offers to remove unused libraries. |
| Updates | Per-instance updates with one-click update all. |
| Problem detection | Flags dependency issues with one-click fixes. |
| Drag & drop | Drop `.zip`, `.dll`, or `.cs` mods onto the window. |
| Game versions | Auto-downloads versions on launch or reuses existing ones. |
| Shared login | Log in once or import from main install. |
| Quick launch | Start from the sidebar via swipe, slide, or click. |
| Lightweight | ~9 MB native exe, no Electron/web views, idle CPU is zero. |
| Polish | Earthy dark theme, custom accents, compact mode, scaling, tray minimize. |

### Screenshots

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

### Getting started

### Requirements

- **Windows 10 or 11** (64-bit)
- The **.NET runtime** that your Vintage Story version needs. If its missing, the launcher
  tells you which one and links to the download.
- A **Vintage Story account**, to download the game and log in. (Once starting the first instance and logging in, future instances will be automatically logged in)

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

### How it works with Vintage Story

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

### Tech stack

| Part | Choice | Why |
| --- | --- | --- |
| Language | **Rust** (2024 edition) | Fast, memory-safe, one self-contained exe. |
| UI | **[egui](https://github.com/emilk/egui) / eframe** on OpenGL (glow) | Native, immediate-mode GPU rendering. Redraws only on input or animation, so it uses no CPU while idle. No browser engine. |
| Fonts | Nunito (bundled, SIL Open Font License; see `assets/fonts/OFL.txt`), plus Windows' Segoe Fluent Icons and Segoe UI Emoji | A soft, rounded sans that stays readable at small sizes; one variable font file covers every weight. |
| Networking | `ureq` with native TLS | Small, blocking HTTP client run on worker threads. |
| Mod metadata | own ECMA-335 reader (`src/dotnet.rs`) | Reads `[ModInfo]` and `[ModDependency]` attributes straight from compiled mods, no .NET needed. |
| Other crates | `serde`, `json5`, `zip`, `image`, `rfd`, `tray-icon`, `winreg`, `windows-sys` | JSON(5), mod archives, thumbnails, file dialogs, tray, registry, window chrome. |

### Development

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

### Known limitations

- **Windows only** for now. The game installer handling and window chrome are Windows-specific.
- **Dependencies hosted outside the ModDB** (GitHub, Discord) can't be downloaded. The launcher
  names them so you can get them yourself.
- **Chinese, Japanese and Korean text** in a handful of mod names shows as boxes, to keep memory
  use low. This is cuz my original request was "lowest memory usage possible" xd.
- **No prebuilt releases** yet.

### Contributing

Issues and pull requests are welcome. Before opening a PR, please run `cargo test`. For UI
changes, also run the off-screen renders above and look at the pages you touched.

### License

No license has been chosen yet. Until one is added, all rights are reserved by the author.

---

<div align="center">
<sub>Saga Launcher is a fan project and is not affiliated with or endorsed by Anego Studios.
Vintage Story is a trademark of Anego Studios.</sub>
</div>
