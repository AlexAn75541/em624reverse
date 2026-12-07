use super::Em624App;
use crate::i18n::Strings;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use em624_driver::profile::OFFICIAL_DPI_STEPS;

impl Em624App {
    pub fn render_advanced_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let lang = self.config.language;
        let avail_w = ui.available_width();
        let content_w = (avail_w - 48.0).clamp(320.0, 960.0);
        let side_margin = ((avail_w - content_w) * 0.5).max(12.0);
        let left_col_w = 340.0_f32.min(content_w);
        let right_col_w = (content_w - left_col_w - 20.0).max(320.0);

        let card_frame = egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0, pal.card_border))
            .corner_radius(8.0)
            .inner_margin(12);

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(side_margin);
            ui.vertical(|ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(Strings::tab_advanced(lang))
                            .strong()
                            .size(21.0)
                            .color(pal.text_primary),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(
                            "Configure DPI stages, Fire Key, pointer speeds, and USB polling rate:",
                        )
                        .small()
                        .color(pal.text_secondary),
                    );
                });
                ui.add_space(12.0);

                ui.horizontal_top(|ui| {
                    // Left Column: Fire Key & Pointer Speeds
                    ui.vertical(|ui| {
                        ui.set_min_width(left_col_w);
                        ui.set_max_width(left_col_w);
                        card_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Fire Key Setting (0x0124..0x012C)");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("[UNFINISHED]")
                                    .monospace()
                                    .size(10.0)
                                    .color(Color32::from_rgb(245, 158, 11)),
                            );
                        });
                    });
                    ui.label(
                        egui::RichText::new(
                            "Burst count/interval params write to EEPROM; auxiliary 0x0130..0x01D7 bytecode still needs stock-EXE capture.",
                        )
                        .small()
                        .color(pal.text_secondary),
                    );
                    let mut mode_changed = false;
                    ui.horizontal(|ui| {
                        if ui.radio_value(&mut self.fire_mode, 0, "Mode 1").changed() {
                            mode_changed = true;
                        }
                        if ui.radio_value(&mut self.fire_mode, 1, "Mode 2").changed() {
                            mode_changed = true;
                        }
                        if ui.radio_value(&mut self.fire_mode, 2, "Mode 3").changed() {
                            mode_changed = true;
                        }
                    });
                    if mode_changed {
                        let fk = self.profile.get_fire_key(self.fire_mode as u8);
                        self.fire_repeat = u32::from(fk.repeat_count).clamp(1, 20);
                        self.fire_interval = u32::from(fk.interval_ms).clamp(10, 255);
                    }
                    ui.add_space(6.0);
                    let mut fire_dirty = false;
                    ui.horizontal(|ui| {
                        ui.label("Repeat Count:");
                        if ui.add(egui::Slider::new(&mut self.fire_repeat, 1..=20)).changed() {
                            fire_dirty = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Interval (ms):");
                        if ui
                            .add(egui::Slider::new(&mut self.fire_interval, 10..=255))
                            .changed()
                        {
                            fire_dirty = true;
                        }
                    });
                    if fire_dirty {
                        self.profile.set_fire_key(
                            self.fire_mode as u8,
                            self.fire_repeat as u8,
                            self.fire_interval as u16,
                        );
                        self.log_debug(&format!(
                            "[UI_FIRE] mode={} repeat={} interval={}ms",
                            self.fire_mode + 1,
                            self.fire_repeat,
                            self.fire_interval
                        ));
                        self.status_message = format!(
                            "Fire Key Mode {} set: {} shots @ {} ms. Click 'Flash to Mouse' to apply.",
                            self.fire_mode + 1,
                            self.fire_repeat,
                            self.fire_interval
                        );
                    }
                    if ui
                        .checkbox(&mut self.fire_continuous, "Hardware Fire Flag (Aux Slot 3)")
                        .changed()
                    {
                        let binding = if self.fire_continuous {
                            [0x06, 0x92, 0x00, 0x1e]
                        } else {
                            [0x06, 0x12, 0x00, 0x1e]
                        };
                        self.profile.set_button_binding(2, binding);
                        self.log_debug(&format!("[UI_FIRE] continuous={}", self.fire_continuous));
                    }
                });

                ui.add_space(8.0);
                card_frame.show(ui, |ui| {
                    ui.heading("Pointer & Wheel Speeds");
                    ui.label(
                        egui::RichText::new(format!(
                            "Backend: {}",
                            em624_driver::platform::os_mouse_backend_status()
                        ))
                        .small()
                        .color(pal.text_secondary),
                    );
                    ui.add_space(4.0);
                    let mut os_changed = false;
                    ui.horizontal(|ui| {
                        ui.label("Moving Speed (1..11):");
                        if ui
                            .add(egui::Slider::new(&mut self.pointer_speed, 1..=11))
                            .changed()
                        {
                            os_changed = true;
                        }
                    });
                    if ui
                        .checkbox(&mut self.pointer_precision, "Enhance pointer precision")
                        .changed()
                    {
                        os_changed = true;
                    }

                    ui.horizontal(|ui| {
                        ui.label("Double Click Speed:");
                        if ui
                            .add(egui::Slider::new(&mut self.double_click_speed, 1..=11))
                            .changed()
                        {
                            os_changed = true;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Rolling Speed:");
                        if ui
                            .add(egui::Slider::new(&mut self.rolling_speed, 1..=11))
                            .changed()
                        {
                            os_changed = true;
                        }
                    });
                    if ui
                        .checkbox(&mut self.scroll_one_screen, "Scroll one screen at a time")
                        .changed()
                    {
                        os_changed = true;
                    }

                    if os_changed {
                        self.apply_live_os_mouse_settings();
                    }
                });
            });

            ui.add_space(12.0);

            // Right Column: DPI Stages & Polling Rate
            ui.vertical(|ui| {
                ui.set_min_width(right_col_w);
                ui.set_max_width(right_col_w);
                card_frame.show(ui, |ui| {
                    ui.heading("DPI Stages (SPCP6662)");
                    ui.label(
                        egui::RichText::new(
                            "15 calibrated hardware resolution steps (200 to 12,000 DPI)",
                        )
                        .small()
                        .color(Color32::from_rgb(140, 160, 190)),
                    );
                    ui.add_space(6.0);

                    let (num_stages, current_stage_idx) = self.profile.get_active_dpi_config();
                    let spectrum_h = 32.0_f32;
                    let (spec_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width() - 8.0, spectrum_h),
                        egui::Sense::hover(),
                    );
                    let spec_painter = ui.painter_at(spec_rect);
                    spec_painter.rect(
                        spec_rect,
                        4.0,
                        Color32::from_rgb(14, 18, 26),
                        Stroke::new(1.0_f32, Color32::from_rgb(35, 45, 65)),
                        egui::StrokeKind::Middle,
                    );

                    let stage_w = (spec_rect.width() - 8.0) / (num_stages as f32).max(1.0);
                    let stages = &self.profile.dpi_stages[..num_stages as usize];
                    for (s, stage) in stages.iter().enumerate() {
                        let step_idx = stage.level_index.min(14) as usize;
                        let dpi_val = OFFICIAL_DPI_STEPS[step_idx];
                        let c = &stage.color;
                        let bar_color = Color32::from_rgb(c.r, c.g, c.b);
                        let is_cur = s == current_stage_idx as usize;

                        let x0 = spec_rect.min.x + 4.0 + s as f32 * stage_w;
                        let bar_rect = Rect::from_min_max(
                            Pos2::new(x0 + 2.0, spec_rect.min.y + 3.0),
                            Pos2::new(x0 + stage_w - 2.0, spec_rect.max.y - 3.0),
                        );

                        spec_painter.rect(
                            bar_rect,
                            3.0,
                            if is_cur {
                                bar_color
                            } else {
                                Color32::from_rgba_premultiplied(c.r / 3, c.g / 3, c.b / 3, 200)
                            },
                            Stroke::new(
                                if is_cur { 1.5_f32 } else { 1.0_f32 },
                                if is_cur { Color32::WHITE } else { bar_color },
                            ),
                            egui::StrokeKind::Middle,
                        );

                        spec_painter.text(
                            bar_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("S{}: {}", s + 1, dpi_val),
                            egui::FontId::monospace(9.5),
                            if is_cur {
                                Color32::BLACK
                            } else {
                                Color32::from_rgb(220, 230, 245)
                            },
                        );
                    }
                    ui.add_space(8.0);

                    egui::Grid::new("dpi_grid")
                        .num_columns(5)
                        .spacing([14.0, 10.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Stage").strong());
                            ui.label(egui::RichText::new("Active").strong());
                            ui.label(egui::RichText::new("Resolution").strong());
                            ui.label(egui::RichText::new("Calibrated Slider").strong());
                            ui.label(egui::RichText::new("RGB LED").strong());
                            ui.end_row();

                            for i in 0..6 {
                                let current_step =
                                    self.profile.dpi_stages[i].level_index.min(14) as usize;
                                let color = self.profile.dpi_stages[i].color.clone();

                                let (num_stages, current_stage_idx) =
                                    self.profile.get_active_dpi_config();
                                let is_cur_stage = current_stage_idx == (i as u8);
                                let stage_label = if is_cur_stage {
                                    format!("* Stage {}", i + 1)
                                } else {
                                    format!("  Stage {}", i + 1)
                                };
                                if ui
                                    .selectable_label(is_cur_stage, stage_label)
                                    .on_hover_text("Click to set as current active DPI stage (0x00A6)")
                                    .clicked()
                                {
                                    let new_num = num_stages.max(i as u8 + 1);
                                    self.profile.set_active_dpi_config(new_num, i as u8);
                                    self.log_debug(&format!(
                                        "[UI_DPI] active stage -> {} (count={})",
                                        i + 1,
                                        new_num
                                    ));
                                }

                                let mut active_checked = (i as u8) < num_stages;
                                if i == 5 && !self.config.allow_stage_6 {
                                    if ui
                                        .checkbox(&mut active_checked, "")
                                        .on_hover_text("Stage 6 is locked by default. Click to unlock (Synchronized with App Settings).")
                                        .changed()
                                        && active_checked
                                    {
                                        self.config.allow_stage_6 = true;
                                        self.config.save();
                                        self.profile.set_active_dpi_config(6, current_stage_idx);
                                        self.log_debug("[UI_DPI] unlocked Stage 6");
                                    }
                                } else if ui.checkbox(&mut active_checked, "").changed() {
                                    let max_allowed = if self.config.allow_stage_6 { 6 } else { 5 };
                                    let new_num = if active_checked {
                                        (i as u8 + 1).clamp(1, max_allowed)
                                    } else {
                                        (i as u8).clamp(1, max_allowed)
                                    };
                                    self.profile.set_active_dpi_config(new_num, current_stage_idx);
                                    self.log_debug(&format!("[UI_DPI] stage_count -> {new_num}"));
                                }

                                let dpi_val = OFFICIAL_DPI_STEPS[current_step];
                                ui.label(
                                    egui::RichText::new(format!("{:5} DPI", dpi_val))
                                        .strong()
                                        .color(Color32::from_rgb(0, 242, 254)),
                                );

                                let mut step_val = current_step;
                                if ui
                                    .add(egui::Slider::new(&mut step_val, 0..=14).show_value(false))
                                    .changed()
                                {
                                    self.profile.set_dpi_stage_level(i, step_val as u8);
                                    self.log_debug(&format!(
                                        "[UI_DPI] stage {} level={} ({} DPI)",
                                        i + 1,
                                        step_val,
                                        OFFICIAL_DPI_STEPS[step_val.min(14)]
                                    ));
                                }

                                let mut color_rgb = [color.r, color.g, color.b];
                                if ui.color_edit_button_srgb(&mut color_rgb).changed() {
                                    self.profile.set_stage_color(
                                        i,
                                        em624_driver::profile::RgbColor {
                                            r: color_rgb[0],
                                            g: color_rgb[1],
                                            b: color_rgb[2],
                                        },
                                    );
                                    self.log_debug(&format!(
                                        "[UI_DPI] stage {} rgb=#{:02X}{:02X}{:02X}",
                                        i + 1,
                                        color_rgb[0],
                                        color_rgb[1],
                                        color_rgb[2]
                                    ));
                                }

                                ui.end_row();
                            }
                        });

                    ui.add_space(8.0);
                    let mut allow_s6 = self.config.allow_stage_6;
                    if ui
                        .checkbox(&mut allow_s6, "Enable 6th DPI Stage (Synchronized with App Settings)")
                        .on_hover_text(
                            "When disabled, mouse DPI stages are safely capped to 5 steps (preventing Stage 6 firmware conflicts). When enabled, unlocks full 6 stages across all tabs.",
                        )
                        .changed()
                    {
                        self.config.allow_stage_6 = allow_s6;
                        self.config.save();
                        if !allow_s6 {
                            let (num, cur) = self.profile.get_active_dpi_config();
                            if num > 5 {
                                self.profile.set_active_dpi_config(5, cur.min(4));
                                self.profile.recalculate_checksums();
                                self.save_to_cached_profile();
                            }
                        }
                    }
                });

                ui.add_space(8.0);
                card_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("USB Report Rate (Polling Speed)");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("[UNFINISHED]")
                                    .monospace()
                                    .size(10.0)
                                    .color(Color32::from_rgb(245, 158, 11)),
                            );
                        });
                    });
                    ui.label(
                        egui::RichText::new(
                            "Writes 0x0004 bits 5..4 (125..1000 Hz). Use 'Replug USB' after Flash and verify real Hz with `em624-cli telemetry`.",
                        )
                        .small()
                        .color(pal.text_secondary),
                    );
                    ui.add_space(6.0);

                    let current_rate = self.profile.get_polling_rate();
                    let rates = [
                        (125, "125 Hz", "8 ms"),
                        (250, "250 Hz", "4 ms"),
                        (500, "500 Hz", "2 ms"),
                        (1000, "1000 Hz", "1 ms"),
                    ];

                    let mut changed_rate = None;
                    ui.horizontal(|ui| {
                        for (rate, label, latency) in &rates {
                            let is_active = current_rate == *rate;
                            let (bg_col, stroke_col, text_col) = if is_active {
                                (
                                    Color32::from_rgb(0, 180, 230),
                                    Color32::from_rgb(0, 242, 254),
                                    Color32::BLACK,
                                )
                            } else {
                                (
                                    Color32::from_rgb(20, 26, 38),
                                    Color32::from_rgb(45, 60, 85),
                                    Color32::from_rgb(180, 200, 230),
                                )
                            };

                            let btn_text = egui::RichText::new(format!("{} ({})", label, latency))
                                .size(11.0)
                                .strong()
                                .color(text_col);

                            let btn = egui::Button::new(btn_text)
                                .fill(bg_col)
                                .stroke(Stroke::new(1.0_f32, stroke_col))
                                .corner_radius(4.0);

                            if ui.add(btn).clicked() {
                                changed_rate = Some(*rate);
                            }
                        }
                    });

                    if let Some(rate) = changed_rate {
                        self.profile.set_polling_rate(rate);
                        self.log_debug(&format!("[UI_POLLING] selected {}Hz", rate));
                        self.status_message = format!(
                            "USB Polling Rate set to {} Hz. Click 'Flash to Mouse' (then 'Replug USB' if needed) to apply.",
                            rate
                        );
                    }

                    if current_rate == 1000 {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(
                                "Notice: 1000 Hz report rate requires high CPU interrupt budget; optimal for high-refresh gaming displays.",
                            )
                            .small()
                            .color(Color32::from_rgb(140, 180, 230)),
                        );
                    }
                });
            });
        });
                ui.add_space(16.0);
            });
            ui.add_space(side_margin);
        });
    }
}
