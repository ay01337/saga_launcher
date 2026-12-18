<div align="center">

<img src="docs/saga-icon.svg" alt="Saga Launcher icon" width="88">

## Saga Launcher

**An instance-based mod launcher for [Vintage Story](https://www.vintagestory.at/).**
Create separate instances, fill each one with mods from the official ModDB, and press Play.

![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-352a1e)
![Status](https://img.shields.io/badge/status-early%20development-a5603a)

<img src="docs/screenshots/home.png" alt="Saga Launchers home page with recently played instances and trending mods" width="860">

</div>

---

> **AI Transparency:** Parts of this project were created with AI assistance. In line with the voluntary [EU Code of Practice on Transparency of AI-generated Content](https://digital-strategy.ec.europa.eu/en/policies/code-practice-ai-generated-content) (EU AI Act, Article 50), AI-assisted work is disclosed here for transparency.

I did fully design the GUI myself and was originally planning to even implement it by hand (before LLMs, I only ever had my hands on shitty Electron stuff lol, so designing them was never hard) so I could practice and try out egui myself. But Im gonna be honest.. I have so much stuff to do, other projects, irl stuff etc and not enough free time to do this all by hand, so I just made the mockup and stuff in Figma and then let an LLM build it.

## Why “Saga”?

I always struggle really hard to find fitting names for projects. This time it was so bad that I even started thinking about German names, lol.

"Saga" is an old Germanic word for storytelling.. to be specific, about tales and stuff. The word is still used in German to this day, though you rarely hear it. I thought the name was quite fitting for Vintage Story because in each world and each playthrough, you basically create your own tale, your own "Saga."

Its easy to pronounce even for English speakers, so I was sold on the idea and just went with it.

### What it does

- Separate **instances**, each with its own mods, worlds and settings
- Browse and install mods from the **ModDB** right in the launcher, filter by category, version or author
- Mods that need other mods (libraries) get them installed too, and you can see which mod needs what
- Installs and updates **game versions** for you
- **Log in once** and every instance is logged in
- Slide to play straight from the sidebar
- Tells you when a new version of the launcher is out

### Requirements

- **Windows 10 or 11** (64-bit)
- The **.NET runtime** that your Vintage Story version needs. If its missing, the launcher
  tells you which one and links to the download.
- A **Vintage Story account**, to download the game and log in. (Once starting the first instance and logging in, future instances will be automatically logged in)

### Install

There are no prebuilt downloads yet. Once there are, they will be on the [Releases](https://github.com/ay01337/saga_launcher/releases) page.
Its a single `saga-launcher.exe` that needs no installer; put it anywhere and run it.

Until then you have to build it yourself, how that works is in the [technical details](for_devs.md#building-from-source).

**"Windows protected your PC"?** The first time you start it, Windows might show this warning. Thats because the launcher is new and not code-signed (signing certificates are expensive for a hobby project), it doesnt mean the file is harmful. Click **More info**, then **Run anyway**.
Only download Saga Launcher from here or its official ModDB page.

### Updates

When the launcher starts it checks if theres a new version. If there is, an **Update available** button shows up at the top of the window and opens the download page. You can turn this off in Settings.

### Where your stuff is saved

Everything (instances, mods, worlds, settings) is in `%APPDATA%\Saga Launcher`. You can open it from **Settings → Storage**.
Your regular Vintage Story install is never touched.

### Found a bug?

Open an [issue](https://github.com/ay01337/saga_launcher/issues) and attach the logs: in the launcher go to **Settings → Storage → Logs → Open**.
`launcher.log` says what happened in simple words, `debug.log` has the details I need to fix it. If the launcher crashed, please add `crash.log` too.

### Known limitations

- **Windows only** for now.
- **Mods that are only hosted outside the ModDB** (GitHub, Discord) can't be downloaded by the launcher. It tells you their names so you can get them yourself.
- **Chinese, Japanese and Korean text** in a handful of mod names shows as boxes, to keep memory
  use low. This is cuz my original request was "lowest memory usage possible" xd.
- **No prebuilt releases** yet.

### Contributing & License

Issues and pull requests are welcome.

Saga Launcher is open source under the [GNU General Public License v3.0](LICENSE). You can read the code, learn from it, fork it and send improvements. If you share a changed version, it has to stay open source under the same license, keep the original credit and make clear its not the official Saga Launcher.
The Saga name, logo and icon are not part of the license, please dont use them for your own builds or forks.

### For developers

**[For technical details press here](for_devs.md)**

---

<div align="center">
<sub>Saga Launcher is a fan project and is not affiliated with or endorsed by Anego Studios.
Vintage Story is a trademark of Anego Studios.</sub>
</div>
