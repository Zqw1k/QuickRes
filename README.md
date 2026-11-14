# QuickRes

**Switch the display resolution with global hotkeys — a Rust tray app with a real window.**

![QuickRes window](docs/screenshot.png)

QuickRes is a small Windows utility that lives in the notification area. Each resolution you use is
stored as a *preset*; give a preset a shortcut and the display changes without opening Windows
Settings. When you need a screen gone (for example an internal laptop panel) you can disable it from
the same window.

This repository is a Rust rewrite of the original PowerShell build, which is kept in
[`legacy/`](legacy/) for reference. No Node, no PowerShell scripts, no bundled `nircmd.exe` — every
display change goes straight through Win32.

## Features

- Instant resolution switching through global hotkeys you assign yourself.
- Editable preset table: two presets out of the box (1920 x 1080 and 1280 x 960), pick any mode the
  display advertises, add the resolution that is running right now, delete what you do not need.
- Tray icon with a context menu: quick switching, monitor toggle, open the window, start with
  Windows, exit.
- Monitor device chosen from a list Windows reports — no typing, so the selection always stays valid.
- Enable/disable a Plug and Play monitor (an internal panel, for example); the app relaunches itself
  with `runas`, so Windows shows the usual UAC prompt.
- Start with Windows, start minimised, light/dark theme.
- Single instance: launching it again brings the running window to the front.
- Settings in `%APPDATA%\QuickRes\settings.json`, with a one-time import of the old PowerShell file.

## Install

Download a build from the **Actions** tab (`quickres-windows-x64` artifact) and run `quickres.exe` —
it is portable, nothing to install — or build it yourself with [Rust](https://rustup.rs):

```powershell
git clone https://github.com/your-username/quickres.git
cd quickres
cargo build --release   # target\release\quickres.exe
```

Both toolchains work: MSVC or `x86_64-pc-windows-gnu`. `build.rs` embeds the icon and the version
metadata when `rc.exe` or `windres` is available; otherwise it prints a warning and the executable is
built without them.

## Usage

| Action | Result |
| --- | --- |
| Left-click the tray icon | Show the QuickRes window |
| Right-click the tray icon | Menu with the presets, monitor toggle, autostart and exit |
| `X` on the window | Hide to the notification area — the app and the shortcuts keep running |
| `Hide to tray` | Same as `X` |
| `Exit` (window or tray menu) | Quit the app |

In the window:

- **Resolutions** — one row per preset. Pick a resolution from the dropdown, then choose a `Modifier`
  and a `Key` to give it a global shortcut. `Status` turns green once Windows accepts the combination
  and amber when another program already owns it. `Apply` switches immediately.
- **+ Add current resolution** — adds a preset for the mode that is active right now, without a
  shortcut; assign one if you want it.
- **Restore defaults** — back to the two built-in presets (no shortcuts).
- **Monitor device** — the dropdown lists every monitor Windows currently reports, `Refresh` scans
  again, and the state plus the enable/disable button sit underneath.
- **Startup and appearance** — start with Windows, start minimised, dark theme, and the path of the
  settings file (`Open folder` reveals it).

Presets start without shortcuts on purpose: pick combinations that do not clash with the rest of your
software. Overlapping shortcuts are reported in the table and in the status bar.

## Settings file

`%APPDATA%\QuickRes\settings.json`, written atomically and repaired on load — a broken file falls
back to the defaults instead of stopping the app.

```json
{
  "version": 1,
  "presets": [
    {
      "id": 1,
      "width": 1920,
      "height": 1080,
      "bits": 32,
      "modifier": "None",
      "key": "None"
    },
    {
      "id": 2,
      "width": 1280,
      "height": 960,
      "bits": 32,
      "modifier": "Ctrl+Alt",
      "key": "K"
    }
  ],
  "monitor_device": "Integrated Monitor",
  "start_with_windows": false,
  "start_minimized": false,
  "dark_mode": true
}
```

`modifier` accepts `None`, `Ctrl`, `Alt`, `Shift`, `Ctrl+Alt`, `Ctrl+Shift`, `Alt+Shift`,
`Ctrl+Alt+Shift`, `Win`, `Ctrl+Win`, `Alt+Win`. `key` accepts `None`, `A`–`Z`, `0`–`9`, `F1`–`F24`.
`monitor_device` is normally written by the dropdown; if the device is missing at startup the app
falls back to `Integrated Monitor` or the first monitor it finds.

## Command line

```
quickres.exe [--minimized]
quickres.exe --set-monitor <enable|disable> [--device <name>]
quickres.exe --help
quickres.exe --version
```

`--set-monitor` is internal: the window uses it to re-launch itself elevated.

## Layout

```
src/
  main.rs      entry point, argument parsing, single-instance gate
  app.rs       state, tray/hotkey events, actions, persistence
  ui.rs        egui layout
  config.rs    settings load/save, legacy import
  display.rs   mode enumeration and switching (EnumDisplaySettingsW / ChangeDisplaySettingsExW)
  monitor.rs   monitor discovery and enable/disable (SetupAPI + cfgmgr32)
  hotkey.rs    global hotkey registration
  tray.rs      tray icon and context menu
  autostart.rs HKCU\...\Run entry
  win.rs       shared Win32 helpers (mutex, show event, dialogs, atomic replace)
assets/        icon embedded in the executable and the tray
docs/          screenshot
legacy/        the previous PowerShell/Node implementation
```

## How it works

- Switching uses `ChangeDisplaySettingsExW` with the exact `DEVMODE` the driver reports, preferring
  the refresh rate the display is running at; the change is stored in the registry so it survives a
  reboot.
- Enabling or disabling a monitor requires administrator rights, so the app starts a second copy of
  itself with the `runas` verb and that copy calls `CM_Enable_DevNode` / `CM_Disable_DevNode`.
- A named mutex (`Local\QuickResTray`) keeps a single instance; a second launch signals the
  `Local\QuickResShow` event and the running window comes back through egui, so it repaints fully.
- The interface uses egui's bundled fonts and is ASCII-only English.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| A shortcut is shown in amber as `in use` | Another program owns that combination — pick a different key |
| The device list is empty | The monitor driver may not be reporting; press `Refresh`, and check Device Manager → Monitors |
| Enabling/disabling a monitor does nothing | Accept the UAC prompt; if it still fails, check `%TEMP%\QuickRes-helper.log` |
| No tray icon | Taskbar settings → Other system tray icons → enable QuickRes |
| Launching the app shows no window | It is probably set to start minimised — left-click the tray icon, or run `quickres.exe` again |

## Tests

```powershell
cargo test
cargo clippy --all-targets
cargo fmt --check
```

The suites cover settings round-trips and repair, legacy imports, shortcut parsing, device
resolution and the autostart command line.

## License

MIT — see [LICENSE](LICENSE).
