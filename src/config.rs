//! Persisted application settings (`%APPDATA%\QuickRes\settings.json`).
//!
//! The format is plain JSON so it can be hand edited or committed to a
//! dotfiles repository. Everything is optional: a missing or malformed file
//! falls back to the built-in defaults instead of failing to start.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Name used for the app data folder, the tray tooltip and the window title.
pub const APP_NAME: &str = "QuickRes";
/// Upper bound so a hand written config cannot spam the tray menu.
pub const MAX_PRESETS: usize = 16;
/// Bits per pixel used by the built in presets.
const DEFAULT_BITS: u32 = 32;

/// Tooltip shown when the pointer rests on the tray icon.
pub const TRAY_TOOLTIP: &str = "QuickRes - display resolution switcher";

/// A resolution the user can switch to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    /// Stable identifier, also used inside tray menu ids.
    pub id: u32,
    pub width: u32,
    pub height: u32,
    /// Bits per pixel as reported by `EnumDisplaySettingsW`.
    pub bits: u32,
    /// `"None"`, `"Ctrl"`, `"Ctrl+Alt"`, ... see [`modifier_names`].
    pub modifier: String,
    /// `"None"`, `"A".."Z"`, `"0".."9"`, `"F1".."F24"`, see [`key_names`].
    pub key: String,
}

impl Preset {
    /// `"1920 x 1080"` - the label used in the UI, menus and status messages.
    pub fn size_label(&self) -> String {
        format!("{} x {}", self.width, self.height)
    }

    /// Human readable shortcut, e.g. `"Ctrl+Alt+A"`, or `"None"`.
    pub fn shortcut_label(&self) -> String {
        if self.key == "None" {
            "None".to_owned()
        } else {
            format!("{}+{}", self.modifier, self.key)
        }
    }

    /// A preset with no hotkey can still be applied from the UI / tray menu.
    pub fn has_hotkey(&self) -> bool {
        self.key != "None" && self.modifier != "None"
    }

    /// Name shown in the tray menu, with the shortcut when there is one.
    pub fn menu_label(&self) -> String {
        if self.has_hotkey() {
            format!("{}  ({})", self.size_label(), self.shortcut_label())
        } else {
            self.size_label()
        }
    }
}

/// Everything that survives a restart.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Schema version, bumped when the shape of the file changes.
    pub version: u32,
    pub presets: Vec<Preset>,
    /// Friendly name of the PnP monitor device that can be disabled.
    pub monitor_device: String,
    /// Register the app in `HKCU\...\Run`.
    pub start_with_windows: bool,
    /// Start hidden in the notification area.
    pub start_minimized: bool,
    pub dark_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            presets: default_presets(),
            monitor_device: "Integrated Monitor".to_owned(),
            start_with_windows: false,
            // Shown on the first run, so a fresh install does not look broken.
            start_minimized: false,
            dark_mode: true,
        }
    }
}

/// The presets a fresh install starts with: the two sizes the original
/// QuickRes build shipped with. Shortcuts start unset - the user picks the
/// key combination that suits them in the window.
pub fn default_presets() -> Vec<Preset> {
    let preset = |id, width, height| Preset {
        id,
        width,
        height,
        bits: DEFAULT_BITS,
        modifier: "None".to_owned(),
        key: "None".to_owned(),
    };

    vec![preset(1, 1920, 1080), preset(2, 1280, 960)]
}

/// Modifier choices offered by the UI, ordered from plain to exotic.
pub fn modifier_names() -> &'static [&'static str] {
    &[
        "None",
        "Ctrl",
        "Alt",
        "Shift",
        "Ctrl+Alt",
        "Ctrl+Shift",
        "Alt+Shift",
        "Ctrl+Alt+Shift",
        "Win",
        "Ctrl+Win",
        "Alt+Win",
    ]
}

/// Key choices offered by the UI: `None`, `A`-`Z`, `0`-`9`, `F1`-`F24`.
pub fn key_names() -> &'static [&'static str] {
    &[
        "None", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
        "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7",
        "8", "9", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13",
        "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
    ]
}

impl Settings {
    /// Clamp and repair whatever was loaded so the UI can trust the values.
    pub fn normalize(&mut self) {
        if self.version == 0 {
            self.version = 1;
        }
        if self.presets.is_empty() {
            self.presets = default_presets();
        }
        self.presets.truncate(MAX_PRESETS);

        let modifiers = modifier_names();
        let keys = key_names();
        let mut used_ids = Vec::new();
        let mut next_id = self.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1;

        for preset in &mut self.presets {
            if preset.id == 0 || used_ids.contains(&preset.id) {
                preset.id = next_id;
                next_id += 1;
            }
            used_ids.push(preset.id);

            preset.width = preset.width.clamp(320, 16_384);
            preset.height = preset.height.clamp(200, 16_384);
            if preset.bits == 0 {
                preset.bits = DEFAULT_BITS;
            }
            if !modifiers.contains(&preset.modifier.as_str()) {
                preset.modifier = "None".to_owned();
            }
            if !keys.contains(&preset.key.as_str()) {
                preset.key = "None".to_owned();
            }
        }

        if self.monitor_device.trim().is_empty() {
            self.monitor_device = "Integrated Monitor".to_owned();
        }
    }

    /// Id that is not used yet, for a freshly added preset.
    pub fn next_preset_id(&self) -> u32 {
        self.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1
    }

    /// Presets sharing the same shortcut - the UI warns about these and only
    /// the first one will actually register.
    pub fn duplicate_shortcuts(&self) -> Vec<String> {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for preset in self.presets.iter().filter(|p| p.has_hotkey()) {
            *seen.entry(preset.shortcut_label()).or_default() += 1;
        }
        seen.into_iter()
            .filter(|(_, count)| *count > 1)
            .map(|(label, count)| format!("{label} is used {count} times"))
            .collect()
    }

    /// Load from disk, repairing and migrating older formats.
    pub fn load(path: &Path) -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let mut settings = match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(settings) => settings,
                Err(err) => {
                    warnings.push(format!(
                        "settings.json could not be parsed ({err}), using defaults"
                    ));
                    Settings::default()
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                // First run of the Rust build: try to import the PowerShell one.
                match legacy_settings_path()
                    .filter(|legacy| legacy.exists())
                    .and_then(|legacy| import_legacy(&legacy).map_err(|e| warnings.push(e)).ok())
                {
                    Some(presets) => {
                        warnings
                            .push("Imported presets from the previous QuickRes build".to_owned());
                        Settings {
                            presets,
                            ..Settings::default()
                        }
                    }
                    None => Settings::default(),
                }
            }
            Err(err) => {
                warnings.push(format!(
                    "settings.json could not be read ({err}), using defaults"
                ));
                Settings::default()
            }
        };

        settings.normalize();
        (settings, warnings)
    }

    /// Atomically write the file, so a crash never truncates it.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, text).map_err(|e| format!("could not write {}: {e}", temp.display()))?;
        crate::win::replace_file(&temp, path)
            .map_err(|e| format!("could not update {}: {e}", path.display()))
    }
}

/// `%APPDATA%\QuickRes\settings.json`, or the executable folder as a fallback
/// for portable / locked down setups.
pub fn settings_path() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(appdata) if !appdata.is_empty() => {
            PathBuf::from(appdata).join(APP_NAME).join("settings.json")
        }
        _ => exe_dir().unwrap_or_default().join("settings.json"),
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

/// `settings.json` written by the old PowerShell version next to the scripts.
fn legacy_settings_path() -> Option<PathBuf> {
    exe_dir().map(|dir| dir.join("settings.json"))
}

/// The PowerShell build stored `{ "1920 1080 32": { Modifier, Key, Name } }`;
/// the display name is ignored, sizes and shortcuts are kept.
#[derive(Debug, Deserialize)]
struct LegacyShortcut {
    #[serde(default)]
    #[serde(alias = "Modifier")]
    modifier: Option<String>,
    #[serde(default)]
    #[serde(alias = "Key")]
    key: Option<String>,
}

fn import_legacy(path: &Path) -> Result<Vec<Preset>, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("legacy settings could not be read ({e})"))?;
    let raw: BTreeMap<String, LegacyShortcut> = serde_json::from_str(&text)
        .map_err(|e| format!("legacy settings could not be parsed ({e})"))?;

    let mut presets = Vec::new();
    for (size, shortcut) in raw {
        let mut parts = size.split_whitespace();
        let (width, height) = match (
            parts.next().and_then(|v| v.parse::<u32>().ok()),
            parts.next().and_then(|v| v.parse::<u32>().ok()),
        ) {
            (Some(width), Some(height)) => (width, height),
            _ => continue,
        };
        let bits = parts
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(DEFAULT_BITS);

        presets.push(Preset {
            id: presets.len() as u32 + 1,
            width,
            height,
            bits,
            modifier: shortcut.modifier.unwrap_or_else(|| "None".to_owned()),
            key: shortcut.key.unwrap_or_else(|| "None".to_owned()),
        });
    }

    if presets.is_empty() {
        return Err("legacy settings did not contain any usable preset".to_owned());
    }
    Ok(presets)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("quickres-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_are_two_sizes_without_shortcuts() {
        let mut settings = Settings::default();
        settings.normalize();
        let mut ids: Vec<u32> = settings.presets.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), settings.presets.len());
        assert_eq!(settings.duplicate_shortcuts().len(), 0);

        let sizes: Vec<(u32, u32)> = settings
            .presets
            .iter()
            .map(|p| (p.width, p.height))
            .collect();
        assert_eq!(sizes, vec![(1920, 1080), (1280, 960)]);
        assert!(settings.presets.iter().all(|p| !p.has_hotkey()));
    }

    #[test]
    fn normalize_repairs_broken_values() {
        let mut settings = Settings {
            presets: vec![
                Preset {
                    id: 0,
                    width: 10,
                    height: 10,
                    bits: 0,
                    modifier: "Bogus".to_owned(),
                    key: "Bogus".to_owned(),
                },
                Preset {
                    id: 0,
                    width: 1920,
                    height: 1080,
                    bits: 32,
                    modifier: "Ctrl".to_owned(),
                    key: "K".to_owned(),
                },
            ],
            ..Settings::default()
        };
        settings.normalize();

        assert_eq!(settings.presets[0].id, 1);
        assert_eq!(settings.presets[1].id, 2);
        assert_eq!(settings.presets[0].size_label(), "320 x 200");
        assert_eq!(settings.presets[0].modifier, "None");
        assert_eq!(settings.presets[0].key, "None");
        assert_eq!(settings.presets[0].bits, 32);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("settings.json");
        let mut settings = Settings::default();
        settings.presets[1].key = "F9".to_owned();
        settings.monitor_device = "My Monitor".to_owned();
        settings.save(&path).unwrap();

        let (loaded, warnings) = Settings::load(&path);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(loaded.presets[1].key, "F9");
        assert_eq!(loaded.monitor_device, "My Monitor");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let dir = temp_dir("broken");
        let path = dir.join("settings.json");
        fs::write(&path, "{ not json").unwrap();
        let (loaded, warnings) = Settings::load(&path);
        assert_eq!(loaded.presets.len(), default_presets().len());
        assert_eq!(warnings.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_file_is_imported_without_names() {
        let dir = temp_dir("legacy");
        let path = dir.join("settings.json");
        fs::write(
            &path,
            r#"{
                "1280 960 32": { "Modifier": "Ctrl+Alt", "Key": "None", "Name": "1280 x 960" },
                "1920 1080 32": { "Modifier": "Ctrl+Alt", "Key": "A", "Name": "Full HD" }
            }"#,
        )
        .unwrap();

        let presets = import_legacy(&path).unwrap();
        assert_eq!(presets.len(), 2);
        let full_hd = presets
            .iter()
            .find(|preset| preset.width == 1920)
            .expect("1920 preset");
        assert_eq!(full_hd.size_label(), "1920 x 1080");
        assert_eq!(full_hd.shortcut_label(), "Ctrl+Alt+A");
        let small = presets
            .iter()
            .find(|preset| preset.width == 1280)
            .expect("1280 preset");
        assert!(!small.has_hotkey());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_files_with_preset_names_still_load() {
        let dir = temp_dir("oldnames");
        let path = dir.join("settings.json");
        fs::write(
            &path,
            r#"{
                "version": 1,
                "presets": [
                    { "id": 1, "name": "Old name", "width": 1920, "height": 1080,
                      "bits": 32, "modifier": "Ctrl+Alt", "key": "A" }
                ]
            }"#,
        )
        .unwrap();

        let (loaded, warnings) = Settings::load(&path);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(loaded.presets.len(), 1);
        assert_eq!(loaded.presets[0].shortcut_label(), "Ctrl+Alt+A");
        let _ = fs::remove_dir_all(&dir);
    }
}
