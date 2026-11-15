//! The egui window: preset table, monitor switch and startup options.

use eframe::egui::{self, Color32, RichText};

use crate::app::QuickResApp;
use crate::config::{key_names, modifier_names, Preset};
use crate::display::Mode;
use crate::monitor::MonitorState;

const COLOR_OK: Color32 = Color32::from_rgb(0x4c, 0xaf, 0x50);
const COLOR_WARN: Color32 = Color32::from_rgb(0xff, 0xa7, 0x26);
const COLOR_ERROR: Color32 = Color32::from_rgb(0xe5, 0x57, 0x53);
/// Helper text and table cells: a little larger than egui's "small" style
/// (10.0), so descriptions stay readable without competing with the body text.
const TEXT_HELPER: f32 = 12.5;

pub fn draw(app: &mut QuickResApp, ui: &mut egui::Ui) {
    egui::Panel::top("header").show(ui, |ui| header(app, ui));
    egui::Panel::bottom("status").show(ui, |ui| status_bar(app, ui));
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                presets_section(app, ui);
                ui.add_space(12.0);
                monitor_section(app, ui);
                ui.add_space(12.0);
                startup_section(app, ui);
            });
    });
}

fn header(app: &mut QuickResApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.heading("QuickRes");
        ui.label(
            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                .weak()
                .small(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Hide to tray").clicked() {
                app.hide_window();
            }
            if ui.button("Exit").clicked() {
                app.quitting = true;
            }
        });
    });

    let current = match app.current {
        Some(mode) => format!("Current display: {}", mode.label()),
        None => "Current display: unknown".to_owned(),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(current).strong());
        if ui.small_button("Refresh").clicked() {
            app.refresh_modes();
        }
    });
    ui.add_space(6.0);
}

fn presets_section(app: &mut QuickResApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Resolutions").strong().size(15.0));
    ui.label(
        RichText::new("Pick a resolution for each preset and give it a global shortcut.")
            .weak()
            .size(TEXT_HELPER),
    );
    ui.add_space(6.0);

    let modes = app.modes.clone();
    let mut dirty = false;
    let mut apply: Option<u32> = None;
    let mut remove: Option<u32> = None;
    let mut ask_remove: Option<u32> = None;

    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            egui::Grid::new("preset-grid")
                .num_columns(6)
                .spacing([10.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    for header in ["Resolution", "Modifier", "Key", "Status", "", ""] {
                        ui.label(RichText::new(header).weak().size(TEXT_HELPER));
                    }
                    ui.end_row();

                    let hotkey_state = &app.hotkey_state;
                    let pending_remove = app.pending_remove;
                    for preset in &mut app.settings.presets {
                        if mode_field(ui, preset, &modes) {
                            dirty = true;
                        }
                        if combo(
                            ui,
                            ("modifier", preset.id),
                            &mut preset.modifier,
                            modifier_names(),
                            110.0,
                        ) {
                            dirty = true;
                        }
                        if combo(ui, ("key", preset.id), &mut preset.key, key_names(), 80.0) {
                            dirty = true;
                        }

                        status_cell(ui, preset, hotkey_state.get(&preset.id).copied());

                        if ui
                            .button("Apply")
                            .on_hover_text("Switch the display to this resolution now")
                            .clicked()
                        {
                            apply = Some(preset.id);
                        }

                        if pending_remove == Some(preset.id) {
                            if ui
                                .button(RichText::new("Confirm").color(COLOR_ERROR))
                                .on_hover_text("Click again to delete this preset")
                                .clicked()
                            {
                                remove = Some(preset.id);
                            }
                        } else if ui
                            .button("Delete")
                            .on_hover_text("Remove this preset")
                            .clicked()
                        {
                            ask_remove = Some(preset.id);
                        }
                        ui.end_row();
                    }
                });
        });

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("+ Add current resolution")
            .on_hover_text("Create a preset for the resolution in use right now")
            .clicked()
        {
            app.add_current_preset();
        }
        if ui.button("Restore defaults").clicked() {
            app.reset_presets();
        }
        let conflicts = app.settings.duplicate_shortcuts();
        if !conflicts.is_empty() {
            ui.label(
                RichText::new(conflicts.join(" - "))
                    .color(COLOR_WARN)
                    .size(TEXT_HELPER),
            );
        }
    });

    if dirty {
        app.settings_changed();
    }
    if let Some(id) = apply {
        app.pending_remove = None;
        app.apply_preset(id);
    }
    if let Some(id) = ask_remove {
        app.pending_remove = Some(id);
    }
    if let Some(id) = remove {
        app.remove_preset(id);
    }
}

/// Resolution picker; returns `true` when the preset changed.
fn mode_field(ui: &mut egui::Ui, preset: &mut Preset, modes: &[Mode]) -> bool {
    let mut candidates: Vec<(u32, u32, u32)> = Vec::new();
    for mode in modes {
        let entry = (mode.width, mode.height, mode.bits);
        if !candidates
            .iter()
            .any(|(w, h, _)| *w == entry.0 && *h == entry.1)
        {
            candidates.push(entry);
        }
    }
    let selected_entry = (preset.width, preset.height, preset.bits);
    if !candidates
        .iter()
        .any(|(w, h, _)| *w == selected_entry.0 && *h == selected_entry.1)
    {
        candidates.insert(0, selected_entry);
    }
    let mut selected = candidates
        .iter()
        .position(|(w, h, _)| *w == preset.width && *h == preset.height)
        .unwrap_or(0);

    let mut changed = false;
    egui::ComboBox::from_id_salt(("mode", preset.id))
        .selected_text(format!("{} x {}", preset.width, preset.height))
        .width(140.0)
        .show_ui(ui, |ui| {
            for (index, (width, height, _)) in candidates.iter().enumerate() {
                if ui
                    .selectable_value(&mut selected, index, format!("{width} x {height}"))
                    .changed()
                {
                    changed = true;
                }
            }
        });

    if changed {
        if let Some((width, height, bits)) = candidates.get(selected).copied() {
            preset.width = width;
            preset.height = height;
            preset.bits = bits;
        }
    }
    changed
}

/// Generic dropdown over a fixed list of strings.
fn combo(
    ui: &mut egui::Ui,
    salt: (&str, u32),
    value: &mut String,
    options: &'static [&'static str],
    width: f32,
) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(value.as_str())
        .width(width)
        .show_ui(ui, |ui| {
            for option in options {
                if ui
                    .selectable_value(value, (*option).to_owned(), *option)
                    .changed()
                {
                    changed = true;
                }
            }
        });
    changed
}

fn status_cell(ui: &mut egui::Ui, preset: &Preset, registered: Option<bool>) {
    if !preset.has_hotkey() {
        ui.label(RichText::new("no shortcut").weak().size(TEXT_HELPER));
        return;
    }
    match registered {
        Some(true) => {
            ui.label(
                RichText::new(preset.shortcut_label())
                    .color(COLOR_OK)
                    .size(TEXT_HELPER),
            );
        }
        Some(false) => {
            ui.label(RichText::new("in use").color(COLOR_WARN).size(TEXT_HELPER))
                .on_hover_text("Windows refused this shortcut - another program owns it.");
        }
        None => {
            ui.label(
                RichText::new(preset.shortcut_label())
                    .weak()
                    .size(TEXT_HELPER),
            );
        }
    }
}

fn monitor_section(app: &mut QuickResApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Monitor device").strong().size(15.0));
    ui.label(
        RichText::new(
            "Enable or disable a Plug and Play monitor, for example an internal panel. \
             Windows asks for administrator rights (UAC) before it changes anything.",
        )
        .weak()
        .size(TEXT_HELPER),
    );
    ui.add_space(6.0);

    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Device");
                let mut selected = app.settings.monitor_device.clone();
                egui::ComboBox::from_id_salt("monitor-device")
                    .selected_text(selected.clone())
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        if app.monitors.is_empty() {
                            ui.label(
                                RichText::new("no devices detected")
                                    .weak()
                                    .size(TEXT_HELPER),
                            );
                        }
                        for name in &app.monitors {
                            ui.selectable_value(&mut selected, name.clone(), name);
                        }
                    });
                if selected != app.settings.monitor_device {
                    app.select_monitor(selected);
                }
                if ui
                    .button("Refresh")
                    .on_hover_text("Look for monitor devices again")
                    .clicked()
                {
                    app.refresh_monitor();
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (text, color) = match &app.monitor {
                    MonitorState::Enabled => ("Enabled".to_owned(), COLOR_OK),
                    MonitorState::Disabled => ("Disabled".to_owned(), COLOR_WARN),
                    state => (state.label(), COLOR_ERROR),
                };
                ui.label(RichText::new("State:").strong());
                ui.label(RichText::new(text).color(color));

                if let Some(action) = app.monitor.action() {
                    let label = if action == "enable" {
                        "Enable monitor"
                    } else {
                        "Disable monitor"
                    };
                    if ui.button(label).clicked() {
                        app.toggle_monitor();
                    }
                }
            });
        });
    ui.add_space(4.0);
}

fn startup_section(app: &mut QuickResApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Startup and appearance").strong().size(15.0));
    ui.add_space(6.0);

    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            let mut start_with_windows = app.settings.start_with_windows;
            if ui
                .checkbox(&mut start_with_windows, "Start with Windows")
                .changed()
            {
                app.set_start_with_windows(start_with_windows);
            }

            let mut start_minimized = app.settings.start_minimized;
            if ui
                .checkbox(
                    &mut start_minimized,
                    "Start minimized in the notification area",
                )
                .changed()
            {
                app.settings.start_minimized = start_minimized;
                app.request_save();
            }

            let mut dark = app.settings.dark_mode;
            if ui.checkbox(&mut dark, "Dark theme").changed() {
                app.set_dark_mode(dark);
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Settings file:").weak().size(TEXT_HELPER));
                ui.label(
                    RichText::new(app.config_path.display().to_string())
                        .monospace()
                        .size(TEXT_HELPER),
                );
                if ui
                    .small_button("Open folder")
                    .on_hover_text("Show the settings file in Explorer")
                    .clicked()
                {
                    let config_path = app.config_path.clone();
                    if let Err(error) = crate::win::reveal_in_explorer(&config_path) {
                        app.set_status(error, true);
                    }
                }
            });
        });
}

fn status_bar(app: &mut QuickResApp, ui: &mut egui::Ui) {
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        let color = if app.status_is_error {
            COLOR_ERROR
        } else {
            ui.visuals().weak_text_color()
        };
        ui.label(RichText::new(&app.status).color(color).size(TEXT_HELPER));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !app.tray_available {
                ui.label(
                    RichText::new("tray icon unavailable")
                        .color(COLOR_ERROR)
                        .size(TEXT_HELPER),
                );
            } else if !app.hotkeys_available() {
                ui.label(
                    RichText::new("hotkeys unavailable")
                        .color(COLOR_ERROR)
                        .size(TEXT_HELPER),
                );
            }
        });
    });
    ui.add_space(3.0);
}
