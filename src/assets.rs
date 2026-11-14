//! Embedded icon, decoded once for the window and the tray.

use std::sync::{Arc, OnceLock};

const ICO: &[u8] = include_bytes!("../assets/icon.ico");

/// RGBA bytes of the icon, scaled to `size` x `size`.
fn rgba(size: u32) -> Option<(Vec<u8>, u32, u32)> {
    static CACHE: OnceLock<Vec<u8>> = OnceLock::new();
    if size == 32 {
        if let Some(bytes) = CACHE.get() {
            return Some((bytes.clone(), size, size));
        }
    }
    let image = image::load_from_memory_with_format(ICO, image::ImageFormat::Ico).ok()?;
    let image = image
        .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let bytes = image.into_raw();
    if size == 32 {
        let _ = CACHE.set(bytes.clone());
    }
    Some((bytes, size, size))
}

/// Icon for the window title bar / taskbar.
pub fn window_icon() -> Arc<egui::IconData> {
    match rgba(64) {
        Some((rgba, width, height)) => Arc::new(egui::IconData {
            rgba,
            width,
            height,
        }),
        None => Arc::new(egui::IconData::default()),
    }
}

/// Icon for the notification area (Windows prefers small icons).
pub fn tray_icon() -> Option<tray_icon::Icon> {
    let (rgba, width, height) = rgba(32)?;
    tray_icon::Icon::from_rgba(rgba, width, height).ok()
}
