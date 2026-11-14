//! Notification area icon and its context menu.
//!
//! The menu is rebuilt from scratch whenever the settings, the active
//! resolution or the monitor state change - `muda` handles the Win32 side.

use tray_icon::menu::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

use crate::config::{Settings, TRAY_TOOLTIP};
use crate::display::Mode;
use crate::monitor::MonitorState;

/// Menu id prefixes understood by `QuickResApp::handle_menu_event`.
pub const PRESET_PREFIX: &str = "preset:";
pub const MONITOR_ID: &str = "monitor";
pub const OPEN_ID: &str = "open";
pub const AUTOSTART_ID: &str = "autostart";
pub const QUIT_ID: &str = "quit";

/// Thin wrapper so the app can rebuild the menu in place.
pub struct Tray {
    icon: TrayIcon,
}

impl Tray {
    pub fn new(settings: &Settings, current: Option<Mode>, monitor: &MonitorState) -> Option<Self> {
        let icon = crate::assets::tray_icon()?;
        let menu = build_menu(settings, current, monitor);
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(TRAY_TOOLTIP)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        Some(Self { icon })
    }

    pub fn refresh(&self, settings: &Settings, current: Option<Mode>, monitor: &MonitorState) {
        let menu = build_menu(settings, current, monitor);
        self.icon.set_menu(Some(Box::new(menu)));
        let tooltip = match current {
            Some(mode) => format!("QuickRes - {}", mode.label()),
            None => TRAY_TOOLTIP.to_owned(),
        };
        let _ = self.icon.set_tooltip(Some(tooltip));
    }
}

fn build_menu(settings: &Settings, current: Option<Mode>, monitor: &MonitorState) -> Menu {
    let menu = Menu::new();

    let header = match current {
        Some(mode) => format!("QuickRes - {}", mode.label()),
        None => "QuickRes".to_owned(),
    };
    let _ = menu.append(&MenuItem::new(header, false, None));
    let _ = menu.append(&PredefinedMenuItem::separator());

    for preset in &settings.presets {
        let checked =
            current.is_some_and(|mode| mode.width == preset.width && mode.height == preset.height);
        let item = CheckMenuItem::with_id(
            MenuId::new(format!("{PRESET_PREFIX}{}", preset.id)),
            preset.menu_label(),
            true,
            checked,
            None,
        );
        let _ = menu.append(&item);
    }

    let _ = menu.append(&PredefinedMenuItem::separator());
    let (text, enabled) = monitor_entry(monitor, &settings.monitor_device);
    let _ = menu.append(&MenuItem::with_id(MONITOR_ID, text, enabled, None));

    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id(OPEN_ID, "Open QuickRes...", true, None));
    let _ = menu.append(&CheckMenuItem::with_id(
        AUTOSTART_ID,
        "Start with Windows",
        true,
        settings.start_with_windows,
        None,
    ));
    let _ = menu.append(&MenuItem::with_id(QUIT_ID, "Exit", true, None));

    menu
}

fn monitor_entry(state: &MonitorState, device: &str) -> (String, bool) {
    match state {
        MonitorState::Enabled => (format!("Disable {device}"), true),
        MonitorState::Disabled => (format!("Enable {device}"), true),
        MonitorState::Missing => (format!("{device} (not found)"), false),
        MonitorState::Multiple => (format!("{device} (multiple devices)"), false),
        MonitorState::Unavailable(reason) => (format!("{device} ({reason})"), false),
    }
}
