//! Global hotkey registration on top of `global-hotkey`.

use std::collections::HashMap;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;

use crate::config::Preset;

/// Owns the Win32 hotkey registrations and maps hotkey ids back to presets.
pub struct Hotkeys {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    /// hotkey id -> preset id
    by_hotkey: HashMap<u32, u32>,
}

impl Hotkeys {
    /// Must be called on the thread that pumps the Win32 message loop.
    pub fn new() -> Self {
        Self {
            manager: GlobalHotKeyManager::new().ok(),
            registered: Vec::new(),
            by_hotkey: HashMap::new(),
        }
    }

    pub fn available(&self) -> bool {
        self.manager.is_some()
    }

    /// Re-register every preset and report which ones Windows accepted.
    pub fn apply(&mut self, presets: &[Preset]) -> HashMap<u32, bool> {
        self.clear();

        let mut status = HashMap::new();
        let Some(manager) = self.manager.as_ref() else {
            for preset in presets {
                status.insert(preset.id, false);
            }
            return status;
        };

        for preset in presets {
            if !preset.has_hotkey() {
                continue;
            }
            let Some(code) = code_for(&preset.key) else {
                status.insert(preset.id, false);
                continue;
            };
            let hotkey = HotKey::new(Some(modifiers_for(&preset.modifier)), code);
            match manager.register(hotkey) {
                Ok(()) => {
                    self.by_hotkey.insert(hotkey.id(), preset.id);
                    self.registered.push(hotkey);
                    status.insert(preset.id, true);
                }
                Err(_) => {
                    status.insert(preset.id, false);
                }
            }
        }
        status
    }

    /// Preset triggered by a `GlobalHotKeyEvent` id.
    pub fn preset_for(&self, hotkey_id: u32) -> Option<u32> {
        self.by_hotkey.get(&hotkey_id).copied()
    }

    fn clear(&mut self) {
        if let Some(manager) = self.manager.as_ref() {
            if !self.registered.is_empty() {
                let _ = manager.unregister_all(&self.registered);
            }
        }
        self.registered.clear();
        self.by_hotkey.clear();
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.clear();
    }
}

/// `"Ctrl+Alt"` -> hotkey modifiers.
pub fn modifiers_for(name: &str) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    for part in name.split('+') {
        match part.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "alt" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            "win" | "meta" | "super" => modifiers |= Modifiers::META,
            _ => {}
        }
    }
    modifiers
}

/// `"A"` / `"7"` / `"F9"` -> W3C key code.
pub fn code_for(key: &str) -> Option<Code> {
    let key = key.trim();
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_ascii_alphabetic() => {
            let letter = letter.to_ascii_uppercase();
            Some(letter_code(letter))
        }
        (Some(digit), None) if digit.is_ascii_digit() => Some(digit_code(digit)),
        _ => {
            let number: u32 = key.strip_prefix(['F', 'f'])?.parse().ok()?;
            function_code(number)
        }
    }
}

fn letter_code(letter: char) -> Code {
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    LETTERS[(letter as usize) - ('A' as usize)]
}

fn digit_code(digit: char) -> Code {
    const DIGITS: [Code; 10] = [
        Code::Digit0,
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
    ];
    DIGITS[(digit as usize) - ('0' as usize)]
}

fn function_code(number: u32) -> Option<Code> {
    const FUNCTIONS: [Code; 24] = [
        Code::F1,
        Code::F2,
        Code::F3,
        Code::F4,
        Code::F5,
        Code::F6,
        Code::F7,
        Code::F8,
        Code::F9,
        Code::F10,
        Code::F11,
        Code::F12,
        Code::F13,
        Code::F14,
        Code::F15,
        Code::F16,
        Code::F17,
        Code::F18,
        Code::F19,
        Code::F20,
        Code::F21,
        Code::F22,
        Code::F23,
        Code::F24,
    ];
    number
        .checked_sub(1)
        .and_then(|index| FUNCTIONS.get(index as usize))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_parse() {
        assert_eq!(code_for("A"), Some(Code::KeyA));
        assert_eq!(code_for("z"), Some(Code::KeyZ));
        assert_eq!(code_for("0"), Some(Code::Digit0));
        assert_eq!(code_for("F12"), Some(Code::F12));
        assert_eq!(code_for("F24"), Some(Code::F24));
        assert_eq!(code_for("None"), None);
        assert_eq!(code_for("F25"), None);
        assert_eq!(code_for(""), None);
    }

    #[test]
    fn modifiers_parse() {
        assert_eq!(modifiers_for("None"), Modifiers::empty());
        assert_eq!(modifiers_for("Ctrl"), Modifiers::CONTROL);
        assert_eq!(
            modifiers_for("Ctrl+Alt+Shift"),
            Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT
        );
        assert_eq!(modifiers_for("Win"), Modifiers::META);
    }
}
