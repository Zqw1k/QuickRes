# Changelog

All notable changes to QuickRes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-11-15

### Added

- Full Rust rewrite: a single `quickres.exe`, no Node, no PowerShell, no `nircmd.exe`.
- egui window with the preset table, a resolution picker fed by the modes the driver advertises, and
  a button that adds the resolution currently in use.
- Global hotkeys per preset (`Ctrl`/`Alt`/`Shift`/`Win` plus `A`–`Z`, `0`–`9`, `F1`–`F24`), with
  the combinations another program owns flagged in the table.
- Tray icon and menu: quick switching, monitor toggle, open the window, autostart, exit.
- Monitor device picker fed by Plug and Play discovery — no free-text device name, so the stored
  value can always be selected again.
- Enable/disable a Plug and Play monitor through SetupAPI + cfgmgr32; the app relaunches itself with
  the `runas` verb for elevation.
- Single instance via a named mutex; a second launch wakes the running window.
- Settings in `%APPDATA%\QuickRes\settings.json`, written atomically, repaired on load, with a
  one-time import of the PowerShell presets.
- Start with Windows through `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Start minimised, light/dark theme, hide-to-tray on close.
- Elevated helper failures are logged to `%TEMP%\QuickRes-helper.log`.
- GitHub Actions workflow: formatting, clippy, tests and a release build on `windows-latest`.

### Changed

- Presets no longer carry a display name; the resolution and shortcut identify them.
- Only two presets ship by default (1920 x 1080 and 1280 x 960) and none of them has a shortcut, so
  the user picks the keys.
- Switching a resolution keeps the current refresh rate instead of always choosing the highest one.
- The monitor state, the current resolution and the tray menu are re-checked every two seconds — and
  twice a second while an elevated change is in flight — instead of every 20 seconds, so the window
  catches up as soon as Windows applies a change.
- Helper text, table headers, the status column and the status bar are one size larger.
- The executable description is now just `Display resolution switcher`, short enough for Task
  Manager's Description column.
- The window opens slightly shorter, so the content fills it instead of leaving a gap.
- The previous PowerShell implementation moved to [`legacy/`](legacy/).

### Fixed

- Two copies can no longer fight over the tray icon as the old script did.
- Reopening the app now repaints the whole window (it previously used `ShowWindow` directly, which
  left parts blank).
- `Open folder` now actually shows up: Explorer was started with a hidden window, and a fresh profile
  has no `%APPDATA%\QuickRes` folder to select. The folder is created on demand and `settings.json`
  is highlighted inside it.

## [0.x] - PowerShell build

- Tray app written in PowerShell + WinForms: resolution switching through `nircmd.exe`, hotkeys
  registered with `RegisterHotKey`, presets stored in `settings.json` next to the script.
