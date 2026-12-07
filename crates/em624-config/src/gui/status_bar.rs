use super::config::{icon_label, icon_label_colored, Icon, ThemeMode};
use super::Em624App;
use crate::i18n::{Language, Strings};
use eframe::egui::{self, Color32, ProgressBar, RichText};

impl Em624App {
    /// 1st Floor: Bottom Action Button Bar
    pub fn render_first_floor_action_bar(&mut self, ui: &mut egui::Ui) {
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
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label_colored(
                                Icon::Upload,
                                Strings::btn_flash(self.config.language),
                                flash_btn_color,
                            ))
                            .fill(pal.accent),
                        )
                        .clicked()
                    {
                        self.flash_to_mouse();
                    }

                    let replug_label = if self.config.language == Language::Vietnamese {
                        "Cắm lại USB"
                    } else {
                        "Replug USB"
                    };
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(Icon::UsbReplug, replug_label)),
                        )
                        .on_hover_text(
                            "Soft-unplug and replug the EM624 USB device (Linux usbfs reset / Windows PnP disable+enable).",
                        )
                        .clicked()
                    {
                        self.log_debug("[UI_BAR] Replug USB clicked");
                        self.reset_mouse_usb();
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
                            .add_filter("Profiles (*.em624, *.bin)", &["em624", "bin"])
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
                            .add_filter("Safe EM624 Profile (*.em624)", &["em624"])
                            .add_filter("Stock Compatible Profile (*.bin)", &["bin"])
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
                                    self.status_message =
                                        format!("Saved profile to: {}", path.display());
                                    self.log_debug(&format!(
                                        "[SAVE] Saved profile to: {}",
                                        path.display()
                                    ));
                                }
                                Err(e) => {
                                    self.status_message = format!("Save failed: {}", e);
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
                                "USB: 1BCF:08B8 ONLINE"
                            } else {
                                "USB: OFFLINE"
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
