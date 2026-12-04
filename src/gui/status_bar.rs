use super::config::{icon_label, icon_label_colored_spaced, Icons, ThemeMode};
use super::Em624App;
use crate::i18n::Strings;
use eframe::egui::{self, Color32, ProgressBar, RichText};

impl Em624App {
    /// 1st Floor: Bottom Action Button Bar (At the very bottom of the window)
    pub fn render_first_floor_action_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let busy = self.is_io_busy();

        egui::Panel::bottom("bottom_action_floor_1")
            .exact_size(38.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Read from Mouse button
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icons::DOWNLOAD,
                                Strings::btn_read(self.config.language),
                            )),
                        )
                        .clicked()
                    {
                        self.read_from_mouse();
                    }

                    // Flash to Mouse button
                    let flash_btn_color = if self.config.theme == ThemeMode::LightWhite {
                        Color32::WHITE
                    } else {
                        Color32::BLACK
                    };
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label_colored_spaced(
                                Icons::UPLOAD,
                                Strings::btn_flash(self.config.language),
                                flash_btn_color,
                                12.0,
                            ))
                            .fill(pal.accent),
                        )
                        .clicked()
                    {
                        self.flash_to_mouse();
                    }

                    #[cfg(target_os = "linux")]
                    if ui
                        .add_enabled(!busy, egui::Button::new("Reset USB [UNFINISHED]"))
                        .on_hover_text("Reset only the EM624. Does not power-cycle the device.")
                        .clicked()
                    {
                        self.reset_mouse_usb();
                    }

                    ui.separator();

                    // Load Profile button
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icons::FOLDER_OPEN,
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

                    // Save Profile button
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icons::SAVE,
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

                    // Export .bin button (Compatible with original vendor utility)
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(icon_label(
                                Icons::CODE,
                                Strings::btn_export_bin(self.config.language),
                            )),
                        )
                        .on_hover_text(Strings::btn_export_bin_tooltip(self.config.language))
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Stock Compatible Profile (*.bin)", &["bin"])
                            .set_file_name("custom_profile.bin")
                            .save_file()
                        {
                            self.sync_settings_to_profile();
                            match self.profile.export_bin(&path) {
                                Ok(()) => {
                                    self.status_message =
                                        format!("Exported .bin profile to: {}", path.display());
                                    self.log_debug(&format!(
                                        "[EXPORT] Exported .bin profile to: {}",
                                        path.display()
                                    ));
                                }
                                Err(e) => {
                                    self.status_message = format!("Export failed: {}", e);
                                    self.log_debug(&format!("[EXPORT] Error: {}", e));
                                }
                            }
                        }
                    }
                });
            });
    }

    /// 2nd Floor: Dedicated Status Report & Progress Bar (Directly on top of 1st Floor Action Bar)
    /// Has the exact same width and height as the 1st floor action bar, creating a clean stacked 2-story bar.
    pub fn render_second_floor_status_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();

        egui::Panel::bottom("bottom_status_floor_2")
            .exact_size(38.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    // Left side: Status message
                    ui.label(
                        RichText::new(&self.status_message)
                            .color(pal.text_secondary)
                            .size(13.0)
                            .strong(),
                    );

                    // Right side: Progress Bar during Read/Flash, or USB Connection status badge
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
