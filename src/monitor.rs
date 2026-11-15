//! Enable / disable a Plug and Play monitor device.
//!
//! Windows only allows this from an elevated process, so the GUI spawns
//! itself again with [`MONITOR_FLAG`] through the `runas` verb and the child
//! performs the actual change before exiting.

use std::ptr;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Disable_DevNode, CM_Enable_DevNode, CM_Get_DevNode_Status, CM_Locate_DevNodeW,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW, CM_DISABLE_UI_NOT_OK,
    CM_LOCATE_DEVNODE_NORMAL, CM_PROB_DISABLED, CR_SUCCESS, DIGCF_PRESENT, GUID_DEVCLASS_MONITOR,
    HDEVINFO, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
};
use windows_sys::Win32::Foundation::GetLastError;

/// Everything the child process reports back through its exit code.
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILED: i32 = 1;

/// Command line switch used by the elevated helper.
pub const MONITOR_FLAG: &str = "--set-monitor";
/// Companion switch carrying the device name.
pub const DEVICE_FLAG: &str = "--device";

/// Default device name, matching the old PowerShell script.
pub const DEFAULT_DEVICE: &str = "Integrated Monitor";

/// Result of looking the configured monitor up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonitorState {
    /// Device present and running.
    Enabled,
    /// Device present but disabled (problem code 22).
    Disabled,
    /// No device with that friendly name.
    Missing,
    /// Several devices share the friendly name - refuse to guess.
    Multiple,
    /// Driver reports an unexpected problem.
    Unavailable(String),
}

impl MonitorState {
    pub fn label(&self) -> String {
        match self {
            Self::Enabled => "Enabled".to_owned(),
            Self::Disabled => "Disabled".to_owned(),
            Self::Missing => "Not found".to_owned(),
            Self::Multiple => "Multiple matching devices".to_owned(),
            Self::Unavailable(reason) => format!("Unavailable ({reason})"),
        }
    }

    /// Action the UI should offer, if any.
    pub fn action(&self) -> Option<&'static str> {
        match self {
            Self::Enabled => Some("disable"),
            Self::Disabled => Some("enable"),
            _ => None,
        }
    }
}

struct Device {
    name: String,
    instance_id: String,
    problem: u32,
    started: bool,
}

/// Snapshot of the configured monitor.
pub fn query(friendly_name: &str) -> MonitorState {
    match find_devices(friendly_name) {
        Err(reason) => MonitorState::Unavailable(reason),
        Ok(devices) => match devices.len() {
            0 => MonitorState::Missing,
            1 => {
                let device = &devices[0];
                if device.problem == CM_PROB_DISABLED {
                    MonitorState::Disabled
                } else if device.problem == 0 && device.started {
                    MonitorState::Enabled
                } else {
                    MonitorState::Unavailable(format!("problem code {}", device.problem))
                }
            }
            _ => MonitorState::Multiple,
        },
    }
}

/// Friendly names of the monitors currently attached to this machine, for the
/// device picker. Sorted, case-insensitively de-duplicated.
pub fn list_monitors() -> Vec<String> {
    let mut names: Vec<String> = match enumerate_devices() {
        Ok(devices) => devices.into_iter().map(|device| device.name).collect(),
        Err(_) => Vec::new(),
    };
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

/// Keep `configured` when it is still plugged in, otherwise fall back to the
/// built in name or the first detected device. This keeps the picker on an
/// entry the user can actually choose.
pub fn resolve_device(configured: &str, available: &[String]) -> String {
    if available
        .iter()
        .any(|name| name.eq_ignore_ascii_case(configured))
    {
        return configured.to_owned();
    }
    if let Some(default) = available
        .iter()
        .find(|name| name.eq_ignore_ascii_case(DEFAULT_DEVICE))
    {
        return default.clone();
    }
    available
        .first()
        .cloned()
        .unwrap_or_else(|| DEFAULT_DEVICE.to_owned())
}

/// Enable or disable the device. Requires an elevated process.
pub fn set_enabled(friendly_name: &str, enable: bool) -> Result<(), String> {
    let devices = find_devices(friendly_name)?;
    if devices.is_empty() {
        return Err(format!("\"{friendly_name}\" was not found."));
    }
    if devices.len() > 1 {
        return Err(format!(
            "More than one device is named \"{friendly_name}\" - nothing was changed."
        ));
    }
    let device = &devices[0];

    let instance: Vec<u16> = device
        .instance_id
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut node = 0u32;
    if unsafe { CM_Locate_DevNodeW(&mut node, instance.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) }
        != CR_SUCCESS
    {
        return Err("Windows could not open the monitor device node.".to_owned());
    }

    let result = unsafe {
        if enable {
            CM_Enable_DevNode(node, 0)
        } else {
            CM_Disable_DevNode(node, CM_DISABLE_UI_NOT_OK)
        }
    };
    if result != CR_SUCCESS {
        let hint = if enable { "enable" } else { "disable" };
        return Err(format!(
            "Windows could not {hint} the monitor (configuration error 0x{result:X})."
        ));
    }
    Ok(())
}

/// Handle the elevated helper invocation, if `args` contains the flag.
pub fn run_helper(args: &[String]) -> Option<i32> {
    let index = args.iter().position(|arg| arg == MONITOR_FLAG)?;
    let action = args.get(index + 1).map(String::as_str).unwrap_or_default();
    let name = value_of(args, DEVICE_FLAG).unwrap_or_else(|| DEFAULT_DEVICE.to_owned());
    let enable = match action {
        "enable" => true,
        "disable" => false,
        _ => return Some(EXIT_FAILED),
    };
    match set_enabled(&name, enable) {
        Ok(()) => Some(EXIT_OK),
        Err(reason) => {
            // The child is hidden, so leave a breadcrumb for the parent / user.
            crate::win::write_helper_error(&reason);
            Some(EXIT_FAILED)
        }
    }
}

/// Start `quickres.exe --set-monitor <action>` elevated.
pub fn relaunch_elevated(action: &str, device: &str) -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("could not locate the executable: {e}"))?;
    // Quote the device name: it usually contains a space.
    let params = format!("{MONITOR_FLAG} {action} {DEVICE_FLAG} \"{device}\"");
    crate::win::shell_execute("runas", &exe, &params, false)
}

fn value_of(args: &[String], flag: &str) -> Option<String> {
    let index = args.iter().position(|arg| arg == flag)?;
    args.get(index + 1).cloned()
}

fn find_devices(friendly_name: &str) -> Result<Vec<Device>, String> {
    let mut devices = enumerate_devices()?;
    devices.retain(|device| device.name.eq_ignore_ascii_case(friendly_name));
    Ok(devices)
}

/// Every monitor device Plug and Play reports as present.
fn enumerate_devices() -> Result<Vec<Device>, String> {
    unsafe {
        let set: HDEVINFO = SetupDiGetClassDevsW(
            &GUID_DEVCLASS_MONITOR,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT,
        );
        if set == -1 || set == 0 {
            return Err(format!(
                "device enumeration failed (error {})",
                GetLastError()
            ));
        }

        let mut devices = Vec::new();
        for index in 0.. {
            let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(set, index, &mut info) == 0 {
                break;
            }
            let Some(name) = friendly_name_of(set, &info) else {
                continue;
            };
            let Some(instance_id) = instance_id_of(set, &info) else {
                continue;
            };
            let mut node = 0u32;
            let instance: Vec<u16> = instance_id
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut problem = 0u32;
            let mut status = 0u32;
            let located =
                CM_Locate_DevNodeW(&mut node, instance.as_ptr(), CM_LOCATE_DEVNODE_NORMAL)
                    == CR_SUCCESS;
            if located {
                CM_Get_DevNode_Status(&mut status, &mut problem, node, 0);
            }
            devices.push(Device {
                name,
                instance_id,
                problem: if located { problem } else { 0 },
                started: status & DN_STARTED != 0,
            });
        }

        SetupDiDestroyDeviceInfoList(set);
        Ok(devices)
    }
}

/// `DN_STARTED` from `cfgmgr32.h`, not exported by windows-sys.
const DN_STARTED: u32 = 0x0000_0008;

unsafe fn friendly_name_of(set: HDEVINFO, info: &SP_DEVINFO_DATA) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut property_type = 0u32;
    let ok = SetupDiGetDeviceRegistryPropertyW(
        set,
        info,
        SPDRP_FRIENDLYNAME,
        &mut property_type,
        buffer.as_mut_ptr() as *mut u8,
        std::mem::size_of_val(&buffer) as u32,
        ptr::null_mut(),
    );
    if ok == 0 {
        return None;
    }
    Some(utf16_to_string(&buffer))
}

unsafe fn instance_id_of(set: HDEVINFO, info: &SP_DEVINFO_DATA) -> Option<String> {
    let mut buffer = [0u16; 512];
    let ok = SetupDiGetDeviceInstanceIdW(
        set,
        info,
        buffer.as_mut_ptr(),
        buffer.len() as u32,
        ptr::null_mut(),
    );
    if ok == 0 {
        return None;
    }
    Some(utf16_to_string(&buffer))
}

fn utf16_to_string(buffer: &[u16]) -> String {
    let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_resolution_prefers_configured_then_default() {
        let available = ["Integrated Monitor".to_owned(), "DELL U2419H".to_owned()];
        // A device that is still attached is kept as the user typed it.
        assert_eq!(resolve_device("DELL U2419H", &available), "DELL U2419H");
        // The built in name wins over the first entry when the saved one is gone.
        assert_eq!(
            resolve_device("Unplugged", &available),
            "Integrated Monitor"
        );
        // Anything else is better than a name the picker cannot show.
        assert_eq!(
            resolve_device("Unplugged", &["DELL U2419H".to_owned()]),
            "DELL U2419H"
        );
        assert_eq!(resolve_device("Unplugged", &[]), DEFAULT_DEVICE);
    }
}
