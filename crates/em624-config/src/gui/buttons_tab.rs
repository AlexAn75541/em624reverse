use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy)]
pub struct MouseCardLayout {
    card_w: f32,
    card_h: f32,
    img_w: f32,
    img_h: f32,
    scale: f32,
    top_pad: f32,
}

fn compute_mouse_card_layout(max_card_w: f32, max_card_h: f32) -> MouseCardLayout {
    let mouse_aspect = 296.0 / 522.0;

    let inner_avail_w = (max_card_w - 100.0).max(120.0);
    let inner_avail_h = (max_card_h - 40.0).max(180.0);

    let (base_w, base_h) = if inner_avail_w / inner_avail_h > mouse_aspect {
        (inner_avail_h * mouse_aspect, inner_avail_h)
    } else {
        (inner_avail_w, inner_avail_w / mouse_aspect)
    };

    let img_w = base_w * 0.80;
    let img_h = base_h * 0.80;

    let scale = (img_h / 380.0).clamp(0.65, 1.25);
    let top_pad = 36.0 * scale;
    let bottom_pad = 20.0 * scale;
    let card_w = (img_w + 110.0 * scale).min(max_card_w);
    let card_h = (img_h + top_pad + bottom_pad).min(max_card_h);

    MouseCardLayout {
        card_w,
        card_h,
        img_w,
        img_h,
        scale,
        top_pad,
    }
}

impl Em624App {
    pub fn render_button_mode_tab(&mut self, ui: &mut egui::Ui, is_gaming: bool) {
        let pal = self.palette();
        let lang = self.config.language;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();

        let col1_w = (avail_w * 0.36).clamp(270.0, 390.0);
        let gap_x = 20.0;
        let max_photo_w = (avail_w - col1_w - gap_x - 20.0).clamp(240.0, 460.0);
        let max_photo_h = (avail_h - 16.0).clamp(260.0, 600.0);
        let photo_layout = compute_mouse_card_layout(max_photo_w, max_photo_h);

        let total_group_w = col1_w + gap_x + photo_layout.card_w;
        let left_margin = ((avail_w - total_group_w) * 0.5).max(8.0);
        let bindings_est_h = 462.0;
        let group_h = photo_layout.card_h.max(bindings_est_h);
        let top_margin = ((avail_h - group_h) * 0.5).max(6.0);
        let left_col_top_pad = ((group_h - bindings_est_h) * 0.5).max(0.0);
        let right_col_top_pad = ((group_h - photo_layout.card_h) * 0.5).max(0.0);

        ui.add_space(top_margin);

        ui.horizontal_top(|ui| {
            ui.add_space(left_margin);

            // Left Column: Button List
            ui.vertical(|ui| {
                ui.set_min_width(col1_w);
                ui.set_max_width(col1_w);
                ui.add_space(left_col_top_pad);
                ui.heading(if is_gaming {
                    Strings::game_mode_title(lang)
                } else {
                    Strings::office_mode_title(lang)
                });
                ui.label(
                    egui::RichText::new(Strings::select_key_hint(lang))
                        .small()
                        .color(Color32::from_rgb(140, 160, 190)),
                );
                ui.add_space(8.0);

                let buttons = if is_gaming {
                    self.profile.gaming_buttons.clone()
                } else {
                    self.profile.office_buttons.clone()
                };

                self.hovered_button = None;

                let display_order: [(usize, &'static str); 7] = match lang {
                    Language::English => [
                        (1, "[1] Left Click"),
                        (4, "[2] Right Click"),
                        (7, "[3] Middle Click"),
                        (5, "[4] Forward (Side 1)"),
                        (2, "[5] Backward (Side 2)"),
                        (6, "[6] DPI + (Top Front)"),
                        (9, "[7] DPI - (Top Back)"),
                    ],
                    Language::Vietnamese => [
                        (1, "[1] Chuột Trái"),
                        (4, "[2] Chuột Phải"),
                        (7, "[3] Con Lăn (Giữa)"),
                        (5, "[4] Tiến (Hông 1)"),
                        (2, "[5] Lùi (Hông 2)"),
                        (6, "[6] DPI + (Nút trên 1)"),
                        (9, "[7] DPI - (Nút trên 2)"),
                    ],
                };

                for (slot_idx, label) in display_order {
                    let desc = if let Some(b) = buttons.iter().find(|b| b.key_number == slot_idx as u8) {
                        Strings::format_binding_desc(&[b.key_type, b.param1, b.param2, b.param3], lang)
                    } else {
                        tr(lang, "Disabled", "Vô hiệu hóa").to_string()
                    };

                    let is_selected = self.selected_slot == slot_idx;
                    let is_being_edited = self.editing_slot == Some((slot_idx, is_gaming));

                    let bg_color = if is_being_edited {
                        Color32::from_rgb(0, 50, 70)
                    } else if is_selected {
                        Color32::from_rgb(25, 35, 50)
                    } else {
                        pal.card_bg
                    };

                    let border_col = if is_being_edited {
                        pal.accent
                    } else if is_selected {
                        Color32::from_rgb(0, 180, 230)
                    } else {
                        pal.card_border
                    };

                    let frame = egui::Frame::NONE
                        .fill(bg_color)
                        .stroke(Stroke::new(1.5_f32, border_col))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 7));

                    let response = frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label_col = if is_selected || is_being_edited {
                                pal.accent
                            } else {
                                pal.text_primary
                            };
                            ui.label(egui::RichText::new(label).strong().color(label_col));

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let desc_col = if is_selected {
                                    Color32::from_rgb(220, 240, 255)
                                } else {
                                    pal.text_secondary
                                };
                                ui.label(egui::RichText::new(&desc).small().color(desc_col));
                            });
                        });
                    });

                    let interact_rect = response.response.rect;
                    let row_resp = ui.interact(
                        interact_rect,
                        ui.scope_id().with(("btn_row", slot_idx, is_gaming)),
                        egui::Sense::click(),
                    );

                    if row_resp.hovered() {
                        self.hovered_button = Some(slot_idx);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }

                    if row_resp.double_clicked() {
                        self.selected_slot = slot_idx;
                        self.init_rebind_modal(slot_idx, is_gaming);
                    } else if row_resp.clicked() {
                        self.selected_slot = slot_idx;
                    }

                    ui.add_space(4.0);
                }

                ui.add_space(8.0);
                let sel_button_num = slot_idx_to_button_num(self.selected_slot);
                let change_btn_text = Strings::change_key_bind_btn(lang, sel_button_num);

                if ui
                    .add_sized(
                        [col1_w, 36.0],
                        egui::Button::new(
                            egui::RichText::new(change_btn_text)
                                .strong()
                                .color(Color32::BLACK),
                        )
                        .fill(pal.accent)
                        .corner_radius(6.0),
                    )
                    .on_hover_text(tr(
                        lang,
                        "Click to remap this physical mouse button using standard, media, macro, or keyboard hotkeys.",
                        "Nhấn để gán lại chức năng cho nút chuột này (chuột, phím đơn, tổ hợp, đa phương tiện hoặc macro).",
                    ))
                    .clicked()
                {
                    self.init_rebind_modal(self.selected_slot, is_gaming);
                }
                ui.add_space(6.0);
                self.render_mode_load_button(ui, is_gaming, Vec2::new(col1_w, 36.0));
            });

            ui.add_space(gap_x);

            // Right Column: Mouse Visual Map
            ui.vertical(|ui| {
                ui.set_min_width(photo_layout.card_w);
                ui.set_max_width(photo_layout.card_w);
                ui.add_space(right_col_top_pad);
                self.render_mouse_photo(ui, is_gaming, photo_layout);
            });

            ui.add_space(left_margin);
        });

        ui.add_space(top_margin);
    }

    pub fn render_mouse_photo(
        &mut self,
        ui: &mut egui::Ui,
        is_gaming: bool,
        layout: MouseCardLayout,
    ) {
        let lang = self.config.language;
        let pal = self.palette();
        let img_w = layout.img_w;
        let img_h = layout.img_h;
        let scale = layout.scale;
        let top_pad = layout.top_pad;
        let card_w = layout.card_w;
        let card_h = layout.card_h;

        let (rect, _response) =
            ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::hover());
        let painter = ui.painter_at(rect);

        painter.rect(
            rect,
            8.0,
            pal.card_bg,
            Stroke::new(1.0_f32, pal.card_border),
            egui::StrokeKind::Middle,
        );

        let img_center = Pos2::new(rect.center().x, rect.min.y + top_pad + img_h * 0.5);
        let img_rect = Rect::from_center_size(img_center, Vec2::new(img_w, img_h));

        if let Some(ref tex) = self.mouse_texture {
            let u_min = 148.0 / 600.0;
            let u_max = 444.0 / 600.0;
            let v_min = 40.0 / 600.0;
            let v_max = 562.0 / 600.0;
            painter.image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::new(u_min, v_min), Pos2::new(u_max, v_max)),
                Color32::WHITE,
            );
        }

        let img_min = img_rect.min;
        let w = img_rect.width();
        let h = img_rect.height();

        // Physical switch coordinates matching assets/damouse.png (148..444 x 40..562 crop).
        let pt_left = Pos2::new(img_min.x + 0.285 * w, img_min.y + 0.220 * h);
        let pt_right = Pos2::new(img_min.x + 0.685 * w, img_min.y + 0.220 * h);
        let pt_wheel = Pos2::new(img_min.x + 0.484 * w, img_min.y + 0.270 * h);
        let pt_fwd = Pos2::new(img_min.x + 0.075 * w, img_min.y + 0.380 * h);
        let pt_back = Pos2::new(img_min.x + 0.098 * w, img_min.y + 0.495 * h);
        let pt_dpi_plus = Pos2::new(img_min.x + 0.483 * w, img_min.y + 0.440 * h);
        let pt_dpi_minus = Pos2::new(img_min.x + 0.483 * w, img_min.y + 0.522 * h);

        let badge_left = Pos2::new(img_min.x - 24.0 * scale, pt_left.y - 10.0 * scale);
        let badge_right = Pos2::new(img_rect.max.x + 24.0 * scale, pt_right.y - 10.0 * scale);
        let badge_wheel = Pos2::new(pt_wheel.x, img_min.y - 14.0 * scale);
        let badge_fwd = Pos2::new(img_min.x - 24.0 * scale, pt_fwd.y - 4.0 * scale);
        let badge_back = Pos2::new(img_min.x - 24.0 * scale, pt_back.y + 8.0 * scale);
        let badge_dpi_plus = Pos2::new(img_rect.max.x + 24.0 * scale, pt_dpi_plus.y - 8.0 * scale);
        let badge_dpi_minus =
            Pos2::new(img_rect.max.x + 24.0 * scale, pt_dpi_minus.y + 10.0 * scale);

        let anchors: [(u8, usize, Pos2, Pos2); 7] = [
            (1, 1, badge_left, pt_left),
            (2, 4, badge_right, pt_right),
            (3, 7, badge_wheel, pt_wheel),
            (4, 5, badge_fwd, pt_fwd),
            (5, 2, badge_back, pt_back),
            (6, 6, badge_dpi_plus, pt_dpi_plus),
            (7, 9, badge_dpi_minus, pt_dpi_minus),
        ];

        let mut selected_only_slot = None;
        let mut dbl_clicked_slot = None;

        for (btn_num, slot_idx, badge_pos, physical_pos) in &anchors {
            let is_hovered = self.hovered_button == Some(*slot_idx);
            let is_selected = self.selected_slot == *slot_idx;

            let radius = if is_hovered || is_selected {
                14.0 * scale
            } else {
                11.0 * scale
            };

            let badge_rect = Rect::from_center_size(*badge_pos, Vec2::splat(radius * 2.0));
            let switch_rect = Rect::from_center_size(*physical_pos, Vec2::splat(18.0 * scale));

            let badge_resp = ui.interact(
                badge_rect,
                ui.scope_id().with(("mouse_badge", *slot_idx, is_gaming)),
                egui::Sense::click(),
            );
            let switch_resp = ui.interact(
                switch_rect,
                ui.scope_id().with(("mouse_switch", *slot_idx, is_gaming)),
                egui::Sense::click(),
            );

            let is_pointer_over = badge_resp.hovered() || switch_resp.hovered();
            if badge_resp.double_clicked() || switch_resp.double_clicked() {
                dbl_clicked_slot = Some(*slot_idx);
            } else if badge_resp.clicked() || switch_resp.clicked() {
                selected_only_slot = Some(*slot_idx);
            }

            if is_pointer_over {
                self.hovered_button = Some(*slot_idx);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);

                let b = if is_gaming {
                    &self.profile.gaming_buttons[slot_idx - 1]
                } else {
                    &self.profile.office_buttons[slot_idx - 1]
                };
                let binding_text =
                    Strings::format_binding_desc(&[b.key_type, b.param1, b.param2, b.param3], lang);
                egui::Tooltip::always_open(
                    ui.ctx().clone(),
                    ui.layer_id(),
                    ui.scope_id().with(("switch_tip", slot_idx)),
                    egui::PopupAnchor::Pointer,
                )
                .show(|ui| {
                    ui.label(
                        egui::RichText::new(match lang {
                            Language::English => format!("Switch {}: {}", btn_num, binding_text),
                            Language::Vietnamese => format!("Nút {}: {}", btn_num, binding_text),
                        })
                        .strong()
                        .color(Color32::from_rgb(0, 242, 254)),
                    );
                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            "Hardware: Huano Blue Shell 50M Click Rated",
                            "Phần cứng: Switch Huano Blue Shell 50 triệu lần nhấn",
                        ))
                        .small()
                        .color(Color32::from_rgb(140, 160, 190)),
                    );
                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            "Click to select, double-click to remap",
                            "Nhấn để chọn, nhấp đúp để gán lại phím",
                        ))
                        .small()
                        .color(Color32::from_rgb(46, 213, 115)),
                    );
                });
            }

            let (fill_col, text_col, stroke_col, leader_col, dot_col) = if is_selected {
                (
                    Color32::from_rgb(0, 242, 254),
                    Color32::BLACK,
                    Color32::WHITE,
                    Color32::from_rgb(0, 242, 254),
                    Color32::from_rgb(0, 242, 254),
                )
            } else if is_hovered {
                (
                    Color32::from_rgb(0, 180, 230),
                    Color32::BLACK,
                    Color32::WHITE,
                    Color32::from_rgb(0, 180, 230),
                    Color32::from_rgb(0, 242, 254),
                )
            } else {
                (
                    Color32::from_rgb(20, 25, 35),
                    Color32::from_rgb(180, 200, 230),
                    Color32::from_rgb(60, 80, 110),
                    Color32::from_rgba_premultiplied(80, 100, 130, 160),
                    Color32::from_rgb(90, 110, 140),
                )
            };

            painter.line_segment(
                [*badge_pos, *physical_pos],
                Stroke::new(1.2 * scale, leader_col),
            );
            painter.circle_filled(
                *physical_pos,
                (if is_selected || is_hovered { 4.5 } else { 3.0 }) * scale,
                dot_col,
            );

            if is_selected {
                painter.circle_stroke(
                    *badge_pos,
                    radius + 4.0 * scale,
                    Stroke::new(2.0_f32, Color32::from_rgb(0, 180, 230)),
                );
            }

            painter.circle_filled(*badge_pos, radius, fill_col);
            painter.circle_stroke(*badge_pos, radius, Stroke::new(1.5_f32, stroke_col));

            painter.text(
                *badge_pos,
                egui::Align2::CENTER_CENTER,
                btn_num.to_string(),
                egui::FontId::proportional(12.0 * scale),
                text_col,
            );
        }

        if let Some(slot) = dbl_clicked_slot {
            self.selected_slot = slot;
            self.init_rebind_modal(slot, is_gaming);
        } else if let Some(slot) = selected_only_slot {
            self.selected_slot = slot;
        }
    }
}

pub fn slot_idx_to_button_num(slot_idx: usize) -> u8 {
    match slot_idx {
        1 => 1,
        4 => 2,
        7 => 3,
        5 => 4,
        2 => 5,
        6 => 6,
        9 => 7,
        other => other as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_slots_to_relative_button_numbers_1_to_7() {
        let mapped: Vec<u8> = [1, 4, 7, 5, 2, 6, 9]
            .into_iter()
            .map(slot_idx_to_button_num)
            .collect();
        assert_eq!(mapped, vec![1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn dailyuse_gaming_buttons_match_stock_exe_screenshot() {
        let baseline = include_bytes!("../../../../exampleProfiles/DailyUse.bin");
        let profile = em624_driver::profile::MouseProfile::from_bytes(baseline).unwrap();
        let descs: Vec<(u8, String)> = [1usize, 4, 7, 5, 2, 6, 9]
            .into_iter()
            .map(|slot_idx| {
                let b = &profile.gaming_buttons[slot_idx - 1];
                (
                    slot_idx_to_button_num(slot_idx),
                    Strings::format_binding_desc(
                        &[b.key_type, b.param1, b.param2, b.param3],
                        Language::English,
                    ),
                )
            })
            .collect();
        assert_eq!(
            descs,
            vec![
                (1, "Left Click".to_string()),
                (2, "Right Click".to_string()),
                (3, "Middle Click".to_string()),
                (4, "Key: Win+D".to_string()),
                (5, "Key: Shift+Win+S".to_string()),
                (6, "Office Mode Switch".to_string()),
                (7, "LED ON/OFF Toggle".to_string()),
            ]
        );
    }

    #[test]
    fn formats_stock_opcodes_without_raw_hex_ui() {
        let cases = [
            ([0x09, 0x00, 0x00, 0x00], "DPI Loop (Cycle All)"),
            ([0x09, 0x01, 0x00, 0x00], "DPI +"),
            ([0x09, 0x02, 0x00, 0x00], "DPI -"),
            ([0x07, 0x80, 0x00, 0x00], "Office Mode Switch"),
            ([0x07, 0x81, 0x00, 0x00], "Gaming Mode Switch"),
            ([0x07, 0x00, 0x00, 0x00], "Mode Cycle"),
            ([0x08, 0x00, 0x00, 0x00], "LED ON/OFF Toggle"),
            ([0x0e, 0x00, 0x00, 0x00], "LED Mode Switch"),
        ];
        for (bytes, expected) in cases {
            let text = Strings::format_binding_desc(&bytes, Language::English);
            assert_eq!(text, expected);
            assert!(!text.contains("0x"));
        }
    }
}
