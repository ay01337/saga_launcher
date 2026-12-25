# Changelog

## 0.2.1 - 2026-12-25

* fixed dropdown overlapping with searchbar.

## 0.2.0 - 2026-12-20

* shortcut is now created on first startup so the application appears in windows search bar
* you can now import existing instances.
* added first startup pop up that asks user for some basic settings before they start their saga
* made it so the installed game version being reused for imports, so it isnt downloaded again
* added taking over the login from your normal vintage story install when importing
* added custom folder for saga's files
* added better detection of installed vintage story versions
* fixed dependency versions showing twice
* fixed some mods failing to install due to plain spaces

## 0.1.0 - 2026-12-19

### Added
- Sort for an instance's mods: Recent, Updated, Name, Size
- Dependencies show which mods need them ("needed by …"); libraries nothing needs anymore are marked "unused dependency"
- Click a mod's author to see all of their mods
- "Update available" button in the title bar when a new version is on GitHub (can be turned off in Settings)
- Crash reports and logs: `launcher.log` in plain words, `debug.log` for bug reports, `crash.log` when something goes wrong ("Open" button under Settings → Storage)
- The .exe now has the Saga icon and version details
- The shared login is checked on startup and when instances are created or deleted, so a login is never lost

### Changed
- Rounder app icon with a highlight that follows the corners
- "Forget login" now signs out of every instance, not just the launcher

### Fixed
- Pasting text copied from other apps
- Some ModDB mods failed to load with "invalid type: null"
- New instances asked you to log in again
- Uneven padding around the swipe-to-start bar
