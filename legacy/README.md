# QuickRes — legacy build (PowerShell / Node)

This folder keeps the original QuickRes implementation from before the Rust rewrite. It still runs on
Windows and is useful when comparing behaviour, but **the Rust build in the repository root is the
supported one**.

## Files

| File | Purpose |
| --- | --- |
| `_tray_temp.ps1` | The whole application: tray icon, menu, global hotkeys, resolution switching |
| `toggle-monitor.ps1` | Enables/disables a Plug and Play monitor, needs administrator rights |
| `index.js` | Starts `_tray_temp.ps1` hidden through Node |
| `_launcher.vbs` | Starts it hidden through Windows Script Host (no Node needed) |
| `run.bat` | Double-click entry point, calls `_launcher.vbs` |
| `settings.json` | Presets and shortcuts, keyed by `"<width> <height> <bits>"` |

The old build needs `nircmd.exe` (NirSoft) next to `_tray_temp.ps1`. That binary is not committed;
download it from <https://www.nirsoft.net/utils/nircmd.html> and unpack `nircmd.exe` into this folder.
The icon is shared with the new build: [`../assets/icon.ico`](../assets/icon.ico).

## Running the old build

```powershell
# option 1: double-click run.bat
# option 2: start it directly
powershell -STA -ExecutionPolicy Bypass -NoProfile -WindowStyle Hidden -File .\_tray_temp.ps1
```

## Moving to the Rust build

The Rust app reads the old `settings.json` **once**, when `%APPDATA%\QuickRes\settings.json` does not
exist yet. Copy this `settings.json` next to `quickres.exe` (or into the folder containing the
executable) and start the app; sizes and shortcuts are imported, the old display names are dropped
because presets are identified by their resolution now.

## Why it was rewritten

- No dependency on `nircmd.exe` (third-party binary) — resolution changes call
  `ChangeDisplaySettingsExW` directly.
- No Node and no hidden-window launcher scripts.
- A real window instead of a WinForms tray menu.
- One executable handles both the GUI and the elevated helper process.
