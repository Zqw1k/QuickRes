//! Application state and the actions shared by the window, the tray menu and
//! the global hotkeys.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

use crate::config::{Settings, MAX_PRESETS};
use crate::display::{self, Mode};
use crate::hotkey::Hotkeys;
use crate::monitor::{self, MonitorState};
use crate::tray::{self, Tray};
use crate::ui;
use crate::win;

/// How often the window re-checks the display mode and the monitor state.
/// Short enough that a change made elsewhere shows up right away.
const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// Upper bound for waiting on an elevated monitor change.
const MONITOR_WAIT: Duration = Duration::from_secs(20);

pub struct QuickResApp {
    pub settings: Settings,
    pub config_path: PathBuf,
    /// Modes supported by the primary display.
    pub modes: Vec<Mode>,
    pub current: Option<Mode>,
    /// Monitor devices the picker offers (friendly names).
    pub monitors: Vec<String>,
    /// `id -> registered successfully`
    pub hotkey_state: HashMap<u32, bool>,
    pub monitor: MonitorState,
    pub status: String,
    pub status_is_error: bool,
    /// Preset waiting for a second click on the delete button.
    pub pending_remove: Option<u32>,
    pub quitting: bool,
    pub tray_available: bool,
    /// `Some(n)` while the start-minimised hide is still pending.
    hide_after: Option<u8>,
    /// Set by the watcher thread when a second launch asks for the window.
    show_request: Arc<AtomicBool>,
    /// Egui context, kept so tray / hotkey handlers can wake the app.
    ctx: egui::Context,

    hotkeys: Hotkeys,
    tray: Option<Tray>,
    /// Held so the event stays alive for a later launch; never read.
    _show_signal: Option<win::ShowSignal>,
    save_requested: bool,
    hotkeys_requested: bool,
    tray_requested: bool,
    /// Set while an elevated monitor change is in flight: the state we expect
    /// and the moment we stop waiting for it.
    monitor_wait: Option<(MonitorState, Instant)>,
    next_monitor_check: Instant,
    next_mode_check: Instant,
    menu_rx: Receiver<MenuEvent>,
    hotkey_rx: Receiver<GlobalHotKeyEvent>,
    tray_rx: Receiver<TrayIconEvent>,
}

impl QuickResApp {
    /// Called from inside eframe's event loop, so Win32 hotkeys and the tray
    /// icon can be created on the thread that pumps messages.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut settings: Settings,
        config_path: PathBuf,
        start_hidden: bool,
        warnings: Vec<String>,
    ) -> Self {
        // Tray / hotkey events wake the app through egui, so it also keeps
        // running while the window is hidden.
        let (menu_tx, menu_rx) = channel();
        let (hotkey_tx, hotkey_rx) = channel();
        let (tray_tx, tray_rx) = channel();

        let ctx = cc.egui_ctx.clone();
        let wake = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = menu_tx.send(event);
            wake.request_repaint();
        }));
        let wake = ctx.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            let _ = hotkey_tx.send(event);
            wake.request_repaint();
        }));
        let wake = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = tray_tx.send(event);
            wake.request_repaint();
        }));

        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        apply_theme(&ctx, settings.dark_mode);

        let mut hotkeys = Hotkeys::new();
        let hotkey_state = hotkeys.apply(&settings.presets);
        let monitors = monitor::list_monitors();
        let resolved_device = monitor::resolve_device(&settings.monitor_device, &monitors);
        let device_changed = resolved_device != settings.monitor_device;
        settings.monitor_device = resolved_device;
        let monitor = monitor::query(&settings.monitor_device);
        let tray = Tray::new(&settings, display::current(), &monitor);
        let tray_available = tray.is_some();

        // A second launch has no window to poke, so it signals this event and
        // the watcher wakes the UI - that keeps winit's visibility state in
        // sync and the window repaints completely.
        let show_request = Arc::new(AtomicBool::new(false));
        let flag = show_request.clone();
        let wake = ctx.clone();
        let show_signal = win::ShowSignal::install(move || {
            flag.store(true, Ordering::SeqCst);
            wake.request_repaint();
        });

        let mut status = if tray_available {
            "Ready. Right-click the tray icon for quick switching.".to_owned()
        } else {
            "The notification area icon could not be created.".to_owned()
        };
        let mut status_is_error = !tray_available;
        if let Some(error) = win::take_helper_error() {
            status = format!("Last monitor change failed: {error}");
            status_is_error = true;
        } else if let Some(warning) = warnings.first() {
            status = warning.clone();
        }

        Self {
            settings,
            config_path,
            modes: display::list(),
            current: display::current(),
            monitors,
            hotkey_state,
            monitor,
            status,
            status_is_error,
            pending_remove: None,
            quitting: false,
            tray_available,
            hide_after: start_hidden.then_some(1),
            show_request,
            ctx,
            hotkeys,
            tray,
            _show_signal: show_signal,
            save_requested: device_changed,
            hotkeys_requested: false,
            tray_requested: false,
            monitor_wait: None,
            next_monitor_check: Instant::now() + POLL_INTERVAL,
            next_mode_check: Instant::now() + Duration::from_secs(5),
            menu_rx,
            hotkey_rx,
            tray_rx,
        }
    }

    // ---------------------------------------------------------------- actions

    /// Switch to a preset, from the UI, the tray menu or a hotkey.
    pub fn apply_preset(&mut self, id: u32) {
        let Some(preset) = self.settings.presets.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        match display::apply(preset.width, preset.height, preset.bits) {
            Ok(mode) => {
                self.current = Some(mode);
                self.modes = display::list();
                self.set_status(format!("Switched to {}.", preset.size_label()), false);
                self.tray_requested = true;
            }
            Err(reason) => self.set_status(reason, true),
        }
    }

    /// Enable / disable the PnP monitor. Always runs elevated.
    pub fn toggle_monitor(&mut self) {
        let Some(action) = self.monitor.action() else {
            return;
        };
        match monitor::relaunch_elevated(action, &self.settings.monitor_device) {
            Ok(()) => {
                let expected = if action == "enable" {
                    MonitorState::Enabled
                } else {
                    MonitorState::Disabled
                };
                self.set_status("Waiting for Windows to apply the monitor change...", false);
                self.monitor_wait = Some((expected, Instant::now() + MONITOR_WAIT));
                self.next_monitor_check = Instant::now();
                self.ctx.request_repaint();
            }
            Err(reason) => self.set_status(
                format!("{reason}. If the UAC prompt was cancelled, nothing changed."),
                true,
            ),
        }
    }

    /// Add a preset for the resolution the display is running right now.
    pub fn add_current_preset(&mut self) {
        let Some(current) = self.current else {
            self.set_status("The current resolution could not be detected.", true);
            return;
        };
        if self.settings.presets.len() >= MAX_PRESETS {
            self.set_status(
                format!("At most {MAX_PRESETS} presets are supported."),
                true,
            );
            return;
        }
        let id = self.settings.next_preset_id();
        self.settings.presets.push(crate::config::Preset {
            id,
            width: current.width,
            height: current.height,
            bits: current.bits,
            // Shortcuts start unset so the user can pick a free combination.
            modifier: "None".to_owned(),
            key: "None".to_owned(),
        });
        self.set_status("Preset added for the current resolution.", false);
        self.settings_changed();
    }

    pub fn remove_preset(&mut self, id: u32) {
        self.settings.presets.retain(|preset| preset.id != id);
        self.pending_remove = None;
        if self.settings.presets.is_empty() {
            self.settings.presets = crate::config::default_presets();
            self.set_status("No presets left, restored the default list.", false);
        } else {
            self.set_status("Preset removed.", false);
        }
        self.settings_changed();
    }

    pub fn reset_presets(&mut self) {
        self.settings.presets = crate::config::default_presets();
        self.pending_remove = None;
        self.set_status("Default presets restored.", false);
        self.settings_changed();
    }

    pub fn set_start_with_windows(&mut self, enabled: bool) {
        self.settings.start_with_windows = enabled;
        match crate::autostart::set_enabled(enabled) {
            Ok(()) => self.set_status(
                if enabled {
                    "QuickRes will start with Windows."
                } else {
                    "QuickRes will no longer start with Windows."
                },
                false,
            ),
            Err(reason) => {
                self.settings.start_with_windows = crate::autostart::is_enabled();
                self.set_status(reason, true);
            }
        }
        self.request_save();
        self.tray_requested = true;
    }

    pub fn set_dark_mode(&mut self, dark: bool) {
        self.settings.dark_mode = dark;
        apply_theme(&self.ctx, dark);
        self.request_save();
    }

    /// Settings that affect the hotkeys and the tray menu.
    pub fn settings_changed(&mut self) {
        self.save_requested = true;
        self.hotkeys_requested = true;
        self.tray_requested = true;
    }

    /// Settings that only affect the persisted file.
    pub fn request_save(&mut self) {
        self.save_requested = true;
    }

    pub fn refresh_modes(&mut self) {
        self.modes = display::list();
        self.current = display::current();
        self.next_mode_check = Instant::now() + Duration::from_secs(10);
    }

    pub fn refresh_monitor(&mut self) {
        self.monitors = monitor::list_monitors();
        self.settings.monitor_device =
            monitor::resolve_device(&self.settings.monitor_device, &self.monitors);
        self.monitor = monitor::query(&self.settings.monitor_device);
        self.next_monitor_check = Instant::now() + POLL_INTERVAL;
        self.tray_requested = true;
    }

    /// Choose one of the detected devices; only strings from the picker reach
    /// this, so the stored name always exists in the dropdown.
    pub fn select_monitor(&mut self, name: String) {
        if name == self.settings.monitor_device {
            return;
        }
        self.settings.monitor_device = name;
        self.monitor = monitor::query(&self.settings.monitor_device);
        self.set_status("Monitor device updated.", false);
        self.next_monitor_check = Instant::now() + POLL_INTERVAL;
        self.request_save();
        self.tray_requested = true;
    }

    pub fn hotkeys_available(&self) -> bool {
        self.hotkeys.available()
    }

    /// How long to wait before the next background tick. While an elevated
    /// monitor change is in flight the window looks again twice a second, so
    /// the state and the buttons catch up as soon as Windows reports it.
    fn repaint_interval(&self) -> Duration {
        if self.monitor_wait.is_some() {
            Duration::from_millis(500)
        } else {
            POLL_INTERVAL
        }
    }

    // ------------------------------------------------------------- framework

    pub fn set_status(&mut self, message: impl Into<String>, is_error: bool) {
        self.status = message.into();
        self.status_is_error = is_error;
    }

    pub fn hide_window(&mut self) {
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.ctx.request_repaint();
    }

    pub fn show_window(&mut self) {
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Visible(true));
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.ctx.request_repaint();
    }

    /// Handle pending menu / hotkey / tray input. Safe to call at any time.
    pub fn handle_events(&mut self) {
        while let Ok(event) = self.menu_rx.try_recv() {
            self.handle_menu_event(event.id.0.as_str());
        }
        while let Ok(event) = self.hotkey_rx.try_recv() {
            if event.state == HotKeyState::Pressed {
                if let Some(preset) = self.hotkeys.preset_for(event.id) {
                    self.apply_preset(preset);
                }
            }
        }
        while let Ok(event) = self.tray_rx.try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                self.show_window();
            }
        }
    }

    fn handle_menu_event(&mut self, id: &str) {
        if let Some(rest) = id.strip_prefix(tray::PRESET_PREFIX) {
            if let Ok(preset) = rest.parse::<u32>() {
                self.apply_preset(preset);
            }
            return;
        }
        match id {
            tray::MONITOR_ID => self.toggle_monitor(),
            tray::OPEN_ID => self.show_window(),
            tray::AUTOSTART_ID => {
                let enabled = !self.settings.start_with_windows;
                self.set_start_with_windows(enabled);
            }
            tray::QUIT_ID => self.quitting = true,
            _ => {}
        }
    }

    /// Periodic work: persistence, hotkey refresh, monitor state polling.
    pub fn tick(&mut self) {
        if self.save_requested {
            self.save_requested = false;
            if let Err(reason) = self.settings.save(&self.config_path) {
                self.set_status(reason, true);
            }
        }

        if self.hotkeys_requested {
            self.hotkeys_requested = false;
            self.hotkey_state = self.hotkeys.apply(&self.settings.presets);
            if !self.hotkeys.available() {
                self.set_status("Global hotkeys are not available on this system.", true);
            } else if self.hotkey_state.values().any(|ok| !ok) {
                self.set_status("Some shortcuts are already used by another program.", true);
            }
            self.tray_requested = true;
        }

        if let Some((expected, deadline)) = self.monitor_wait.clone() {
            let state = monitor::query(&self.settings.monitor_device);
            if state == expected {
                self.monitor_wait = None;
                self.monitor = state;
                let verb = if expected == MonitorState::Enabled {
                    "enabled"
                } else {
                    "disabled"
                };
                self.set_status(format!("Monitor {verb}."), false);
                self.modes = display::list();
                self.current = display::current();
                self.tray_requested = true;
            } else if Instant::now() >= deadline {
                self.monitor_wait = None;
                self.monitor = state;
                self.modes = display::list();
                self.current = display::current();
                match win::take_helper_error() {
                    Some(error) => self.set_status(format!("Monitor change failed: {error}"), true),
                    None => self.set_status(
                        "The monitor did not change. Was the UAC prompt cancelled?",
                        true,
                    ),
                }
                self.tray_requested = true;
            }
        }

        if Instant::now() >= self.next_monitor_check {
            self.next_monitor_check = Instant::now() + POLL_INTERVAL;
            let state = monitor::query(&self.settings.monitor_device);
            if state != self.monitor {
                self.monitor = state;
                // Enabling or disabling a panel changes the modes on offer.
                self.modes = display::list();
                self.current = display::current();
                self.tray_requested = true;
            }
        }

        if Instant::now() >= self.next_mode_check {
            self.next_mode_check = Instant::now() + POLL_INTERVAL;
            let current = display::current();
            if current != self.current {
                self.current = current;
                self.tray_requested = true;
            }
        }

        if self.tray_requested {
            self.tray_requested = false;
            if let Some(tray) = self.tray.as_ref() {
                tray.refresh(&self.settings, self.current, &self.monitor);
            }
        }
    }
}

/// Push the colour scheme into egui.
pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
}

impl eframe::App for QuickResApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ctx = ctx.clone();
        self.handle_events();
        if self.show_request.swap(false, Ordering::SeqCst) {
            self.show_window();
        }
        // Hiding on the very first frame is undone by the initial present, so
        // the start-minimised hide waits one more frame.
        match self.hide_after {
            Some(0) => {
                self.hide_after = None;
                self.hide_window();
            }
            Some(left) => {
                self.hide_after = Some(left - 1);
                ctx.request_repaint();
            }
            None => {}
        }
        self.tick();
        if self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Keep the logic ticking so the monitor / resolution state stays fresh
        // even when the window is hidden in the notification area.
        ctx.request_repaint_after(self.repaint_interval());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ctx = ctx.clone();

        if ctx.input(|input| input.viewport().close_requested()) && !self.quitting {
            // The close button hides the window, "Exit" in the tray quits.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_window();
        }

        ui::draw(self, ui);
        ctx.request_repaint_after(POLL_INTERVAL);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.settings.save(&self.config_path);
    }
}
