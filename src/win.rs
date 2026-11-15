//! Small Win32 helpers: single instance guard, DPI awareness, shell
//! execution, message boxes and atomic file replacement.

use std::fs;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, SetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR, MB_ICONINFORMATION,
    MB_OK, SW_HIDE, SW_RESTORE, SW_SHOWNORMAL,
};

/// Window title, also used to find the running instance.
pub const WINDOW_TITLE: &str = "QuickRes";

/// Null terminated UTF-16, as expected by the `*W` Win32 APIs.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Opt into per-monitor DPI scaling before any window is created.
pub fn init_process() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Named mutex guard so only one tray icon exists per logon session.
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// `None` means another instance is already running.
    pub fn acquire(name: &str) -> Option<Self> {
        let name = wide(name);
        // `GetLastError` is only meaningful when reset first: `CreateMutexW`
        // does not clear a stale error code when it creates a new mutex.
        unsafe { SetLastError(0) };
        let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            // Fail open: a missing mutex must not stop the app from running.
            return Some(Self(handle));
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            None
        } else {
            Some(Self(handle))
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Bring an already running instance's window to the front.
pub fn focus_existing_window() {
    let title = wide(WINDOW_TITLE);
    unsafe {
        let hwnd: HWND = FindWindowW(ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

/// Name of the event a second launch signals to ask for the window.
const SHOW_EVENT: &str = "Local\\QuickResShow";

/// Auto reset event the running instance waits on, so a second launch can
/// bring the window back through egui instead of poking it with `ShowWindow`
/// (which leaves parts of the window unpainted).
pub struct ShowSignal(HANDLE);

impl ShowSignal {
    /// Create the event and spawn a watcher that calls `wake` on every signal.
    pub fn install(wake: impl Fn() + Send + 'static) -> Option<Self> {
        let name = wide(SHOW_EVENT);
        let handle = unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return None;
        }
        // `HANDLE` is a raw pointer, so it is passed to the thread as an
        // integer; the event itself is owned by `self` and outlives it.
        let raw = handle as usize;
        std::thread::spawn(move || loop {
            if unsafe { WaitForSingleObject(raw as HANDLE, INFINITE) } != WAIT_OBJECT_0 {
                break;
            }
            wake();
        });
        Some(Self(handle))
    }
}

impl Drop for ShowSignal {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Ask the running instance to show its window. `false` when none exists.
pub fn signal_running_instance() -> bool {
    let name = wide(SHOW_EVENT);
    unsafe {
        let handle = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if handle.is_null() {
            return false;
        }
        let ok = SetEvent(handle) != 0;
        CloseHandle(handle);
        ok
    }
}

/// Run a command through the shell, e.g. `runas` for elevation.
///
/// `show` decides whether the child gets a normal window or stays hidden; the
/// elevated helper must not flash a console, Explorer must be visible.
pub fn shell_execute(verb: &str, file: &Path, parameters: &str, show: bool) -> Result<(), String> {
    let verb_w = wide(verb);
    let file_w: Vec<u16> = file
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params_w = wide(parameters);
    let show_command = if show { SW_SHOWNORMAL } else { SW_HIDE };
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb_w.as_ptr(),
            file_w.as_ptr(),
            params_w.as_ptr(),
            ptr::null(),
            show_command,
        )
    };
    // ShellExecuteW returns a value <= 32 on failure.
    if result as isize <= 32 {
        return Err(format!(
            "Windows refused to run \"{}\" (shell error {})",
            file.display(),
            result as isize
        ));
    }
    Ok(())
}

/// Show `path` in Explorer: the file is selected inside its folder, a folder
/// is opened directly. Missing folders are created first, because a fresh
/// profile has no `%APPDATA%\QuickRes` until the first save.
pub fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    let folder = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    fs::create_dir_all(folder)
        .map_err(|error| format!("the settings folder could not be created ({error})"))?;

    // `explorer.exe /select,<file>` opens the parent folder with the file
    // highlighted; a bare path opens the folder itself.
    let parameters = if path.is_file() {
        format!("/select,\"{}\"", path.display())
    } else {
        format!("\"{}\"", folder.display())
    };
    let explorer = std::env::var_os("WINDIR")
        .map(|dir| Path::new(&dir).join("explorer.exe"))
        .unwrap_or_else(|| Path::new("explorer.exe").to_path_buf());
    shell_execute("open", &explorer, &parameters, true)
}

/// Modal message box, used for startup errors.
pub fn message_box(title: &str, text: &str) {
    let title = wide(title);
    let text = wide(text);
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// Same as [`message_box`] but with the error icon.
pub fn error_box(title: &str, text: &str) {
    let title = wide(title);
    let text = wide(text);
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Atomically replace `destination` with `source` (`MoveFileExW`).
pub fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    let source_w: Vec<u16> = source
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let destination_w: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let ok = unsafe {
        MoveFileExW(
            source_w.as_ptr(),
            destination_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Path of the log written by the elevated helper.
pub fn helper_log_path() -> std::path::PathBuf {
    std::env::temp_dir().join("QuickRes-helper.log")
}

/// Record why the elevated helper failed; it cannot show a window itself.
pub fn write_helper_error(message: &str) {
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(helper_log_path())
    {
        let _ = writeln!(file, "{message}");
    }
}

/// Last error the elevated helper reported, if it wrote one recently.
pub fn take_helper_error() -> Option<String> {
    let path = helper_log_path();
    let text = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    let last = text.lines().last()?.trim().to_owned();
    (!last.is_empty()).then_some(last)
}
