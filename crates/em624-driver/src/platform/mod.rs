pub use anyhow::Result;
use std::path::Path;
pub use std::sync::mpsc::Receiver;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceStatus {
    Connected { info: String, vid: u16, pid: u16 },
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OsMouseSettings {
    pub pointer_speed: u32,      // 1..=20 (Windows scale, 10 is default 1:1)
    pub enhance_precision: bool, // Acceleration toggle
    pub double_click_speed: u32, // Double-click threshold in ms (default ~500ms)
    pub rolling_speed: u32,      // Lines per wheel notch (default 3)
    pub scroll_one_screen: bool, // Scroll one full page per notch
}

impl Default for OsMouseSettings {
    fn default() -> Self {
        Self {
            pointer_speed: 10,
            enhance_precision: true,
            double_click_speed: 500,
            rolling_speed: 3,
            scroll_one_screen: false,
        }
    }
}

pub fn simple_time_hms() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!(
        "{:02}:{:02}:{:02}",
        (now / 3600) % 24,
        (now / 60) % 60,
        now % 60
    )
}

pub fn get_os_mouse_settings() -> OsMouseSettings {
    #[cfg(target_os = "windows")]
    return windows::get_os_mouse_settings();
    #[cfg(target_os = "linux")]
    return linux::get_os_mouse_settings();
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    return fallback::get_os_mouse_settings();
}

pub fn apply_os_mouse_settings(settings: &OsMouseSettings) -> Result<()> {
    #[cfg(target_os = "windows")]
    return windows::apply_os_mouse_settings(settings);
    #[cfg(target_os = "linux")]
    return linux::apply_os_mouse_settings(settings);
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    return fallback::apply_os_mouse_settings(settings);
}

pub fn os_mouse_backend_status() -> &'static str {
    #[cfg(target_os = "windows")]
    return windows::os_mouse_backend_status();
    #[cfg(target_os = "linux")]
    return linux::os_mouse_backend_status();
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    return fallback::os_mouse_backend_status();
}

pub fn apply_window_sizing_restriction(
    free_resize: bool,
    min_w: u32,
    min_h: u32,
    scale_factor: f32,
) -> Result<()> {
    #[cfg(target_os = "windows")]
    return windows::apply_window_sizing_restriction(free_resize, min_w, min_h, scale_factor);
    #[cfg(target_os = "linux")]
    return linux::apply_window_sizing_restriction(free_resize, min_w, min_h, scale_factor);
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    return fallback::apply_window_sizing_restriction(free_resize, min_w, min_h, scale_factor);
}

pub fn set_native_window_size(client_w: u32, client_h: u32, scale_factor: f32) -> Result<()> {
    #[cfg(target_os = "windows")]
    return windows::set_native_window_size(client_w, client_h, scale_factor);
    #[cfg(target_os = "linux")]
    return linux::set_native_window_size(client_w, client_h, scale_factor);
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    return fallback::set_native_window_size(client_w, client_h, scale_factor);
}

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod fallback;
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub use fallback::*;

pub fn resolve_cli_executable() -> std::path::PathBuf {
    let bin_name = if cfg!(windows) {
        "em624-cli.exe"
    } else {
        "em624-cli"
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(bin_name);
            if sibling.is_file() {
                return sibling;
            }
        }
    }
    std::path::PathBuf::from(bin_name)
}

pub fn spawn_debug_terminal(log_path: Option<&Path>) {
    #[cfg(target_os = "windows")]
    windows::spawn_debug_terminal(log_path);
    #[cfg(target_os = "linux")]
    linux::spawn_debug_terminal(log_path);
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    fallback::spawn_debug_terminal(log_path);
}

pub fn ensure_console_allocated() {
    #[cfg(target_os = "windows")]
    windows::ensure_console_allocated();
    #[cfg(target_os = "linux")]
    linux::ensure_console_allocated();
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    fallback::ensure_console_allocated();
}

pub fn open_folder_in_file_manager(path: &Path) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        anyhow::bail!("Unsupported platform for opening file manager");
    }
}
