use super::config::Tab;
use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use em624_driver::client::DriverClient;
use em624_driver::macro_engine::unpack_macros_from_profile;
use em624_driver::profile::MouseProfile;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

pub type FlashResult = Result<(&'static str, Option<Result<(), String>>), String>;

#[allow(dead_code)]
pub enum IoProgressMsg {
    Progress { fraction: f32, message: String },
    ReadDone(Result<(String, Vec<u8>), String>),
    FlashDone(FlashResult),
    ResetDone(Result<&'static str, String>),
    LedSyncDone(Result<&'static str, String>),
    ModeSwitchDone(Result<&'static str, String>),
    KeybindSyncDone(Result<(String, &'static str), String>),
    DpiSyncDone(Result<(String, &'static str), String>),
}

impl Em624App {
    pub fn is_io_busy(&self) -> bool {
        self.io_rx.is_some()
    }

    pub fn poll_io_worker(&mut self, ctx: &eframe::egui::Context) {
        let lang = self.config.language;
        let mut finished = false;
        if let Some(rx) = &self.io_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    IoProgressMsg::Progress { fraction, message } => {
                        self.io_progress = Some(fraction);
                        self.status_message = message;
                        ctx.request_repaint();
                    }
                    IoProgressMsg::ReadDone(res) => {
                        self.io_progress = None;
                        finished = true;
                        match res {
                            Ok((transport, bytes)) => match MouseProfile::from_bytes(&bytes) {
                                Ok(prof) => {
                                    self.profile = prof;
                                    self.sync_from_profile();
                                    self.device_connected = true;
                                    self.status_message = match lang {
                                        Language::English => format!(
                                            "Loaded active profile from mouse via {transport}."
                                        ),
                                        Language::Vietnamese => format!(
                                            "Đã đọc hồ sơ đang dùng từ chuột qua {transport}."
                                        ),
                                    };
                                    self.save_to_cached_profile();
                                }
                                Err(e) => {
                                    self.status_message = match lang {
                                        Language::English => format!("Profile parse error: {e}"),
                                        Language::Vietnamese => format!("Lỗi giải mã hồ sơ: {e}"),
                                    };
                                }
                            },
                            Err(e) => {
                                self.status_message = match lang {
                                    Language::English => format!("Read failed: {e}"),
                                    Language::Vietnamese => format!("Đọc từ chuột thất bại: {e}"),
                                };
                            }
                        }
                        ctx.request_repaint();
                        break;
                    }
                    IoProgressMsg::FlashDone(res) => {
                        self.io_progress = None;
                        finished = true;
                        match res {
                            Ok((transport, reset)) => {
                                let replug_ok = matches!(&reset, Some(Ok(())));
                                self.device_connected = true;
                                self.status_message = match (lang, reset) {
                                    (Language::English, Some(Ok(()))) => format!(
                                        "Profile flashed & activated via {transport} (USB reset OK)."
                                    ),
                                    (Language::Vietnamese, Some(Ok(()))) => format!(
                                        "Đã nạp & kích hoạt hồ sơ qua {transport} (đặt lại USB OK)."
                                    ),
                                    (Language::English, Some(Err(e))) => format!(
                                        "Profile flashed via {transport}; USB reset skipped: {e}"
                                    ),
                                    (Language::Vietnamese, Some(Err(e))) => format!(
                                        "Đã nạp hồ sơ qua {transport}; bỏ qua đặt lại USB: {e}"
                                    ),
                                    (Language::English, None) => format!(
                                        "Profile flashed & live-reloaded via {transport}."
                                    ),
                                    (Language::Vietnamese, None) => format!(
                                        "Đã nạp & làm mới cấu hình trực tiếp qua {transport}."
                                    ),
                                };
                                self.save_to_cached_profile();
                                if replug_ok {
                                    let completed_msg = self.status_message.clone();
                                    self.check_connection();
                                    self.status_message = completed_msg;
                                }
                            }
                            Err(e) => {
                                self.status_message = match lang {
                                    Language::English => format!("Flash failed: {e}"),
                                    Language::Vietnamese => format!("Nạp hồ sơ thất bại: {e}"),
                                };
                            }
                        }
                        ctx.request_repaint();
                        break;
                    }
                    IoProgressMsg::ResetDone(res) => {
                        let ok = res.is_ok();
                        self.status_message = match (lang, res) {
                            (Language::English, Ok(transport)) => {
                                format!("EM624 USB soft-replug completed via {transport}.")
                            }
                            (Language::Vietnamese, Ok(transport)) => {
                                format!("Đã cắm lại mềm USB EM624 qua {transport}.")
                            }
                            (Language::English, Err(e)) => format!("EM624 USB replug failed: {e}"),
                            (Language::Vietnamese, Err(e)) => {
                                format!("Cắm lại USB EM624 thất bại: {e}")
                            }
                        };
                        finished = true;
                        if ok {
                            self.check_connection();
                        }
                        ctx.request_repaint();
                        break;
                    }
                    IoProgressMsg::LedSyncDone(res) => {
                        self.io_progress = None;
                        finished = true;
                        match res {
                            Ok(transport) => {
                                self.device_connected = true;
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("LED lighting synced to mouse via {transport}.")
                                    }
                                    Language::Vietnamese => {
                                        format!("Đã đồng bộ đèn LED xuống chuột qua {transport}.")
                                    }
                                };
                            }
                            Err(e) => {
                                self.status_message = match lang {
                                    Language::English => format!("LED sync failed: {e}"),
                                    Language::Vietnamese => format!("Đồng bộ LED thất bại: {e}"),
                                };
                            }
                        }
                        ctx.request_repaint();
                        break;
                    }
                    IoProgressMsg::ModeSwitchDone(res) => {
                        self.io_progress = None;
                        finished = true;
                        match res {
                            Ok(transport) => {
                                self.device_connected = true;
                                // Hardware mode register 0x00A4 reloaded.
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("Switched hardware mode via {transport}.")
                                    }
                                    Language::Vietnamese => {
                                        format!("Đã chuyển chế độ phần cứng qua {transport}.")
                                    }
                                };
                            }
                            Err(e) => {
                                self.status_message = match lang {
                                    Language::English => format!("Mode sync failed: {e}"),
                                    Language::Vietnamese => format!("Chuyển chế độ thất bại: {e}"),
                                };
                            }
                        }
                        ctx.request_repaint();
                        break;
                    }
                    IoProgressMsg::KeybindSyncDone(res) => {
                        self.io_progress = None;
                        finished = true;
                        match res {
                            Ok((desc, transport)) => {
                                self.device_connected = true;
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("{desc} applied live via {transport}.")
                                    }
                                    Language::Vietnamese => {
                                        format!("{desc} đã áp dụng trực tiếp qua {transport}.")
                                    }
                                };
                            }
                            Err(e) => {
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("Keybind saved locally; live sync skipped: {e}")
                                    }
                                    Language::Vietnamese => {
                                        format!(
                                            "Đã lưu phím gán cục bộ; bỏ qua đồng bộ trực tiếp: {e}"
                                        )
                                    }
                                };
                            }
                        }
                        ctx.request_repaint();
                        break;
                    }
                    IoProgressMsg::DpiSyncDone(res) => {
                        self.io_progress = None;
                        finished = true;
                        match res {
                            Ok((desc, transport)) => {
                                self.device_connected = true;
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("{desc} synced live via {transport}.")
                                    }
                                    Language::Vietnamese => {
                                        format!("{desc} đã đồng bộ trực tiếp qua {transport}.")
                                    }
                                };
                            }
                            Err(e) => {
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("DPI staged locally; live sync skipped: {e}")
                                    }
                                    Language::Vietnamese => {
                                        format!("Đã lưu DPI cục bộ; bỏ qua đồng bộ trực tiếp: {e}")
                                    }
                                };
                            }
                        }
                        ctx.request_repaint();
                        break;
                    }
                }
            }
        }
        if finished {
            self.io_rx = None;
            super::config::trim_working_set();
        }
    }

    pub fn read_from_mouse(&mut self) {
        if self.is_io_busy() {
            return;
        }
        let lang = self.config.language;

        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);
        self.io_progress = Some(0.01);
        self.status_message = tr(
            lang,
            "Starting background profile read...",
            "Đang bắt đầu đọc hồ sơ từ chuột...",
        )
        .to_string();
        self.log_debug("[USB_READ_BG] Initiating non-blocking EEPROM read...");

        thread::spawn(move || {
            let client = DriverClient::default();
            let tx_prog = tx.clone();
            let res = client.read_profile_with_progress(move |frac, msg| {
                let _ = tx_prog.send(IoProgressMsg::Progress {
                    fraction: frac,
                    message: msg.to_string(),
                });
            });
            match res {
                Ok(bytes) => {
                    let _ = tx.send(IoProgressMsg::ReadDone(Ok((
                        "em624-driver".to_string(),
                        bytes,
                    ))));
                }
                Err(e) => {
                    let _ = tx.send(IoProgressMsg::ReadDone(Err(format!("{e:#}"))));
                }
            }
        });
    }

    pub fn reset_mouse_usb(&mut self) {
        if self.is_io_busy() {
            return;
        }
        let lang = self.config.language;
        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);
        self.status_message = tr(
            lang,
            "Soft-unplugging & replugging EM624 USB device...",
            "Đang cắm lại mềm thiết bị USB EM624...",
        )
        .to_string();
        self.log_debug("[USB_REPLUG_BG] Starting non-blocking USB soft-replug...");
        thread::spawn(move || {
            let client = DriverClient::default();
            let res = client.reset_usb().map_err(|e| format!("{e:#}"));
            let _ = tx.send(IoProgressMsg::ResetDone(res));
        });
    }

    pub fn flash_to_mouse(&mut self) {
        self.start_flash_worker(false);
    }

    pub fn flash_and_replug_mouse(&mut self) {
        self.start_flash_worker(true);
    }

    fn start_flash_worker(&mut self, auto_replug: bool) {
        if self.is_io_busy() {
            return;
        }
        let lang = self.config.language;

        self.sync_settings_to_profile();
        let raw_data = self.profile.raw.clone();

        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);
        self.io_progress = Some(0.01);
        self.status_message = tr(
            lang,
            "Starting background flash to mouse memory...",
            "Đang bắt đầu nạp cấu hình vào bộ nhớ chuột...",
        )
        .to_string();
        self.log_debug(&format!(
            "[USB_FLASH_BG] Initiating non-blocking flash (auto_replug={auto_replug})..."
        ));

        thread::spawn(move || {
            let client = DriverClient::default();

            let tx_prog = tx.clone();
            let res = client.write_profile_with_progress(&raw_data, move |frac, msg| {
                let scaled = if auto_replug { frac * 0.88 } else { frac };
                let _ = tx_prog.send(IoProgressMsg::Progress {
                    fraction: scaled,
                    message: msg.to_string(),
                });
            });

            let result = match res {
                Ok(used_ipc) => {
                    let transport = if used_ipc { "IPC" } else { "USB" };
                    if auto_replug {
                        let _ = tx.send(IoProgressMsg::Progress {
                            fraction: 0.92,
                            message: tr(
                                lang,
                                "Flash complete. Replugging mouse...",
                                "Nạp hoàn tất. Đang cắm lại chuột...",
                            )
                            .to_string(),
                        });
                        em624_driver::debug_log::log(
                            "USB_FLASH_BG",
                            "Flash complete; starting automatic soft-replug",
                        );
                        std::thread::sleep(std::time::Duration::from_millis(120));
                        let reset_res =
                            client.reset_usb().map(|_| ()).map_err(|e| format!("{e:#}"));
                        Ok((transport, Some(reset_res)))
                    } else {
                        Ok((transport, None))
                    }
                }
                Err(e) => Err(format!("{e:#}")),
            };
            let _ = tx.send(IoProgressMsg::FlashDone(result));
        });
    }

    pub fn check_connection(&mut self) {
        let lang = self.config.language;
        let client = DriverClient::default();
        match client.status() {
            Ok((transport, info)) => {
                if info.device_connected {
                    let vid = info.vid.unwrap_or(0x1bcf);
                    let pid = info.pid.unwrap_or(0x08b8);
                    self.device_connected = true;
                    self.connected_info = format!("E-DRA EM624 [{transport}]");
                    self.status_message = match lang {
                        Language::English => format!("Mouse detected via {transport}."),
                        Language::Vietnamese => format!("Đã tìm thấy chuột qua {transport}."),
                    };
                    self.log_debug(&format!(
                        "[USB] Connected via {}: VID=0x{:04x}, PID=0x{:04x}",
                        transport, vid, pid
                    ));
                } else {
                    self.device_connected = false;
                    self.connected_info = match lang {
                        Language::English => format!("Not detected [{transport}]"),
                        Language::Vietnamese => format!("Không tìm thấy [{transport}]"),
                    };
                    self.status_message = match lang {
                        Language::English => format!("EM624 mouse not detected ({transport})."),
                        Language::Vietnamese => {
                            format!("Không phát hiện chuột EM624 ({transport}).")
                        }
                    };
                }
            }
            Err(e) => {
                self.device_connected = false;
                self.connected_info = tr(lang, "Not detected", "Không tìm thấy").to_string();
                self.status_message = match lang {
                    Language::English => format!("Driver check failed: {e}"),
                    Language::Vietnamese => format!("Kiểm tra driver thất bại: {e}"),
                };
                self.log_debug(&format!("[HID_ERROR] {e}"));
            }
        }
    }

    /// Synchronize UI state (Fire Key settings + embedded hardware macros) from `self.profile`.
    pub fn sync_from_profile(&mut self) {
        let fk = self.profile.get_fire_key(self.fire_mode as u8);
        self.fire_repeat = u32::from(fk.repeat_count).clamp(1, 20);
        self.fire_interval = u32::from(fk.interval_ms).clamp(10, 255);
        self.fire_continuous = self.profile.raw[0x00f9] == 0x92 || self.profile.raw[0x00c8] == 0x92;

        let embedded = unpack_macros_from_profile(&self.profile.raw);
        for (_, _, entry) in embedded {
            if !self
                .macro_bank
                .macros
                .iter()
                .any(|m| m.actions == entry.actions)
            {
                self.macro_bank.macros.push(entry);
            }
        }
    }

    pub fn sync_settings_to_profile(&mut self) {
        self.profile.set_fire_key(
            self.fire_mode as u8,
            self.fire_repeat as u8,
            self.fire_interval as u16,
        );
        self.profile.apply_safe_profile();

        if !self.config.allow_stage_6 {
            let (num_stages, cur_stage) = self.profile.get_active_dpi_config();
            if num_stages > 5 {
                self.profile.set_active_dpi_config(5, cur_stage.min(4));
            }
        }

        self.profile.recalculate_checksums();
        self.log_debug("[PROFILE_SYNC] Synchronized Fire Key, Stage-6 clamp, and 5 checksums");
    }

    pub fn apply_live_os_mouse_settings(&mut self) {
        let os_speed = match self.pointer_speed {
            1 => 1,
            2 => 3,
            3 => 5,
            4 => 7,
            5 => 9,
            6 => 10,
            7 => 12,
            8 => 14,
            9 => 16,
            10 => 18,
            _ => 20,
        };
        let os_dbl_click = 900 - ((self.double_click_speed.clamp(1, 11) - 1) * 70);
        let os_settings = em624_driver::platform::OsMouseSettings {
            pointer_speed: os_speed,
            enhance_precision: self.pointer_precision,
            double_click_speed: os_dbl_click,
            rolling_speed: self.rolling_speed,
            scroll_one_screen: self.scroll_one_screen,
        };
        if let Err(e) = em624_driver::platform::apply_os_mouse_settings(&os_settings) {
            self.log_debug(&format!(
                "[OS_MOUSE] Failed to apply OS mouse settings: {}",
                e
            ));
        } else {
            self.log_debug(&format!(
                "[OS_MOUSE] Applied settings: speed={}, precision={}, dbl_click={}ms, scroll_lines={}",
                os_speed,
                self.pointer_precision,
                os_dbl_click,
                if self.scroll_one_screen {
                    0
                } else {
                    self.rolling_speed
                }
            ));
        }
    }

    pub fn switch_mode_and_forward(&mut self, new_is_gaming: bool) {
        let lang = self.config.language;
        let mode_byte = if new_is_gaming { 0x01 } else { 0x00 };
        let mode_name = if new_is_gaming {
            tr(lang, "Gaming Mode", "Chế độ Game")
        } else {
            tr(lang, "Office Mode", "Chế độ Văn phòng")
        };
        self.active_tab = if new_is_gaming {
            Tab::GameMode
        } else {
            Tab::OfficeMode
        };
        self.profile.set_active_mode(new_is_gaming);
        self.sync_settings_to_profile();
        self.save_to_cached_profile();

        self.status_message = match lang {
            Language::English => format!("Switched to {}.", mode_name),
            Language::Vietnamese => format!("Đã chuyển sang {}.", mode_name),
        };
        self.log_debug(&format!(
            "[MODE_FORWARD] Switched UI mode to: {} (Byte 0x00A4 = 0x{:02X})",
            if new_is_gaming {
                "Gaming Mode"
            } else {
                "Office Mode"
            },
            mode_byte
        ));

        if self.is_io_busy() {
            return;
        }

        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);

        let payload = self.profile.raw[0x00a4..0x00c0].to_vec();
        thread::spawn(move || {
            let client = DriverClient::default();
            let res = client
                .switch_mode(payload, None, None)
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(IoProgressMsg::ModeSwitchDone(res));
        });
    }

    /// Stages LED changes locally; only queues hardware LED sync if `config.auto_sync_led` is true.
    pub fn sync_led_and_forward(&mut self, desc: &str) {
        let lang = self.config.language;
        self.profile.recalculate_checksums();
        self.save_to_cached_profile();
        if self.config.auto_sync_led {
            self.log_debug(&format!("[LED_QUEUE] queuing auto-sync for: {desc}"));
            self.pending_led_sync = Some((std::time::Instant::now(), desc.to_string()));
        } else {
            self.pending_led_sync = None;
            self.status_message = match lang {
                Language::English => format!(
                    "LED '{desc}' staged locally (Auto-Sync OFF). Click 'Flash to Mouse' or Force Resync in App Settings."
                ),
                Language::Vietnamese => format!(
                    "Đã lưu tạm đèn LED '{desc}' (Tự đồng bộ TẮT). Bấm 'Nạp vào chuột' hoặc Đồng bộ lại trong Cài đặt."
                ),
            };
            self.log_debug(&format!("[LED_STAGED] {desc} (auto_sync_led=false)"));
        }
    }

    /// Manually force-dispatches hardware LED sync regardless of `auto_sync_led`.
    pub fn force_sync_led_now(&mut self, desc: &str) {
        self.pending_led_sync = None;
        self.dispatch_led_sync(desc);
    }

    /// Dispatches live keybind (+ optional macro bank) write when connected.
    pub fn dispatch_keybind_sync(&mut self, include_macros: bool, desc: &str) {
        let lang = self.config.language;
        self.profile.recalculate_checksums();
        self.save_to_cached_profile();
        if !self.device_connected || self.is_io_busy() {
            self.status_message = match lang {
                Language::English => {
                    format!("{desc} configured. Click 'Flash to Mouse' to apply.")
                }
                Language::Vietnamese => {
                    format!("Đã gán {desc}. Bấm 'Nạp vào chuột' để áp dụng.")
                }
            };
            return;
        }
        self.status_message = match lang {
            Language::English => format!("Applying {desc}..."),
            Language::Vietnamese => format!("Đang áp dụng {desc}..."),
        };
        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);
        let raw_copy = self.profile.raw.clone();
        let label = desc.to_string();
        thread::spawn(move || {
            let client = DriverClient::default();
            let res = client
                .sync_keybinds(raw_copy, include_macros, None, None)
                .map(|transport| (label, transport))
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(IoProgressMsg::KeybindSyncDone(res));
        });
    }

    /// Stages DPI stage config, levels, and colors locally without auto-syncing to mouse.
    pub fn stage_dpi_local(&mut self, desc: &str) {
        let lang = self.config.language;
        self.profile.recalculate_checksums();
        self.save_to_cached_profile();
        let apply_btn = Strings::active_apply_btn_name(lang, self.config.hybrid_flash_replug);
        self.status_message = match lang {
            Language::English => {
                format!("{desc} staged locally. Click '{apply_btn}' to apply.")
            }
            Language::Vietnamese => {
                format!("Đã lưu tạm {desc}. Bấm '{apply_btn}' để áp dụng.")
            }
        };
        self.log_debug(&format!("[DPI_STAGED] {desc}"));
    }

    /// Dispatches serialized LED sync through the background IO channel.
    pub fn dispatch_led_sync(&mut self, desc: &str) {
        if self.is_io_busy() {
            return;
        }
        let lang = self.config.language;

        self.profile.recalculate_checksums();
        self.save_to_cached_profile();
        self.status_message = match lang {
            Language::English => format!("Syncing LED lighting: {}...", desc),
            Language::Vietnamese => format!("Đang đồng bộ đèn LED: {}...", desc),
        };
        self.log_debug(&format!(
            "[LED_SYNC] {} | 0x00A5=0x{:02X} 0x03F8=0x{:02X} 0x03F9=0x{:02X}",
            desc, self.profile.raw[0x00a5], self.profile.raw[0x03f8], self.profile.raw[0x03f9],
        ));

        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);

        let raw_copy = self.profile.raw.clone();
        thread::spawn(move || {
            let client = DriverClient::default();
            let res = client
                .sync_led(raw_copy, None, None)
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(IoProgressMsg::LedSyncDone(res));
        });
    }

    pub fn repair_sensor_orientation_now(&mut self) {
        let lang = self.config.language;
        self.profile.raw[0x0006] = 0x7f;
        self.profile.apply_safe_profile();
        self.profile.recalculate_checksums();
        self.save_to_cached_profile();

        // Register 0x0006 set to 0x7F (180° PCB mounting).
        self.status_message = tr(
            lang,
            "Calibrated sensor orientation to 180° PCB mounting. Checksums valid.",
            "Đã hiệu chỉnh hướng cảm biến về 180° và cập nhật checksum.",
        )
        .to_string();
        self.log_debug("[ORIENTATION_REPAIR] Reset 0x0006=0x7F and verified checksums.");

        let client = DriverClient::default();
        if let Ok(transport) = client.write_registers_3b(
            0x0004,
            self.profile.raw[0x0004..0x0009].to_vec(),
            None,
            None,
        ) {
            self.status_message = match lang {
                Language::English => format!(
                    "Calibrated sensor orientation and forwarded live report via {transport}."
                ),
                Language::Vietnamese => {
                    format!("Đã hiệu chỉnh hướng cảm biến và gửi trực tiếp qua {transport}.")
                }
            };
        }
    }

    pub fn load_profile_auto(&mut self, path: PathBuf) {
        let lang = self.config.language;
        match MouseProfile::load_file(&path) {
            Ok(prof) => {
                self.profile = prof;
                self.sync_from_profile();
                self.file_path = Some(path.clone());
                self.config.last_profile = Some(path.to_string_lossy().to_string());
                self.config.save();
                self.status_message = match lang {
                    Language::English => format!("Loaded profile: {}", path.display()),
                    Language::Vietnamese => format!("Đã nạp hồ sơ: {}", path.display()),
                };
                self.log_debug(&format!("[LOAD] Loaded profile: {}", path.display()));
                self.save_to_cached_profile();
            }
            Err(e) => {
                self.status_message = match lang {
                    Language::English => format!("Error loading profile: {e}"),
                    Language::Vietnamese => format!("Lỗi khi mở hồ sơ: {e}"),
                };
                self.log_debug(&format!("[LOAD_ERROR] Failed to load profile: {e}"));
            }
        }
    }

    pub fn save_to_cached_profile(&mut self) {
        let cache_dir = self.config.cache_dir();
        let _ = std::fs::create_dir_all(&cache_dir);
        let path = cache_dir.join("live_active_profile.em624");
        if let Ok(()) = self.profile.save_file(&path) {
            self.log_debug(&format!(
                "[CACHE_SYNC] Synced active profile to: {}",
                path.display()
            ));
        }
    }
}
