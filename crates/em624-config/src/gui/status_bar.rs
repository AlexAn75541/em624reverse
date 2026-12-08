use super::config::{icon_label, icon_label_colored, Icon, ThemeMode};
use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use eframe::egui::{self, Color32, ProgressBar, RichText};

impl Em624App {
    /// 1st Floor: Bottom Action Button Bar
    pub fn render_first_floor_action_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.config.language;
        let pal = self.palette();
        let busy = self.is_io_busy();

        egui::Panel::bottom("bottom_action_floor_1")
            .exact_size(38.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icon::Download,
                                Strings::btn_read(self.config.language),
                            )),
                        )
                        .clicked()
                    {
                        self.read_from_mouse();
                    }

                    let flash_btn_color = if self.config.theme == ThemeMode::LightWhite {
                        Color32::WHITE
                    } else {
                        Color32::BLACK
                    };
                    if self.config.hybrid_flash_replug {
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(icon_label_colored(
                                    Icon::Upload,
                                    Strings::btn_flash_and_replug(lang),
                                    flash_btn_color,
                                ))
                                .fill(pal.accent),
                            )
                            .on_hover_text(tr(
                                lang,
                                "Flash settings to mouse memory and automatically soft-replug the mouse.",
                                "Nạp thiết lập vào bộ nhớ chuột và tự động cắm lại mềm thiết bị.",
                            ))
                            .clicked()
                        {
                            self.log_debug("[UI_BAR] Flash & Soft-Replug clicked");
                            self.flash_and_replug_mouse();
                        }
                    } else {
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(icon_label_colored(
                                    Icon::Upload,
                                    Strings::btn_flash(lang),
                                    flash_btn_color,
                                ))
                                .fill(pal.accent),
                            )
                            .clicked()
                        {
                            self.flash_to_mouse();
                        }

                        let replug_label = Strings::replug_usb(lang);
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(icon_label(Icon::UsbReplug, replug_label)),
                            )
                            .on_hover_text(tr(
                                lang,
                                "Soft-replug the EM624 mouse via firmware HID command (no Admin / sudo required; OS bus reset fallback).",
                                "Cắm lại mềm chuột EM624 qua lệnh HID của firmware (không cần quyền Admin / sudo).",
                            ))
                            .clicked()
                        {
                            self.log_debug("[UI_BAR] Replug USB clicked");
                            self.reset_mouse_usb();
                        }
                    }

                    if self.config.show_mode_switcher {
                        let is_gaming = self.is_hardware_gaming_mode();
                        let label = if is_gaming {
                            Strings::btn_mode_gaming(self.config.language)
                        } else {
                            Strings::btn_mode_office(self.config.language)
                        };
                        if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                            self.switch_mode_and_forward(!is_gaming);
                        }
                    }

                    ui.separator();

                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icon::FolderOpen,
                                Strings::btn_load(self.config.language),
                            )),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                tr(
                                    lang,
                                    "Profiles (*.em624, *.bin)",
                                    "Tệp hồ sơ (*.em624, *.bin)",
                                ),
                                &["em624", "bin"],
                            )
                            .pick_file()
                        {
                            self.load_profile_auto(path);
                        }
                    }

                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icon::Save,
                                Strings::btn_save(self.config.language),
                            )),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                tr(
                                    lang,
                                    "Safe EM624 Profile (*.em624)",
                                    "Hồ sơ EM624 an toàn (*.em624)",
                                ),
                                &["em624"],
                            )
                            .add_filter(
                                tr(
                                    lang,
                                    "Stock Compatible Profile (*.bin)",
                                    "Hồ sơ tương thích phần mềm gốc (*.bin)",
                                ),
                                &["bin"],
                            )
                            .set_file_name("custom_profile.em624")
                            .save_file()
                        {
                            self.sync_settings_to_profile();
                            let res = if path.extension().and_then(|s| s.to_str()) == Some("bin") {
                                self.profile.export_bin(&path)
                            } else {
                                self.profile.save_file(&path)
                            };
                            match res {
                                Ok(()) => {
                                    self.file_path = Some(path.clone());
                                    self.status_message = match lang {
                                        Language::English => {
                                            format!("Saved profile to: {}", path.display())
                                        }
                                        Language::Vietnamese => {
                                            format!("Đã lưu hồ sơ tới: {}", path.display())
                                        }
                                    };
                                    self.log_debug(&format!(
                                        "[SAVE] Saved profile to: {}",
                                        path.display()
                                    ));
                                }
                                Err(e) => {
                                    self.status_message = match lang {
                                        Language::English => format!("Save failed: {}", e),
                                        Language::Vietnamese => format!("Lưu hồ sơ thất bại: {}", e),
                                    };
                                    self.log_debug(&format!("[SAVE] Error: {}", e));
                                }
                            }
                        }
                    }
                });
            });
    }

    /// 2nd Floor: Dedicated Status Report & Progress Bar
    pub fn render_second_floor_status_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.config.language;
        let pal = self.palette();

        egui::Panel::bottom("bottom_status_floor_2")
            .exact_size(38.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(&self.status_message)
                            .color(pal.text_secondary)
                            .size(13.0)
                            .strong(),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(frac) = self.io_progress {
                            ui.add(
                                ProgressBar::new(frac)
                                    .desired_width(220.0)
                                    .desired_height(18.0)
                                    .show_percentage()
                                    .animate(true),
                            );
                        } else {
                            let badge_text = if self.device_connected {
                                tr(lang, "USB: 1BCF:08B8 ONLINE", "USB: 1BCF:08B8 TRỰC TUYẾN")
                            } else {
                                tr(lang, "USB: OFFLINE", "USB: NGOẠI TUYẾN")
                            };
                            let badge_col = if self.device_connected {
                                Color32::from_rgb(46, 213, 115)
                            } else {
                                Color32::from_rgb(255, 170, 0)
                            };
                            ui.label(
                                RichText::new(badge_text)
                                    .monospace()
                                    .small()
                                    .color(badge_col),
                            );
                        }
                    });
                });
            });
    }
}
