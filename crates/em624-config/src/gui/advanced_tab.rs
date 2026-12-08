use super::config::{ThemeMode, ThemePalette};
use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use eframe::egui::{self, Color32, Margin, RichText, Stroke, Vec2};
use em624_driver::profile::{RgbColor, OFFICIAL_DPI_STEPS};

const MAX_ADV_WIDTH: f32 = 920.0;
const CARD_GAP: f32 = 12.0;

fn contrast_on_accent(theme: ThemeMode) -> Color32 {
    if theme == ThemeMode::LightWhite {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

fn adv_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    width: f32,
    title: &str,
    badge: Option<&str>,
    subtitle: &str,
    add_body: impl FnOnce(&mut egui::Ui, f32),
) {
    let inner_w = (width - 32.0).max(240.0);
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.card_border))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);

            ui.horizontal(|ui| {
                ui.label(RichText::new(title).strong().size(15.5).color(pal.accent));
                if let Some(b) = badge {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(b)
                                .monospace()
                                .size(10.0)
                                .color(Color32::from_rgb(245, 158, 11)),
                        );
                    });
                }
            });
            if !subtitle.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new(subtitle).small().color(pal.text_secondary));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            add_body(ui, inner_w);
        });
}

fn adv_inset_panel(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    inner_w: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let box_w = (inner_w - 24.0).max(200.0);
    egui::Frame::NONE
        .fill(pal.panel_bg)
        .stroke(Stroke::new(1.0, pal.card_border))
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_min_width(box_w);
            ui.set_max_width(box_w);
            add(ui);
        });
}

fn adv_pill(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    theme: ThemeMode,
    active: bool,
    label: &str,
    size: Vec2,
) -> egui::Response {
    let (fill, text_color, stroke) = if active {
        (
            pal.accent,
            contrast_on_accent(theme),
            Stroke::new(1.2, pal.accent),
        )
    } else {
        (
            pal.panel_bg,
            pal.text_primary,
            Stroke::new(1.0, pal.card_border),
        )
    };
    let mut text = RichText::new(label).size(12.0).color(text_color);
    if active {
        text = text.strong();
    }
    ui.add_sized(
        size,
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .corner_radius(6.0),
    )
}

impl Em624App {
    pub fn render_advanced_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let lang = self.config.language;
        let theme = self.config.theme;

        let avail_w = ui.available_width();
        let content_w = (avail_w - 28.0).clamp(300.0, MAX_ADV_WIDTH);
        let side_margin = ((avail_w - content_w) * 0.5).max(8.0);

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(side_margin);
            ui.vertical(|ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                self.render_advanced_header(ui, &pal, lang);
                ui.add_space(12.0);

                // Tier 1: Hero DPI Stages Card
                self.render_dpi_stages_card(ui, &pal, theme, lang, content_w);
                ui.add_space(12.0);

                // Tier 2: USB Report Rate Card
                self.render_polling_rate_card(ui, &pal, theme, lang, content_w);
                ui.add_space(12.0);

                // Tier 3: Symmetric 50/50 split on desktop widths, stacked on narrow panes.
                if content_w >= 640.0 {
                    let half_w = (content_w - CARD_GAP) * 0.5;
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_min_width(half_w);
                            ui.set_max_width(half_w);
                            self.render_pointer_speeds_card(ui, &pal, lang, half_w);
                        });
                        ui.add_space(CARD_GAP);
                        ui.vertical(|ui| {
                            ui.set_min_width(half_w);
                            ui.set_max_width(half_w);
                            self.render_fire_key_card(ui, &pal, theme, lang, half_w);
                        });
                    });
                } else {
                    self.render_pointer_speeds_card(ui, &pal, lang, content_w);
                    ui.add_space(12.0);
                    self.render_fire_key_card(ui, &pal, theme, lang, content_w);
                }

                ui.add_space(18.0);
            });
            ui.add_space(side_margin);
        });
    }

    fn render_advanced_header(&self, ui: &mut egui::Ui, pal: &ThemePalette, lang: Language) {
        let (raw_num_stages, raw_cur_idx) = self.profile.get_active_dpi_config();
        let (num_stages, cur_idx) = if self.config.allow_stage_6 {
            (raw_num_stages, raw_cur_idx)
        } else {
            (raw_num_stages.min(5), raw_cur_idx.min(4))
        };
        let cur_step = self.profile.dpi_stages[cur_idx as usize % 6]
            .level_index
            .min(14) as usize;
        let cur_dpi = OFFICIAL_DPI_STEPS[cur_step];
        let cur_color = self.profile.dpi_stages[cur_idx as usize % 6].color.clone();
        let cur_rate = self.profile.get_polling_rate();

        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(Strings::tab_advanced(lang))
                    .strong()
                    .size(22.0)
                    .color(pal.text_primary),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(tr(
                    lang,
                    "Tune calibrated DPI stages, USB polling rate, pointer speeds, and Fire Key burst.",
                    "Tinh chỉnh các mức DPI chuẩn hóa, tần số USB, tốc độ trỏ và phím bắn nhanh.",
                ))
                .small()
                .color(pal.text_secondary),
            );
            ui.add_space(8.0);

            egui::Frame::NONE
                .fill(pal.card_bg)
                .stroke(Stroke::new(1.0, pal.card_border))
                .corner_radius(18.0)
                .inner_margin(Margin::symmetric(14, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (swatch_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            swatch_rect.center(),
                            4.5,
                            Color32::from_rgb(cur_color.r, cur_color.g, cur_color.b),
                        );
                        let summary = match lang {
                            Language::English => format!(
                                "Active Stage {}/{}  |  {} DPI  |  {} Hz",
                                cur_idx + 1,
                                num_stages,
                                cur_dpi,
                                cur_rate
                            ),
                            Language::Vietnamese => format!(
                                "Đang bật Mức {}/{}  |  {} DPI  |  {} Hz",
                                cur_idx + 1,
                                num_stages,
                                cur_dpi,
                                cur_rate
                            ),
                        };
                        ui.label(
                            RichText::new(summary)
                                .monospace()
                                .size(11.0)
                                .color(pal.text_primary),
                        );
                    });
                });
        });
    }

    fn render_dpi_stages_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        card_w: f32,
    ) {
        // SPCP6662 optical sensor DPI stages: stage count in 0x002B, active stage in 0x00A6,
        // nibbles in 0x002C..0x002E, stage RGB colors in 0x0057..0x0068.
        adv_card(
            ui,
            pal,
            card_w,
            tr(lang, "DPI Stages", "Các mức DPI"),
            None,
            tr(
                lang,
                "15 calibrated hardware resolution steps (200 to 12,000 DPI). Click a stage badge to select; changes apply on 'Flash & Soft-Replug'.",
                "15 mức phân giải phần cứng hiệu chuẩn sẵn (200 đến 12.000 DPI). Nhấn mức để chọn; áp dụng qua nút 'Nạp & Cắm lại mềm'.",
            ),
            |ui, inner_w| {
                let stage_btn_w = 88.0;
                let check_col_w = 48.0;
                let dpi_readout_w = 82.0;
                let rgb_col_w = 96.0;
                let slider_w =
                    (inner_w - stage_btn_w - check_col_w - dpi_readout_w - rgb_col_w - 64.0)
                        .clamp(110.0, 360.0);

                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.add_sized(
                        [stage_btn_w, 18.0],
                        egui::Label::new(
                            RichText::new(tr(lang, "Stage", "Mức"))
                                .strong()
                                .small()
                                .color(pal.text_secondary),
                        ),
                    );
                    ui.add_sized(
                        [check_col_w, 18.0],
                        egui::Label::new(
                            RichText::new(tr(lang, "Enabled", "Bật"))
                                .strong()
                                .small()
                                .color(pal.text_secondary),
                        ),
                    );
                    ui.add_sized(
                        [dpi_readout_w, 18.0],
                        egui::Label::new(
                            RichText::new(tr(lang, "Resolution", "Độ phân giải"))
                                .strong()
                                .small()
                                .color(pal.text_secondary),
                        ),
                    );
                    ui.add_sized(
                        [slider_w, 18.0],
                        egui::Label::new(
                            RichText::new(tr(lang, "Calibrated Slider", "Thanh điều chỉnh"))
                                .strong()
                                .small()
                                .color(pal.text_secondary),
                        ),
                    );
                    ui.add_sized(
                        [rgb_col_w, 18.0],
                        egui::Label::new(
                            RichText::new(tr(lang, "RGB LED", "Đèn RGB"))
                                .strong()
                                .small()
                                .color(pal.text_secondary),
                        ),
                    );
                });
                ui.add_space(4.0);

                let row_inner_w = (inner_w - 20.0).max(200.0);
                let locked_hint = tr(
                    lang,
                    "Stage 6 is locked. Enable it in App Settings to unlock.",
                    "Mức 6 đang bị khóa. Bật trong Cài đặt Ứng dụng để mở khóa.",
                );
                for i in 0..6 {
                    let current_step = self.profile.dpi_stages[i].level_index.min(14) as usize;
                    let color = self.profile.dpi_stages[i].color.clone();
                    let (num_stages, current_stage_idx) = self.profile.get_active_dpi_config();
                    let stage6_locked = i == 5 && !self.config.allow_stage_6;
                    let is_cur_stage = !stage6_locked && current_stage_idx == (i as u8);
                    let is_enabled = !stage6_locked && (i as u8) < num_stages;

                    let row_fill = if stage6_locked {
                        if theme == ThemeMode::LightWhite {
                            Color32::from_rgb(232, 235, 240)
                        } else {
                            Color32::from_rgb(16, 18, 22)
                        }
                    } else {
                        pal.panel_bg
                    };
                    let row_border = if is_cur_stage {
                        pal.accent
                    } else if stage6_locked {
                        Color32::from_rgba_unmultiplied(
                            pal.card_border.r(),
                            pal.card_border.g(),
                            pal.card_border.b(),
                            140,
                        )
                    } else {
                        pal.card_border
                    };

                    egui::Frame::NONE
                        .fill(row_fill)
                        .stroke(Stroke::new(if is_cur_stage { 1.4 } else { 1.0 }, row_border))
                        .corner_radius(7.0)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(row_inner_w);
                            ui.set_max_width(row_inner_w);

                            ui.add_enabled_ui(!stage6_locked, |ui| {
                                ui.horizontal(|ui| {
                                    let stage_label = match lang {
                                        Language::English => format!("Stage {}", i + 1),
                                        Language::Vietnamese => format!("Mức {}", i + 1),
                                    };
                                    if adv_pill(
                                        ui,
                                        pal,
                                        theme,
                                        is_cur_stage,
                                        &stage_label,
                                        Vec2::new(stage_btn_w, 26.0),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Click to set as current active DPI stage",
                                        "Nhấn để đặt làm mức DPI đang kích hoạt",
                                    ))
                                    .on_disabled_hover_text(locked_hint)
                                    .clicked()
                                    {
                                        let max_allowed =
                                            if self.config.allow_stage_6 { 6 } else { 5 };
                                        let new_num =
                                            num_stages.max(i as u8 + 1).min(max_allowed);
                                        self.profile.set_active_dpi_config(new_num, i as u8);
                                        self.log_debug(&format!(
                                            "[UI_DPI] active stage -> {} (count={})",
                                            i + 1,
                                            new_num
                                        ));
                                        let msg = match lang {
                                            Language::English => format!("Active Stage {}", i + 1),
                                            Language::Vietnamese => {
                                                format!("Mức đang bật {}", i + 1)
                                            }
                                        };
                                        self.stage_dpi_local(&msg);
                                    }

                                    let mut active_checked = is_enabled;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(check_col_w, 24.0),
                                        egui::Layout::centered_and_justified(
                                            egui::Direction::LeftToRight,
                                        ),
                                        |ui| {
                                            if ui
                                                .checkbox(&mut active_checked, "")
                                                .on_disabled_hover_text(locked_hint)
                                                .changed()
                                            {
                                                let max_allowed =
                                                    if self.config.allow_stage_6 { 6 } else { 5 };
                                                let new_num = if active_checked {
                                                    (i as u8 + 1).clamp(1, max_allowed)
                                                } else {
                                                    (i as u8).clamp(1, max_allowed)
                                                };
                                                self.profile.set_active_dpi_config(
                                                    new_num,
                                                    current_stage_idx,
                                                );
                                                self.log_debug(&format!(
                                                    "[UI_DPI] stage_count -> {new_num}"
                                                ));
                                                let msg = match lang {
                                                    Language::English => {
                                                        format!("{new_num} Active DPI Stages")
                                                    }
                                                    Language::Vietnamese => {
                                                        format!("{new_num} mức DPI hoạt động")
                                                    }
                                                };
                                                self.stage_dpi_local(&msg);
                                            }
                                        },
                                    );

                                    let dpi_val = OFFICIAL_DPI_STEPS[current_step];
                                    ui.add_sized(
                                        [dpi_readout_w, 24.0],
                                        egui::Label::new(
                                            RichText::new(format!("{:5} DPI", dpi_val))
                                                .monospace()
                                                .strong()
                                                .color(if is_enabled {
                                                    pal.accent
                                                } else {
                                                    pal.text_secondary
                                                }),
                                        ),
                                    );

                                    let mut step_val = current_step;
                                    ui.scope(|ui| {
                                        ui.spacing_mut().slider_width = slider_w;
                                        let resp = ui
                                            .add(
                                                egui::Slider::new(&mut step_val, 0..=14)
                                                    .show_value(false),
                                            )
                                            .on_disabled_hover_text(locked_hint);
                                        if resp.changed() {
                                            self.profile.set_dpi_stage_level(i, step_val as u8);
                                            self.log_debug(&format!(
                                                "[UI_DPI] stage {} level={} ({} DPI)",
                                                i + 1,
                                                step_val,
                                                OFFICIAL_DPI_STEPS[step_val.min(14)]
                                            ));
                                        }
                                        if resp.drag_stopped()
                                            || (resp.changed() && !resp.dragged())
                                        {
                                            let dpi_now = OFFICIAL_DPI_STEPS[step_val.min(14)];
                                            let msg = match lang {
                                                Language::English => {
                                                    format!("Stage {} ({} DPI)", i + 1, dpi_now)
                                                }
                                                Language::Vietnamese => {
                                                    format!("Mức {} ({} DPI)", i + 1, dpi_now)
                                                }
                                            };
                                            self.stage_dpi_local(&msg);
                                        }
                                    });

                                    let mut color_rgb = [color.r, color.g, color.b];
                                    ui.horizontal(|ui| {
                                        if ui
                                            .color_edit_button_srgb(&mut color_rgb)
                                            .on_disabled_hover_text(locked_hint)
                                            .changed()
                                        {
                                            self.profile.set_stage_color(
                                                i,
                                                RgbColor {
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
                                            let msg = match lang {
                                                Language::English => {
                                                    format!("Stage {} Color", i + 1)
                                                }
                                                Language::Vietnamese => format!("Màu Mức {}", i + 1),
                                            };
                                            self.stage_dpi_local(&msg);
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "#{:02X}{:02X}{:02X}",
                                                color_rgb[0], color_rgb[1], color_rgb[2]
                                            ))
                                            .monospace()
                                            .small()
                                            .color(pal.text_secondary),
                                        );
                                    });
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            },
        );
    }

    fn render_polling_rate_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        card_w: f32,
    ) {
        // Polling rate register: 0x0004 bits 5..4 (125..1000 Hz).
        adv_card(
            ui,
            pal,
            card_w,
            tr(
                lang,
                "USB Report Rate (Polling Speed)",
                "Tần số Báo cáo USB (Polling Rate)",
            ),
            Some("[UNFINISHED]"),
            tr(
                lang,
                "Configures hardware polling speed (125..1000 Hz). Use 'Replug USB' after Flash and verify real Hz via CLI telemetry.",
                "Cấu hình tần số gửi dữ liệu USB (125..1000 Hz). Dùng 'Cắm lại USB' sau khi Nạp và kiểm tra bằng CLI.",
            ),
            |ui, inner_w| {
                let current_rate = self.profile.get_polling_rate();
                let rates: [(u16, &str); 4] = [
                    (125, "125 Hz (8 ms)"),
                    (250, "250 Hz (4 ms)"),
                    (500, "500 Hz (2 ms)"),
                    (1000, "1000 Hz (1 ms)"),
                ];

                let mut changed_rate = None;
                let cols = if inner_w >= 480.0 { 4 } else { 2 };
                let pill_w = ((inner_w - 8.0 * (cols - 1) as f32) / cols as f32).max(110.0);

                egui::Grid::new("adv_polling_grid")
                    .num_columns(cols)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for (idx, (rate, label)) in rates.iter().enumerate() {
                            if adv_pill(
                                ui,
                                pal,
                                theme,
                                current_rate == *rate,
                                label,
                                Vec2::new(pill_w, 32.0),
                            )
                            .clicked()
                            {
                                changed_rate = Some(*rate);
                            }
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });

                if let Some(rate) = changed_rate {
                    self.profile.set_polling_rate(rate);
                    self.log_debug(&format!("[UI_POLLING] selected {}Hz", rate));
                    self.status_message = match lang {
                        Language::English => format!(
                            "USB Polling Rate set to {} Hz. Click 'Flash to Mouse' (then 'Replug USB' if needed) to apply.",
                            rate
                        ),
                        Language::Vietnamese => format!(
                            "Đã đặt tần số USB thành {} Hz. Bấm 'Nạp vào chuột' (rồi 'Cắm lại USB' nếu cần).",
                            rate
                        ),
                    };
                }

                if current_rate == 1000 {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "Notice: 1000 Hz report rate requires high CPU interrupt budget; optimal for high-refresh gaming displays.",
                            "Lưu ý: Tần số 1000 Hz dùng nhiều ngắt CPU; tối ưu nhất cho màn hình gaming tần số quét cao.",
                        ))
                        .small()
                        .color(Color32::from_rgb(140, 180, 230)),
                    );
                }
            },
        );
    }

    fn render_pointer_speeds_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        lang: Language,
        card_w: f32,
    ) {
        let backend = em624_driver::platform::os_mouse_backend_status();
        let subtitle = format!("{} {backend}", tr(lang, "Backend:", "Hệ thống:"));
        adv_card(
            ui,
            pal,
            card_w,
            tr(lang, "Pointer & Wheel Speeds", "Tốc độ Con trỏ & Cuộn"),
            None,
            &subtitle,
            |ui, inner_w| {
                let mut os_changed = false;
                let slider_w = (inner_w - 170.0).clamp(110.0, 220.0);

                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = slider_w;
                    egui::Grid::new("adv_pointer_grid")
                        .num_columns(2)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(tr(
                                lang,
                                "Moving Speed (1..11):",
                                "Tốc độ di chuyển (1..11):",
                            ));
                            if ui
                                .add(egui::Slider::new(&mut self.pointer_speed, 1..=11))
                                .changed()
                            {
                                os_changed = true;
                            }
                            ui.end_row();

                            ui.label(tr(lang, "Double Click Speed:", "Tốc độ nhấp đúp:"));
                            if ui
                                .add(egui::Slider::new(&mut self.double_click_speed, 1..=11))
                                .changed()
                            {
                                os_changed = true;
                            }
                            ui.end_row();

                            ui.label(tr(lang, "Rolling Speed:", "Tốc độ cuộn trang:"));
                            if ui
                                .add(egui::Slider::new(&mut self.rolling_speed, 1..=11))
                                .changed()
                            {
                                os_changed = true;
                            }
                            ui.end_row();
                        });
                });

                ui.add_space(8.0);
                adv_inset_panel(ui, pal, inner_w, |ui| {
                    if ui
                        .checkbox(
                            &mut self.pointer_precision,
                            tr(
                                lang,
                                "Enhance pointer precision",
                                "Tăng độ chính xác con trỏ",
                            ),
                        )
                        .changed()
                    {
                        os_changed = true;
                    }
                    ui.add_space(4.0);
                    if ui
                        .checkbox(
                            &mut self.scroll_one_screen,
                            tr(lang, "Scroll one screen at a time", "Cuộn cả trang mỗi nấc"),
                        )
                        .changed()
                    {
                        os_changed = true;
                    }
                });

                if os_changed {
                    self.apply_live_os_mouse_settings();
                }
            },
        );
    }

    fn render_fire_key_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        card_w: f32,
    ) {
        // Fire Key registers: 0x0124..0x012C; auxiliary burst bytecode region: 0x0130..0x01D7.
        adv_card(
            ui,
            pal,
            card_w,
            tr(lang, "Fire Key Setting", "Cài đặt Phím Bắn Nhanh"),
            Some("[UNFINISHED]"),
            tr(
                lang,
                "Burst count and interval save to onboard memory; auxiliary burst bytecode still needs stock-EXE verification.",
                "Số phát bắn và khoảng trễ được lưu vào bộ nhớ chuột; chuỗi phụ trợ vẫn cần kiểm chứng thêm.",
            ),
            |ui, inner_w| {
                let mut mode_changed = false;
                let pill_w = ((inner_w - 16.0) / 3.0).max(76.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (idx, label) in [
                        (0, tr(lang, "Mode 1", "Mức 1")),
                        (1, tr(lang, "Mode 2", "Mức 2")),
                        (2, tr(lang, "Mode 3", "Mức 3")),
                    ] {
                        if adv_pill(
                            ui,
                            pal,
                            theme,
                            self.fire_mode == idx,
                            label,
                            Vec2::new(pill_w, 28.0),
                        )
                        .clicked()
                            && self.fire_mode != idx
                        {
                            self.fire_mode = idx;
                            mode_changed = true;
                        }
                    }
                });

                if mode_changed {
                    let fk = self.profile.get_fire_key(self.fire_mode as u8);
                    self.fire_repeat = u32::from(fk.repeat_count).clamp(1, 20);
                    self.fire_interval = u32::from(fk.interval_ms).clamp(10, 255);
                }

                ui.add_space(10.0);
                let mut fire_dirty = false;
                let slider_w = (inner_w - 140.0).clamp(110.0, 220.0);
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = slider_w;
                    egui::Grid::new("adv_fire_grid")
                        .num_columns(2)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(tr(lang, "Repeat Count:", "Số lần bắn:"));
                            if ui
                                .add(egui::Slider::new(&mut self.fire_repeat, 1..=20))
                                .changed()
                            {
                                fire_dirty = true;
                            }
                            ui.end_row();

                            ui.label(tr(lang, "Interval (ms):", "Khoảng cách (ms):"));
                            if ui
                                .add(egui::Slider::new(&mut self.fire_interval, 10..=255))
                                .changed()
                            {
                                fire_dirty = true;
                            }
                            ui.end_row();
                        });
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
                    self.status_message = match lang {
                        Language::English => format!(
                            "Fire Key Mode {} set: {} shots @ {} ms. Click 'Flash to Mouse' to apply.",
                            self.fire_mode + 1,
                            self.fire_repeat,
                            self.fire_interval
                        ),
                        Language::Vietnamese => format!(
                            "Đã đặt Phím Bắn Nhanh Mức {}: {} lần @ {} ms. Bấm 'Nạp vào chuột' để áp dụng.",
                            self.fire_mode + 1,
                            self.fire_repeat,
                            self.fire_interval
                        ),
                    };
                }

                ui.add_space(8.0);
                adv_inset_panel(ui, pal, inner_w, |ui| {
                    if ui
                        .checkbox(
                            &mut self.fire_continuous,
                            tr(
                                lang,
                                "Hardware Fire Flag (Aux Slot 3)",
                                "Cờ bắn liên thanh phần cứng (Khe phụ 3)",
                            ),
                        )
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
            },
        );
    }
}
