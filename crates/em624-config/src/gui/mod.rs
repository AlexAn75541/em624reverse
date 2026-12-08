pub mod advanced_tab;
pub mod buttons_tab;
pub mod config;
pub mod io_worker;
pub mod led_tab;
pub mod macro_tab;
pub mod mode_controller;
pub mod rebind_modal;
pub mod settings_tab;
pub mod status_bar;

pub use config::{
    configure_fonts, format_time_date_log, icon_label, icon_label_colored, icon_label_sized,
    sanitize_font_filename, trim_working_set, AppConfig, Icon, Tab, ThemeMode, ThemePalette,
};

use crate::i18n::{tr, Strings};
use eframe::egui::{self, Color32, Vec2};
use em624_driver::macro_engine::{MacroAction, MacroBank, MacroEntry, MouseButton};
use em624_driver::profile::MouseProfile;
use std::fs;
use std::path::PathBuf;

pub struct Em624App {
    config: AppConfig,
    profile: MouseProfile,
    active_tab: Tab,
    status_message: String,
    device_connected: bool,
    connected_info: String,
    file_path: Option<PathBuf>,
    hovered_button: Option<usize>,       // 1..=7
    selected_slot: usize,                // 1..=9
    editing_slot: Option<(usize, bool)>, // (slot 1..9, is_gaming)
    mouse_texture: Option<egui::TextureHandle>,
    mouse_led_off_texture: Option<egui::TextureHandle>,
    mouse_logo_mask_texture: Option<egui::TextureHandle>,
    // Rebind wizard modal state
    rebind_category: usize,
    rebind_subtab: usize,
    rebind_key_code: u8,
    rebind_modifiers: u8,
    rebind_candidate: Option<[u8; 4]>,
    rebind_sync_both_modes: bool,
    // Advanced & Fire Key settings
    fire_mode: usize,
    fire_repeat: u32,
    fire_interval: u32,
    fire_continuous: bool,
    pointer_speed: u32,
    pointer_precision: bool,
    double_click_speed: u32,
    rolling_speed: u32,
    scroll_one_screen: bool,
    // Macro state with full MacroBank
    macro_bank: MacroBank,
    selected_macro: Option<usize>,
    macro_key_select: u8,
    macro_mouse_select: MouseButton,
    trimmed: bool,
    frame_count: u64,
    last_trim_instant: std::time::Instant,
    device_rx: std::sync::mpsc::Receiver<em624_driver::platform::DeviceStatus>,
    custom_dir_input: String,
    custom_dir_error: Option<String>,
    // Macro timing & loop options
    macro_timing_mode: usize,
    macro_custom_delay_ms: u16,
    macro_loop_mode: usize,
    macro_repeat_count: u32,
    // Font settings & cloud fetch
    font_input_name: String,
    font_check_state: crate::font_service::FontCheckState,
    font_check_rx:
        Option<std::sync::mpsc::Receiver<Result<crate::font_service::VerifiedFont, String>>>,
    pub io_rx: Option<std::sync::mpsc::Receiver<io_worker::IoProgressMsg>>,
    pub io_progress: Option<f32>,
    pub pending_led_sync: Option<(std::time::Instant, String)>,
    top_nav_width: f32,
    top_status_width: f32,
    window_hook_synced: bool,
}

impl Drop for Em624App {
    fn drop(&mut self) {
        let logs_dir = self.config.logs_dir();
        let active_log = logs_dir.join("debug.log");
        if active_log.exists() {
            self.log_debug("[SESSION_END] Closing session and archiving debug log.");
            let archive_name = format_time_date_log();
            let _ = fs::rename(&active_log, logs_dir.join(archive_name));
        }
    }
}

impl Default for Em624App {
    fn default() -> Self {
        let config = AppConfig::load();

        let mut initial_profile = None;
        let mut initial_path = None;
        if let Some(ref last_path_str) = config.last_profile {
            let last_path = PathBuf::from(last_path_str);
            if last_path.exists() {
                if let Ok(mut p) = MouseProfile::load_file(&last_path) {
                    p.refresh_stages();
                    initial_profile = Some(p);
                    initial_path = Some(last_path);
                }
            }
        }

        let profile = initial_profile.unwrap_or_else(|| {
            let baseline = include_bytes!("../../../../exampleProfiles/DailyUse.bin");
            MouseProfile::from_bytes(baseline).unwrap()
        });
        let file_path = initial_path;

        let logs_dir = config.logs_dir();
        let _ = fs::create_dir_all(&logs_dir);
        let active_log = logs_dir.join("debug.log");

        if active_log.exists() {
            let archive_name = format_time_date_log();
            let _ = fs::rename(&active_log, logs_dir.join(archive_name));
        }
        em624_driver::debug_log::init(Some(active_log), config.debug_mode, false);

        let cached_macro_path = config.cache_dir().join("macros.bin");
        let macro_bank = if cached_macro_path.exists() {
            MacroBank::load_file(&cached_macro_path).unwrap_or_else(|_| default_macro_bank())
        } else {
            default_macro_bank()
        };

        let (_tx, device_rx) = std::sync::mpsc::channel();
        let custom_dir_input = config.custom_data_dir.clone().unwrap_or_default();
        let custom_font_name = config.custom_font_name.clone();

        let os_settings = em624_driver::platform::get_os_mouse_settings();
        let pointer_speed = match os_settings.pointer_speed {
            1..=2 => 1,
            3..=4 => 2,
            5..=6 => 3,
            7..=8 => 4,
            9 => 5,
            10 => 6,
            11..=12 => 7,
            13..=14 => 8,
            15..=16 => 9,
            17..=18 => 10,
            _ => 11,
        };
        let double_click_speed =
            (11 - ((os_settings.double_click_speed.clamp(200, 900) - 200) * 10 / 700)).clamp(1, 11);
        let rolling_speed = os_settings.rolling_speed.clamp(1, 11);
        let scroll_one_screen = os_settings.scroll_one_screen;
        let pointer_precision = os_settings.enhance_precision;

        let init_lang = config.language;
        let mut app = Self {
            config,
            profile,
            active_tab: Tab::GameMode,
            status_message: tr(
                init_lang,
                "Ready. Connect your mouse or load a profile.",
                "Sẵn sàng. Kết nối chuột hoặc mở một hồ sơ.",
            )
            .to_string(),
            device_connected: false,
            connected_info: tr(init_lang, "No device connected", "Chưa kết nối thiết bị")
                .to_string(),
            file_path,
            hovered_button: None,
            selected_slot: 1,
            editing_slot: None,
            mouse_texture: None,
            mouse_led_off_texture: None,
            mouse_logo_mask_texture: None,
            rebind_category: 0,
            rebind_subtab: 0,
            rebind_key_code: 0x04,
            rebind_modifiers: 0,
            rebind_candidate: None,
            rebind_sync_both_modes: false,
            fire_mode: 0,
            fire_repeat: 3,
            fire_interval: 30,
            fire_continuous: false,
            pointer_speed,
            pointer_precision,
            double_click_speed,
            rolling_speed,
            scroll_one_screen,
            selected_macro: if macro_bank.macros.is_empty() {
                None
            } else {
                Some(0)
            },
            macro_bank,
            macro_key_select: 0x2c,
            macro_mouse_select: MouseButton::Left,
            trimmed: false,
            frame_count: 0,
            last_trim_instant: std::time::Instant::now(),
            device_rx,
            custom_dir_input,
            custom_dir_error: None,
            macro_timing_mode: 0,
            macro_custom_delay_ms: 50,
            macro_loop_mode: 0,
            macro_repeat_count: 1,
            font_input_name: custom_font_name.unwrap_or_else(|| "Inter".to_string()),
            font_check_state: crate::font_service::FontCheckState::Idle,
            font_check_rx: None,
            io_rx: None,
            io_progress: None,
            pending_led_sync: None,
            top_nav_width: 860.0,
            top_status_width: 310.0,
            window_hook_synced: false,
        };

        app.sync_from_profile();
        app.log_debug("[STARTUP] E-DRA EM624 Configurator GUI session started.");
        app
    }
}

fn default_macro_bank() -> MacroBank {
    let mut macro_bank = MacroBank::default();
    let mut m1 = MacroEntry::new("Burst Fire");
    m1.actions.push(MacroAction::MouseDown(MouseButton::Left));
    m1.actions.push(MacroAction::Delay(30));
    m1.actions.push(MacroAction::MouseUp(MouseButton::Left));
    m1.actions.push(MacroAction::Delay(40));
    m1.actions.push(MacroAction::MouseDown(MouseButton::Left));
    m1.actions.push(MacroAction::Delay(30));
    m1.actions.push(MacroAction::MouseUp(MouseButton::Left));

    let mut m2 = MacroEntry::new("Quick Scope");
    m2.actions.push(MacroAction::MouseDown(MouseButton::Right));
    m2.actions.push(MacroAction::Delay(150));
    m2.actions.push(MacroAction::MouseDown(MouseButton::Left));
    m2.actions.push(MacroAction::Delay(30));
    m2.actions.push(MacroAction::MouseUp(MouseButton::Left));
    m2.actions.push(MacroAction::MouseUp(MouseButton::Right));

    let mut m3 = MacroEntry::new("Double Jump");
    m3.actions.push(MacroAction::KeyDown(0x2c));
    m3.actions.push(MacroAction::Delay(30));
    m3.actions.push(MacroAction::KeyUp(0x2c));
    m3.actions.push(MacroAction::Delay(60));
    m3.actions.push(MacroAction::KeyDown(0x2c));
    m3.actions.push(MacroAction::Delay(30));
    m3.actions.push(MacroAction::KeyUp(0x2c));

    macro_bank.macros.push(m1);
    macro_bank.macros.push(m2);
    macro_bank.macros.push(m3);
    macro_bank
}

impl Em624App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();

        if let Some(ref font_name) = app.config.custom_font_name {
            use std::io::Read as _;
            const MAX_FONT_FILE_BYTES: usize = 15 * 1024 * 1024;
            let font_path = app
                .config
                .fonts_dir()
                .join(format!("{}.ttf", sanitize_font_filename(font_name)));
            let loaded_font = fs::File::open(&font_path).ok().and_then(|file| {
                let mut bytes = Vec::new();
                file.take((MAX_FONT_FILE_BYTES + 1) as u64)
                    .read_to_end(&mut bytes)
                    .ok()?;
                if bytes.len() > MAX_FONT_FILE_BYTES {
                    em624_driver::debug_log::log(
                        "SEC_FONT",
                        &format!(
                            "rejected oversized cached font {} (> {MAX_FONT_FILE_BYTES} bytes)",
                            font_path.display()
                        ),
                    );
                    return None;
                }
                if let Err(err) = crate::font_service::validate_font_data(&bytes) {
                    em624_driver::debug_log::log(
                        "SEC_FONT",
                        &format!(
                            "rejected invalid cached font {}: {err}",
                            font_path.display()
                        ),
                    );
                    return None;
                }
                Some(bytes)
            });
            if let Some(bytes) = loaded_font {
                configure_fonts(&cc.egui_ctx, Some((font_name, &bytes)));
            } else {
                configure_fonts(&cc.egui_ctx, None);
            }
        } else {
            configure_fonts(&cc.egui_ctx, None);
        }

        if app.config.free_window_resize {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                    280.0, 200.0,
                )));
        } else {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                    700.0, 500.0,
                )));
        }

        app.device_rx = em624_driver::platform::start_device_monitor();
        if app.config.debug_mode {
            app.spawn_native_terminal();
        }
        app.check_connection();
        trim_working_set();
        app
    }

    pub fn palette(&self) -> ThemePalette {
        match self.config.theme {
            ThemeMode::PitchBlackOled => ThemePalette {
                bg_base: Color32::from_rgb(0, 0, 0),
                panel_bg: Color32::from_rgb(8, 8, 8),
                card_bg: Color32::from_rgb(14, 18, 25),
                card_border: Color32::from_rgb(34, 44, 62),
                text_primary: Color32::from_rgb(245, 245, 245),
                text_secondary: Color32::from_rgb(150, 165, 185),
                accent: Color32::from_rgb(0, 242, 254),
                accent_hover: Color32::from_rgb(79, 172, 254),
                mouse_bg: Color32::from_rgb(10, 12, 18),
                badge_bg: Color32::from_rgba_premultiplied(10, 15, 25, 230),
                badge_text: Color32::from_rgb(0, 242, 254),
                badge_border: Color32::from_rgb(0, 242, 254),
            },
            ThemeMode::Windows11Dark => ThemePalette {
                bg_base: Color32::from_rgb(32, 32, 32),
                panel_bg: Color32::from_rgb(38, 38, 38),
                card_bg: Color32::from_rgb(46, 46, 46),
                card_border: Color32::from_rgb(64, 64, 64),
                text_primary: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(180, 180, 180),
                accent: Color32::from_rgb(0, 242, 254),
                accent_hover: Color32::from_rgb(79, 172, 254),
                mouse_bg: Color32::from_rgb(28, 28, 28),
                badge_bg: Color32::from_rgba_premultiplied(30, 30, 30, 230),
                badge_text: Color32::from_rgb(0, 242, 254),
                badge_border: Color32::from_rgb(0, 242, 254),
            },
            ThemeMode::LightWhite => ThemePalette {
                bg_base: Color32::from_rgb(243, 244, 246),
                panel_bg: Color32::from_rgb(249, 250, 251),
                card_bg: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgb(209, 213, 219),
                text_primary: Color32::from_rgb(17, 24, 39),
                text_secondary: Color32::from_rgb(75, 85, 99),
                accent: Color32::from_rgb(2, 132, 199),
                accent_hover: Color32::from_rgb(3, 105, 161),
                mouse_bg: Color32::from_rgb(240, 242, 245),
                badge_bg: Color32::from_rgb(255, 255, 255),
                badge_text: Color32::from_rgb(2, 132, 199),
                badge_border: Color32::from_rgb(2, 132, 199),
            },
        }
    }

    fn change_custom_data_dir(&mut self, new_raw_path: &str) {
        let lang = self.config.language;
        let trimmed = new_raw_path.trim();
        if trimmed.is_empty() {
            self.config.custom_data_dir = None;
            self.config.save();
            self.custom_dir_input.clear();
            self.custom_dir_error = None;
            self.status_message = tr(
                lang,
                "Reset master data directory to default: ./em624",
                "Đã đặt lại thư mục dữ liệu chính về mặc định: ./em624",
            )
            .to_string();
            self.log_debug("[CONFIG] Master data directory reset to default: ./em624");
            return;
        }

        let target_path = PathBuf::from(trimmed);
        if let Err(e) = fs::create_dir_all(&target_path) {
            let err_msg = match lang {
                crate::i18n::Language::English => {
                    format!("Cannot create directory '{}': {}", target_path.display(), e)
                }
                crate::i18n::Language::Vietnamese => {
                    format!("Không thể tạo thư mục '{}': {}", target_path.display(), e)
                }
            };
            self.custom_dir_error = Some(err_msg.clone());
            self.log_debug(&format!("[WARNING] Unsuitable directory: {}", err_msg));
            return;
        }

        let test_file = target_path.join(".perm_test");
        if let Err(e) = fs::write(&test_file, b"test") {
            let err_msg = match lang {
                crate::i18n::Language::English => format!(
                    "Directory not writable '{}': Permission denied ({})",
                    target_path.display(),
                    e
                ),
                crate::i18n::Language::Vietnamese => format!(
                    "Không có quyền ghi vào thư mục '{}' ({})",
                    target_path.display(),
                    e
                ),
            };
            self.custom_dir_error = Some(err_msg.clone());
            self.log_debug(&format!("[WARNING] Unsuitable directory: {}", err_msg));
            return;
        }
        let _ = fs::remove_file(&test_file);

        let master_dir = if target_path
            .file_name()
            .map(|n| n == "em624")
            .unwrap_or(false)
        {
            target_path.clone()
        } else {
            target_path.join("em624")
        };

        if let Err(e) = fs::create_dir_all(master_dir.join(".config")) {
            let err_msg = match lang {
                crate::i18n::Language::English => {
                    format!("Failed to create .config in master directory: {}", e)
                }
                crate::i18n::Language::Vietnamese => {
                    format!("Không thể tạo .config trong thư mục chính: {}", e)
                }
            };
            self.custom_dir_error = Some(err_msg.clone());
            self.log_debug(&format!("[WARNING] {}", err_msg));
            return;
        }
        let _ = fs::create_dir_all(master_dir.join(".cache"));
        let _ = fs::create_dir_all(master_dir.join(".logs"));

        self.config.custom_data_dir = Some(trimmed.to_string());
        self.config.save();
        self.custom_dir_error = None;
        em624_driver::debug_log::set_log_path(master_dir.join(".logs/debug.log"));
        self.status_message = match lang {
            crate::i18n::Language::English => {
                format!("Master data directory updated: {}", master_dir.display())
            }
            crate::i18n::Language::Vietnamese => {
                format!(
                    "Đã cập nhật thư mục dữ liệu chính: {}",
                    master_dir.display()
                )
            }
        };
        self.log_debug(&format!(
            "[CONFIG] Successfully relocated master data directory to: {}",
            master_dir.display()
        ));
    }

    fn spawn_native_terminal(&self) {
        let log_path = self.config.logs_dir().join("debug.log");
        self.log_debug(&format!(
            "[DEBUG_TERM] Launching log-viewer for {}",
            log_path.display()
        ));
        em624_driver::platform::spawn_debug_terminal(Some(&log_path));
    }

    pub fn log_debug(&self, msg: &str) {
        em624_driver::debug_log::log("GUI", msg);
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) {
        if self.mouse_texture.is_none() {
            let png_bytes = include_bytes!("../../../../assets/damouse.png");
            if let Ok(img) = image::load_from_memory(png_bytes) {
                let rgba = img.to_rgba8();
                let width = rgba.width() as usize;
                let height = rgba.height() as usize;
                let pixels = rgba.into_raw();

                let color_image =
                    egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels);
                self.mouse_texture = Some(ctx.load_texture(
                    "mouse_photo",
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));

                // Desaturate and dim colorful LED zones so LED OFF preview turns strips off cleanly.
                let mut off_pixels = pixels.clone();
                for px in off_pixels.as_chunks_mut::<4>().0 {
                    if px[3] <= 20 {
                        continue;
                    }
                    let rf = px[0] as f32 / 255.0;
                    let gf = px[1] as f32 / 255.0;
                    let bf = px[2] as f32 / 255.0;
                    let v = rf.max(gf).max(bf);
                    let min_c = rf.min(gf).min(bf);
                    let s = if v > 0.0 { (v - min_c) / v } else { 0.0 };
                    if s > 0.14 && v > 0.12 {
                        let t = ((s - 0.14) / 0.20).clamp(0.0, 1.0);
                        let lum = (0.299 * rf + 0.587 * gf + 0.114 * bf) * 0.18;
                        px[0] = ((rf * (1.0 - t) + lum * t) * 255.0) as u8;
                        px[1] = ((gf * (1.0 - t) + lum * t) * 255.0) as u8;
                        px[2] = ((bf * (1.0 - t) + lum * t) * 255.0) as u8;
                    }
                }
                let off_image =
                    egui::ColorImage::from_rgba_unmultiplied([width, height], &off_pixels);
                self.mouse_led_off_texture = Some(ctx.load_texture(
                    "mouse_led_off",
                    off_image,
                    egui::TextureOptions::LINEAR,
                ));

                // Extract crisp pixel-exact E-DRA palm logo alpha mask (x=272..312, y=420..510).
                const LOGO_X0: usize = 272;
                const LOGO_Y0: usize = 420;
                const LOGO_W: usize = 40;
                const LOGO_H: usize = 90;
                if width >= LOGO_X0 + LOGO_W && height >= LOGO_Y0 + LOGO_H {
                    let mut logo_mask = vec![0u8; LOGO_W * LOGO_H * 4];
                    for ly in 0..LOGO_H {
                        for lx in 0..LOGO_W {
                            let src_i = ((LOGO_Y0 + ly) * width + (LOGO_X0 + lx)) * 4;
                            let rf = pixels[src_i] as f32 / 255.0;
                            let gf = pixels[src_i + 1] as f32 / 255.0;
                            let bf = pixels[src_i + 2] as f32 / 255.0;
                            let src_a = pixels[src_i + 3] as f32 / 255.0;
                            let v = rf.max(gf).max(bf);
                            let min_c = rf.min(gf).min(bf);
                            let s = if v > 0.0 { (v - min_c) / v } else { 0.0 };
                            let alpha = (((s - 0.22) / 0.35).clamp(0.0, 1.0)
                                * (v * 1.15).clamp(0.0, 1.0)
                                * src_a
                                * 255.0) as u8;
                            let dst_i = (ly * LOGO_W + lx) * 4;
                            logo_mask[dst_i] = 255;
                            logo_mask[dst_i + 1] = 255;
                            logo_mask[dst_i + 2] = 255;
                            logo_mask[dst_i + 3] = alpha;
                        }
                    }
                    let mask_image =
                        egui::ColorImage::from_rgba_unmultiplied([LOGO_W, LOGO_H], &logo_mask);
                    self.mouse_logo_mask_texture = Some(ctx.load_texture(
                        "mouse_logo_mask",
                        mask_image,
                        egui::TextureOptions::LINEAR,
                    ));
                    drop(logo_mask);
                }

                drop(off_pixels);
                drop(pixels);
                drop(img);
                trim_working_set();
            }
        }
    }
}

impl Em624App {
    fn start_font_verification(&mut self) {
        let name = self.font_input_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        self.font_check_state = crate::font_service::FontCheckState::Checking(name.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        self.font_check_rx = Some(rx);

        std::thread::spawn(move || {
            let res = crate::font_service::verify_and_fetch_font(
                &name,
                crate::font_service::FontSourceOption::Auto,
            );
            let _ = tx.send(res);
        });
    }

    pub fn poll_font_verification(&mut self, ctx: &egui::Context) {
        if let Some(ref rx) = self.font_check_rx {
            if let Ok(res) = rx.try_recv() {
                self.font_check_rx = None;
                match res {
                    Ok(verified) => {
                        self.apply_verified_font(ctx, &verified);
                        self.font_check_state =
                            crate::font_service::FontCheckState::Available(verified);
                    }
                    Err(err) => {
                        self.font_check_state = crate::font_service::FontCheckState::NotFound(err);
                    }
                }
                ctx.request_repaint();
            }
        }
    }

    pub fn apply_verified_font(
        &mut self,
        ctx: &egui::Context,
        verified: &crate::font_service::VerifiedFont,
    ) {
        let lang = self.config.language;
        let fonts_dir = self.config.fonts_dir();
        let _ = fs::create_dir_all(&fonts_dir);
        let filename = format!("{}.ttf", sanitize_font_filename(&verified.display_name));
        let path = fonts_dir.join(filename);
        if let Err(e) = fs::write(&path, &verified.font_bytes) {
            self.font_check_state = crate::font_service::FontCheckState::Error(match lang {
                crate::i18n::Language::English => format!("Failed to save font: {}", e),
                crate::i18n::Language::Vietnamese => format!("Lưu phông chữ thất bại: {}", e),
            });
            return;
        }

        self.config.custom_font_name = Some(verified.display_name.clone());
        self.config.save();

        configure_fonts(ctx, Some((&verified.display_name, &verified.font_bytes)));
        ctx.request_repaint();
        self.status_message = match lang {
            crate::i18n::Language::English => {
                format!("Activated font '{}' globally.", verified.display_name)
            }
            crate::i18n::Language::Vietnamese => {
                format!(
                    "Đã kích hoạt phông '{}' cho toàn ứng dụng.",
                    verified.display_name
                )
            }
        };
        trim_working_set();
    }

    pub fn reset_to_default_font(&mut self, ctx: &egui::Context) {
        let lang = self.config.language;
        self.config.custom_font_name = None;
        self.config.save();
        configure_fonts(ctx, None);
        ctx.request_repaint();
        self.font_check_state = crate::font_service::FontCheckState::Idle;
        self.status_message = tr(
            lang,
            "Reset UI font to default (Dosis-Bold).",
            "Đã đặt lại phông chữ về mặc định (Dosis-Bold).",
        )
        .to_string();
        trim_working_set();
    }

    pub fn toggle_free_window_resize(&mut self, ctx: &egui::Context, free: bool) {
        let lang = self.config.language;
        self.config.free_window_resize = free;
        self.config.save();
        let (min_w, min_h) = if free { (280, 200) } else { (700, 500) };
        let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
        let _ = em624_driver::platform::apply_window_sizing_restriction(free, min_w, min_h, scale);
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
            min_w as f32,
            min_h as f32,
        )));
        self.log_debug(&format!(
            "[UI_WINDOW] free_window_resize={free} min={min_w}x{min_h}"
        ));
        if free {
            self.status_message = tr(
                lang,
                "Free window resize unlocked: native constraints relaxed (280x200).",
                "Đã mở khóa giới hạn kích thước cửa sổ (tối thiểu 280x200).",
            )
            .to_string();
        } else {
            self.status_message = tr(
                lang,
                "Standard window boundaries and ratio constraints restored (700x500).",
                "Đã khôi phục giới hạn kích thước cửa sổ tiêu chuẩn (700x500).",
            )
            .to_string();
        }
    }

    pub fn set_window_size_preset(&mut self, ctx: &egui::Context, width: f32, height: f32) {
        let lang = self.config.language;
        let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
        let _ = em624_driver::platform::set_native_window_size(width as u32, height as u32, scale);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, height)));
        self.log_debug(&format!(
            "[UI_WINDOW] preset={}x{}",
            width as u32, height as u32
        ));
        self.status_message = match lang {
            crate::i18n::Language::English => {
                format!("Resized window to {}x{}.", width as u32, height as u32)
            }
            crate::i18n::Language::Vietnamese => format!(
                "Đã đổi kích thước cửa sổ thành {}x{}.",
                width as u32, height as u32
            ),
        };
    }
}

pub fn compute_auto_zoom(ctx: &egui::Context) -> f32 {
    if let Some(mon) = ctx.input(|i| i.viewport().monitor_size) {
        if mon.y <= 700.0 || mon.x <= 1150.0 {
            0.80
        } else if mon.y <= 780.0 || mon.x <= 1320.0 {
            0.85
        } else if mon.y <= 920.0 {
            0.90
        } else if mon.y <= 1150.0 {
            1.00
        } else if mon.y <= 1500.0 {
            1.15
        } else {
            1.25
        }
    } else {
        1.00
    }
}

impl eframe::App for Em624App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        self.poll_font_verification(ctx);
        self.poll_io_worker(ctx);

        if let Some((instant, desc)) = self.pending_led_sync.clone() {
            if instant.elapsed() >= std::time::Duration::from_millis(250) && !self.is_io_busy() {
                self.pending_led_sync = None;
                self.dispatch_led_sync(&desc);
            } else if !self.is_io_busy() {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        let watch_lang = self.config.language;
        while let Ok(status) = self.device_rx.try_recv() {
            match status {
                em624_driver::platform::DeviceStatus::Connected { info, vid, pid } => {
                    self.device_connected = true;
                    self.connected_info = info;
                    self.status_message = tr(
                        watch_lang,
                        "E-DRA EM624 connected.",
                        "Đã kết nối chuột E-DRA EM624.",
                    )
                    .to_string();
                    self.log_debug(&format!(
                        "[USB_WATCH] Connected: VID=0x{:04x}, PID=0x{:04x}",
                        vid, pid
                    ));
                }
                em624_driver::platform::DeviceStatus::Disconnected => {
                    self.device_connected = false;
                    self.connected_info =
                        tr(watch_lang, "Not detected", "Không tìm thấy").to_string();
                    self.status_message =
                        tr(watch_lang, "Mouse disconnected.", "Chuột đã ngắt kết nối.").to_string();
                }
            }
        }

        if !self.window_hook_synced {
            self.window_hook_synced = true;
            let (min_w, min_h) = if self.config.free_window_resize {
                (280, 200)
            } else {
                (700, 500)
            };
            let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
            let _ = em624_driver::platform::apply_window_sizing_restriction(
                self.config.free_window_resize,
                min_w,
                min_h,
                scale,
            );
        }

        let effective_zoom = if self.config.auto_scale {
            compute_auto_zoom(ctx)
        } else {
            self.config.ui_scale.clamp(0.75, 2.0)
        };
        ctx.set_zoom_factor(effective_zoom);

        let visuals = match self.config.theme {
            ThemeMode::PitchBlackOled => {
                let mut v = egui::Visuals::dark();
                v.panel_fill = Color32::from_rgb(0, 0, 0);
                v.window_fill = Color32::from_rgb(6, 8, 12);
                v
            }
            ThemeMode::Windows11Dark => {
                let mut v = egui::Visuals::dark();
                v.panel_fill = Color32::from_rgb(32, 32, 32);
                v.window_fill = Color32::from_rgb(40, 40, 40);
                v
            }
            ThemeMode::LightWhite => {
                let mut v = egui::Visuals::light();
                v.panel_fill = Color32::from_rgb(243, 244, 246);
                v.window_fill = Color32::from_rgb(255, 255, 255);
                v
            }
        };
        ctx.set_visuals(visuals);

        self.ensure_texture(ctx);

        self.frame_count = self.frame_count.wrapping_add(1);
        let now = std::time::Instant::now();
        if self.frame_count <= 10
            || now.duration_since(self.last_trim_instant).as_secs() >= 3
            || !self.trimmed
        {
            trim_working_set();
            self.last_trim_instant = now;
            self.trimmed = true;
        }

        let prev_tab = self.active_tab;
        egui::Panel::top("top_header").show(ui, |ui| {
            ui.add_space(6.0);
            const MIN_GAP: f32 = 36.0;
            let avail_w = ui.available_width();
            let min_bar_w = self.top_nav_width + self.top_status_width + MIN_GAP + 16.0;
            let needs_h_scroll = min_bar_w > avail_w + 1.0;
            let bar_w = avail_w.max(min_bar_w);
            let nav_zone_w = (bar_w - self.top_status_width - MIN_GAP).max(self.top_nav_width);
            let left_pad = ((nav_zone_w - self.top_nav_width) * 0.40)
                .clamp(8.0, (nav_zone_w - self.top_nav_width).max(8.0));

            ui.scope(|ui| {
                let scroll = &mut ui.style_mut().spacing.scroll;
                scroll.floating = false;
                scroll.bar_width = 7.0;
                scroll.bar_inner_margin = 8.0;
                scroll.bar_outer_margin = 2.0;

                egui::ScrollArea::horizontal()
                    .id_salt("top_bar_scroll")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        ui.set_min_width(bar_w);
                        ui.horizontal(|ui| {
                            ui.add_space(left_pad);
                            let nav_resp = ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                self.render_mode_tab_item(ui, true);
                                self.render_mode_tab_item(ui, false);
                                ui.selectable_value(
                                    &mut self.active_tab,
                                    Tab::LedLighting,
                                    icon_label_sized(
                                        Icon::Lightbulb,
                                        Strings::tab_led(self.config.language),
                                        15.5,
                                        None,
                                    ),
                                );
                                ui.selectable_value(
                                    &mut self.active_tab,
                                    Tab::MacroManager,
                                    icon_label_sized(
                                        Icon::Code,
                                        Strings::tab_macro(self.config.language),
                                        15.5,
                                        None,
                                    ),
                                );
                                ui.selectable_value(
                                    &mut self.active_tab,
                                    Tab::Advanced,
                                    icon_label_sized(
                                        Icon::Cogs,
                                        Strings::tab_advanced(self.config.language),
                                        15.5,
                                        None,
                                    ),
                                );
                                ui.selectable_value(
                                    &mut self.active_tab,
                                    Tab::Settings,
                                    icon_label_sized(
                                        Icon::Settings,
                                        Strings::tab_settings(self.config.language),
                                        15.5,
                                        None,
                                    ),
                                );
                            });
                            let measured_nav = nav_resp.response.rect.width().max(200.0);
                            if (measured_nav - self.top_nav_width).abs() > 1.0 {
                                self.top_nav_width = measured_nav;
                                ctx.request_repaint();
                            }

                            ui.add_space(MIN_GAP);

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let status_resp = ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let (dot_col, status_lbl, status_icon) =
                                            if self.device_connected {
                                                (
                                                    Color32::from_rgb(46, 213, 115),
                                                    Strings::connected(self.config.language),
                                                    Icon::Check,
                                                )
                                            } else {
                                                (
                                                    Color32::from_rgb(255, 71, 87),
                                                    Strings::disconnected(self.config.language),
                                                    Icon::Times,
                                                )
                                            };
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::new(10.0, 10.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(rect.center(), 4.0, dot_col);
                                        ui.label(icon_label_colored(
                                            status_icon,
                                            status_lbl,
                                            dot_col,
                                        ));
                                        if ui
                                            .button(icon_label(
                                                Icon::Refresh,
                                                Strings::check_connection(self.config.language),
                                            ))
                                            .clicked()
                                        {
                                            self.check_connection();
                                        }
                                    });
                                    let measured_status =
                                        status_resp.response.rect.width().max(180.0);
                                    if (measured_status - self.top_status_width).abs() > 1.0 {
                                        self.top_status_width = measured_status;
                                        ctx.request_repaint();
                                    }
                                },
                            );
                        });
                        if needs_h_scroll {
                            ui.add_space(4.0);
                        }
                    });
            });
            ui.add_space(6.0);
        });

        if prev_tab != self.active_tab {
            em624_driver::debug_log::trace(
                "UI_NAV",
                &format!("tab switch: {:?} -> {:?}", prev_tab, self.active_tab),
            );
        }

        self.render_first_floor_action_bar(ui);
        self.render_second_floor_status_bar(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| match self.active_tab {
                    Tab::GameMode => self.render_button_mode_tab(ui, true),
                    Tab::OfficeMode => self.render_button_mode_tab(ui, false),
                    Tab::Advanced => self.render_advanced_tab(ui),
                    Tab::LedLighting => self.render_led_tab(ui),
                    Tab::MacroManager => self.render_macro_tab(ui),
                    Tab::Settings => self.render_settings_tab(ui),
                });
        });

        if let Some((slot_idx, is_gaming)) = self.editing_slot {
            self.render_rebind_modal(ctx, slot_idx, is_gaming);
        }
    }
}
