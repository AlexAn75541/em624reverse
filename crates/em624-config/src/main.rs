#![cfg_attr(not(test), windows_subsystem = "windows")]

pub mod font_service;
mod gui;
pub mod i18n;

use anyhow::Result;

fn main() -> Result<()> {
    #[cfg(target_os = "linux")]
    if std::path::Path::new("/mnt/wslg").exists()
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none()
    {
        // WSLg Weston RDP backend segfaults on hardware Wayland EGL dma-buf;
        // falling back to XWayland avoids crashing the compositor.
        std::env::remove_var("WAYLAND_DISPLAY");
    }

    let icon_data = image::load_from_memory(include_bytes!("../../../assets/em624.ico"))
        .ok()
        .map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            std::sync::Arc::new(eframe::egui::IconData {
                rgba: rgba.into_raw(),
                width: w,
                height: h,
            })
        });

    let app_cfg = gui::AppConfig::load();
    let min_size = if app_cfg.free_window_resize {
        [280.0, 200.0]
    } else {
        [700.0, 500.0]
    };

    let window_title = format!(
        "E-DRA EM624 Gaming Mouse Configurator v{}",
        env!("CARGO_PKG_VERSION")
    );
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([880.0, 640.0])
        .with_min_inner_size(min_size)
        .with_title(&window_title);

    if let Some(ic) = icon_data {
        viewport = viewport.with_icon(ic);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };
    eframe::run_native(
        "E-DRA EM624 Gaming Mouse Configurator",
        native_options,
        Box::new(|cc| Ok(Box::new(gui::Em624App::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("GUI error: {e}"))?;

    Ok(())
}
