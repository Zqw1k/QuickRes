//! Display mode enumeration and switching (native Win32, no `nircmd` needed).

use std::ptr;

use windows_sys::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_TEST, CDS_UPDATEREGISTRY, DEVMODEW,
    DISP_CHANGE_BADDUALVIEW, DISP_CHANGE_BADFLAGS, DISP_CHANGE_BADMODE, DISP_CHANGE_BADPARAM,
    DISP_CHANGE_FAILED, DISP_CHANGE_NOTUPDATED, DISP_CHANGE_RESTART, DISP_CHANGE_SUCCESSFUL,
    DM_BITSPERPEL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS,
};

/// One resolution the current primary display can be set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub bits: u32,
    /// Refresh rate in Hz, `0` when the driver does not report one.
    pub hz: u32,
}

impl Mode {
    /// `"1920 x 1080 (60 Hz)"`
    pub fn label(&self) -> String {
        if self.hz > 0 {
            format!("{} x {} ({} Hz)", self.width, self.height, self.hz)
        } else {
            format!("{} x {}", self.width, self.height)
        }
    }
}

fn zeroed_devmode() -> DEVMODEW {
    let mut devmode: DEVMODEW = unsafe { std::mem::zeroed() };
    devmode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    devmode
}

/// The mode the display is currently running.
pub fn current() -> Option<Mode> {
    let mut devmode = zeroed_devmode();
    let ok = unsafe { EnumDisplaySettingsW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut devmode) };
    (ok != 0).then_some(Mode {
        width: devmode.dmPelsWidth,
        height: devmode.dmPelsHeight,
        bits: devmode.dmBitsPerPel,
        hz: devmode.dmDisplayFrequency,
    })
}

/// Every mode reported for the primary display, newest/biggest first and
/// de-duplicated by resolution + colour depth (highest refresh rate wins).
pub fn list() -> Vec<Mode> {
    let mut modes = Vec::new();
    for index in 0.. {
        let mut devmode = zeroed_devmode();
        let ok = unsafe { EnumDisplaySettingsW(ptr::null(), index, &mut devmode) };
        if ok == 0 {
            break;
        }
        let mode = Mode {
            width: devmode.dmPelsWidth,
            height: devmode.dmPelsHeight,
            bits: devmode.dmBitsPerPel,
            hz: devmode.dmDisplayFrequency,
        };
        match modes.iter_mut().find(|m: &&mut Mode| {
            m.width == mode.width && m.height == mode.height && m.bits == mode.bits
        }) {
            Some(existing) => {
                if mode.hz > existing.hz {
                    existing.hz = mode.hz;
                }
            }
            None => modes.push(mode),
        }
    }
    modes.sort_by(|a, b| {
        b.width
            .cmp(&a.width)
            .then(b.height.cmp(&a.height))
            .then(b.bits.cmp(&a.bits))
    });
    modes
}

/// Switch the primary display to `width` x `height`.
///
/// The exact `DEVMODE` reported by the driver is reused, preferring the
/// refresh rate the display currently runs at (falling back to the highest
/// one), and the change is stored in the registry so it survives a reboot.
pub fn apply(width: u32, height: u32, bits: u32) -> Result<Mode, String> {
    let current_hz = current().map_or(0, |mode| mode.hz);
    let mut best: Option<((bool, u32), DEVMODEW)> = None;
    for index in 0.. {
        let mut devmode = zeroed_devmode();
        if unsafe { EnumDisplaySettingsW(ptr::null(), index, &mut devmode) } == 0 {
            break;
        }
        let matches_size = devmode.dmPelsWidth == width && devmode.dmPelsHeight == height;
        let matches_bits = bits == 0 || devmode.dmBitsPerPel == bits;
        if !(matches_size && matches_bits) {
            continue;
        }
        let same_refresh = current_hz != 0 && devmode.dmDisplayFrequency == current_hz;
        let score = (same_refresh, devmode.dmDisplayFrequency);
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, devmode));
        }
    }

    let mut devmode = match best {
        Some((_, devmode)) => devmode,
        None => {
            // The exact mode is not advertised - try a minimal request and let
            // the driver reject it if it really is unsupported.
            let mut devmode = zeroed_devmode();
            devmode.dmPelsWidth = width;
            devmode.dmPelsHeight = height;
            devmode.dmBitsPerPel = if bits == 0 { 32 } else { bits };
            devmode
        }
    };
    devmode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL;
    if devmode.dmDisplayFrequency > 0 {
        devmode.dmFields |= DM_DISPLAYFREQUENCY;
    }

    let flags = CDS_UPDATEREGISTRY | CDS_TEST;
    let test = unsafe {
        ChangeDisplaySettingsExW(ptr::null(), &devmode, ptr::null_mut(), flags, ptr::null())
    };
    if test != DISP_CHANGE_SUCCESSFUL {
        return Err(change_error(width, height, test));
    }

    let result = unsafe {
        ChangeDisplaySettingsExW(
            ptr::null(),
            &devmode,
            ptr::null_mut(),
            CDS_UPDATEREGISTRY,
            ptr::null(),
        )
    };
    if result != DISP_CHANGE_SUCCESSFUL {
        return Err(change_error(width, height, result));
    }

    Ok(Mode {
        width: devmode.dmPelsWidth,
        height: devmode.dmPelsHeight,
        bits: devmode.dmBitsPerPel,
        hz: devmode.dmDisplayFrequency,
    })
}

fn change_error(width: u32, height: u32, code: i32) -> String {
    let reason = match code {
        DISP_CHANGE_BADMODE => "the display does not support it",
        DISP_CHANGE_BADFLAGS => "invalid flags",
        DISP_CHANGE_BADPARAM => "invalid parameters",
        DISP_CHANGE_BADDUALVIEW => "not supported in a multi-monitor clone setup",
        DISP_CHANGE_NOTUPDATED => "the registry could not be updated",
        DISP_CHANGE_RESTART => "a reboot is required",
        DISP_CHANGE_FAILED => "the driver rejected the mode",
        _ => "unknown display error",
    };
    format!("Could not switch to {width} x {height}: {reason}.")
}
