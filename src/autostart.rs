//! "Start with Windows" support through `HKCU\...\Run`.

use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

use crate::win::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "QuickRes";

/// Command line Windows should run at logon.
fn command_line() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\" --minimized", exe.display())
}

fn open_run_key(access: u32) -> Option<HKEY> {
    let subkey = wide(RUN_KEY);
    let mut key: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            ptr::null_mut(),
            REG_OPTION_NON_VOLATILE,
            access,
            ptr::null(),
            &mut key,
            ptr::null_mut(),
        )
    };
    (status == ERROR_SUCCESS).then_some(key)
}

/// Stored command line, if the app is registered to start automatically.
pub fn registered_command() -> Option<String> {
    let key = open_run_key(KEY_QUERY_VALUE)?;
    let name = wide(VALUE_NAME);
    let mut buffer = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let mut kind = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            ptr::null_mut(),
            &mut kind,
            buffer.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

/// Whether the registry entry exists (and points at this executable).
pub fn is_enabled() -> bool {
    match registered_command() {
        Some(command) => command.contains("--minimized"),
        None => false,
    }
}

/// Add or remove the `Run` entry.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let key = open_run_key(KEY_SET_VALUE | KEY_QUERY_VALUE)
        .ok_or_else(|| "could not open the Windows startup registry key".to_owned())?;
    let name = wide(VALUE_NAME);

    let status = unsafe {
        if enabled {
            let command = wide(&command_line());
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                command.as_ptr() as *const u8,
                (command.len() * std::mem::size_of::<u16>()) as u32,
            )
        } else {
            RegDeleteValueW(key, name.as_ptr())
        }
    };
    unsafe { RegCloseKey(key) };

    match status {
        ERROR_SUCCESS => Ok(()),
        ERROR_FILE_NOT_FOUND if !enabled => Ok(()),
        code => Err(format!(
            "the Windows startup registry key could not be updated (error {code})"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_quotes_the_exe() {
        let command = command_line();
        assert!(command.starts_with('"'));
        assert!(command.ends_with("--minimized"));
    }
}
