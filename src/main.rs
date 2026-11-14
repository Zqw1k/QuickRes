//! QuickRes - a small Windows tray utility that switches the display
//! resolution with configurable global hotkeys.
//!
//! The binary has three modes:
//! * normal: the tray app with its settings window,
//! * `--minimized`: same, but start in the notification area,
//! * `--set-monitor enable|disable`: hidden, elevated helper used to toggle a
//!   Plug and Play monitor (the GUI relaunches itself with `runas`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod autostart;
mod config;
mod display;
mod hotkey;
mod monitor;
mod tray;
mod ui;
mod win;

use std::process::ExitCode;

use eframe::egui;

const HELP: &str = "\
QuickRes - switch the display resolution with global hotkeys

USAGE:
    quickres.exe [--minimized]
    quickres.exe --set-monitor <enable|disable> [--device <name>]

OPTIONS:
    --minimized        Start hidden in the notification area
    --set-monitor      Internal: toggle a Plug and Play monitor (needs admin)
    --device <name>    Friendly name of the monitor, default \"Integrated Monitor\"
    -h, --help         Show this help
    -V, --version      Show the version

Settings live in %APPDATA%\\QuickRes\\settings.json.
The tray icon offers the same resolutions plus \"Open QuickRes\" and \"Exit\".";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    win::init_process();

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        report(&format!("QuickRes {}", env!("CARGO_PKG_VERSION")));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        report(HELP);
        return ExitCode::SUCCESS;
    }

    // Elevated helper: change one device, then exit without a window.
    if let Some(code) = monitor::run_helper(&args) {
        return ExitCode::from(code.clamp(0, 255) as u8);
    }

    // Tray apps are singletons: a second launch just shows the window.
    let Some(_single_instance) = win::SingleInstance::acquire("Local\\QuickResTray") else {
        if !win::signal_running_instance() {
            // Running build without the event (or a stale instance).
            win::focus_existing_window();
        }
        return ExitCode::SUCCESS;
    };

    let config_path = config::settings_path();
    let (mut settings, warnings) = config::Settings::load(&config_path);
    // The registry is the source of truth for auto start.
    settings.start_with_windows = autostart::is_enabled();

    let start_hidden = args.iter().any(|arg| arg == "--minimized") || settings.start_minimized;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(win::WINDOW_TITLE)
            .with_app_id("QuickRes")
            .with_inner_size([780.0, 640.0])
            .with_min_inner_size([640.0, 470.0])
            .with_icon(assets::window_icon())
            // Creating the window hidden is more reliable than hiding it on the
            // first frame, where it can be shown again by the initial present.
            .with_visible(!start_hidden),
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        "QuickRes",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::QuickResApp::new(
                cc,
                settings,
                config_path,
                start_hidden,
                warnings,
            )))
        }),
    );

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            win::error_box(
                win::WINDOW_TITLE,
                &format!("QuickRes could not start:\n\n{error}"),
            );
            ExitCode::FAILURE
        }
    }
}

/// Console output in debug builds, a message box in the release GUI binary.
fn report(message: &str) {
    if cfg!(debug_assertions) {
        println!("{message}");
    } else {
        win::message_box(win::WINDOW_TITLE, message);
    }
}
