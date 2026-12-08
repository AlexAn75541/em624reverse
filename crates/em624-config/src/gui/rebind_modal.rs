use super::buttons_tab::slot_idx_to_button_num;
use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use eframe::egui::{self, Color32, Vec2};
use em624_driver::macro_engine::pack_macros_to_profile;
use em624_driver::profile::format_hid_key_name;

impl Em624App {
    pub fn init_rebind_modal(&mut self, slot_idx: usize, is_gaming: bool) {
        let base_off = if is_gaming { 0x00f1 } else { 0x00c0 };
        let off = base_off + (slot_idx - 1) * 4;
        self.editing_slot = Some((slot_idx, is_gaming));
        let mut cur = [0u8; 4];
        cur.copy_from_slice(&self.profile.raw[off..off + 4]);
        self.rebind_candidate = Some(cur);
        self.log_debug(&format!(
            "[UI_REBIND_OPEN] mode={} slot={} @0x{:04X} cur={:02X?}",
            if is_gaming { "Gaming" } else { "Office" },
            slot_idx,
            off,
            cur
        ));

        let ktype = cur[0];
        let p1 = cur[1];
        let p2 = cur[2];

        match ktype {
            0x01 => {
                self.rebind_category = 0;
            }
            0x02 => {
                if p1 == 0 {
                    self.rebind_category = 1;
                    self.rebind_key_code = p2;
                    self.rebind_modifiers = 0;
                    self.rebind_subtab = match p2 {
                        0x04..=0x1d => 0,
                        0x1e..=0x27 => 1,
                        0x54..=0x63 => 2,
                        0x3a..=0x45 => 3,
                        0x49..=0x53 => 4,
                        _ => 5,
                    };
                } else {
                    self.rebind_category = 2;
                    self.rebind_key_code = p2;
                    self.rebind_modifiers = p1;
                }
            }
            0x06 | 0x07 | 0x08 | 0x09 | 0x0a | 0x0e => {
                self.rebind_category = 3;
            }
            0x03 => match (p1, p2) {
                (0x23, 0x02)
                | (0x02, 0x23)
                | (0x27, 0x02)
                | (0x02, 0x27)
                | (0x24, 0x02)
                | (0x02, 0x24)
                | (0x25, 0x02)
                | (0x02, 0x25)
                | (0x8a, 0x01)
                | (0x01, 0x8a)
                | (0x92, 0x01)
                | (0x01, 0x92)
                | (0x94, 0x01)
                | (0x01, 0x94)
                | (0x00, 0x81)
                | (0x00, 0x82)
                | (0x00, 0x83)
                | (0x00, 0x84)
                | (0x00, 0x92)
                | (0x00, 0x94)
                | (0x00, 0x8a) => {
                    self.rebind_category = 5;
                }
                _ => {
                    self.rebind_category = 4;
                }
            },
            0x05 | 0x10 => {
                self.rebind_category = 7;
            }
            _ => {
                self.rebind_category = 0;
            }
        }
    }

    pub fn render_rebind_modal(&mut self, ctx: &egui::Context, slot_idx: usize, is_gaming: bool) {
        let mut close_modal = false;
        let mut apply_binding = false;
        let lang = self.config.language;
        let btn_num = slot_idx_to_button_num(slot_idx);
        let mode_label = if is_gaming {
            Strings::game_mode_title(lang)
        } else {
            Strings::office_mode_title(lang)
        };
        let title = Strings::rebind_title(lang, btn_num, mode_label);

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(460.0);

                // Mode button tables: 0x00C0 (Office) and 0x00F1 (Gaming).
                ui.label(
                    egui::RichText::new(tr(
                        lang,
                        "Hardware bindings write to the active mode table unless sync-both is checked.",
                        "Phím gán sẽ lưu vào chế độ hiện tại trừ khi chọn đồng bộ cả hai chế độ.",
                    ))
                    .small()
                    .color(Color32::from_rgb(140, 180, 230)),
                );
                ui.checkbox(
                    &mut self.rebind_sync_both_modes,
                    tr(
                        lang,
                        "Sync binding to both Gaming & Office modes",
                        "Đồng bộ phím gán cho cả Chế độ Game & Văn phòng",
                    ),
                );
                ui.add_space(4.0);

                ui.label(
                    egui::RichText::new(Strings::step1_cat(lang))
                        .strong()
                        .color(Color32::from_rgb(0, 242, 254)),
                );
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.rebind_category, 0, tr(lang, "Mouse", "Chuột"));
                    ui.selectable_value(
                        &mut self.rebind_category,
                        1,
                        tr(lang, "Keyboard (Single)", "Bàn phím (Đơn)"),
                    );
                    ui.selectable_value(
                        &mut self.rebind_category,
                        2,
                        tr(lang, "Shortcut (Combo)", "Phím tắt (Tổ hợp)"),
                    );
                    ui.selectable_value(
                        &mut self.rebind_category,
                        3,
                        tr(lang, "DPI / Special", "DPI / Đặc biệt"),
                    );
                    ui.selectable_value(
                        &mut self.rebind_category,
                        4,
                        tr(lang, "Media", "Đa phương tiện"),
                    );
                    ui.selectable_value(
                        &mut self.rebind_category,
                        5,
                        tr(lang, "Productivity", "Tiện ích"),
                    );
                    ui.selectable_value(&mut self.rebind_category, 7, "Macro");
                    ui.selectable_value(
                        &mut self.rebind_category,
                        6,
                        tr(lang, "Disable", "Vô hiệu hóa"),
                    );
                });

                ui.separator();

                ui.label(
                    egui::RichText::new(Strings::step2_key(lang))
                        .strong()
                        .color(Color32::from_rgb(0, 242, 254)),
                );
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| match self.rebind_category {
                        0 => self.render_category_mouse(ui, lang),
                        1 => self.render_category_single_key(ui, lang),
                        2 => self.render_category_shortcut(ui, lang),
                        3 => self.render_category_special(ui, lang),
                        4 => self.render_category_media(ui, lang),
                        5 => self.render_category_productivity(ui, lang),
                        7 => self.render_category_macro(ui, lang),
                        _ => {
                            self.rebind_candidate = Some([0x00, 0x00, 0x00, 0x00]);
                            ui.label(tr(
                                lang,
                                "This button will be disabled (no action).",
                                "Nút này sẽ bị vô hiệu hóa (không có tác dụng).",
                            ));
                        }
                    });

                ui.separator();

                let preview_text = if let Some(bytes) = &self.rebind_candidate {
                    Strings::format_binding_desc(bytes, lang)
                } else {
                    tr(lang, "None", "Trống").to_string()
                };

                ui.horizontal(|ui| {
                    ui.label(tr(lang, "New Assignment:", "Gán mới:"));
                    ui.label(
                        egui::RichText::new(preview_text)
                            .strong()
                            .color(Color32::from_rgb(0, 242, 254)),
                    );
                });

                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [160.0, 30.0],
                            egui::Button::new(
                                egui::RichText::new(Strings::done_btn(lang))
                                    .strong()
                                    .color(Color32::BLACK),
                            )
                            .fill(Color32::from_rgb(0, 242, 254)),
                        )
                        .clicked()
                    {
                        apply_binding = true;
                    }

                    if ui
                        .add_sized(
                            [100.0, 30.0],
                            egui::Button::new(Strings::cancel_btn(lang)),
                        )
                        .clicked()
                    {
                        close_modal = true;
                    }
                });
            });

        if apply_binding {
            if let Some(binding) = self.rebind_candidate {
                if binding[0] == 0x10 {
                    let _ = pack_macros_to_profile(&self.macro_bank, &mut self.profile.raw);
                    self.log_macro_budget("bind_macro");
                }
                if self.rebind_sync_both_modes {
                    self.profile.set_button_binding(slot_idx - 1, binding);
                } else {
                    self.profile
                        .set_mode_button_binding(is_gaming, slot_idx - 1, binding);
                }
                self.save_to_cached_profile();
                let desc = Strings::format_binding_desc(&binding, lang);
                let mode_tag = if self.rebind_sync_both_modes {
                    tr(lang, "Both Modes", "Cả 2 chế độ")
                } else if is_gaming {
                    tr(lang, "Gaming", "Game")
                } else {
                    tr(lang, "Office", "Văn phòng")
                };
                self.log_debug(&format!(
                    "[REBIND_APPLY] mode={} both={} btn={} slot={} bytes={:02X?} desc='{}'",
                    if is_gaming { "Gaming" } else { "Office" },
                    self.rebind_sync_both_modes,
                    btn_num,
                    slot_idx,
                    binding,
                    desc
                ));
                let summary = match lang {
                    Language::English => format!("Button {} ({}) -> '{}'", btn_num, mode_tag, desc),
                    Language::Vietnamese => format!("Nút {} ({}) -> '{}'", btn_num, mode_tag, desc),
                };
                self.dispatch_keybind_sync(binding[0] == 0x10, &summary);
            }
            self.editing_slot = None;
        } else if close_modal {
            self.log_debug(&format!("[REBIND_CANCEL] btn={btn_num} slot={slot_idx}"));
            self.editing_slot = None;
        }
    }

    fn render_category_mouse(&mut self, ui: &mut egui::Ui, lang: Language) {
        ui.label(tr(
            lang,
            "Standard mouse buttons:",
            "Các nút chuột tiêu chuẩn:",
        ));
        ui.add_space(4.0);

        let options = [
            (
                tr(lang, "Left Click", "Chuột Trái"),
                [0x01, 0x01, 0x00, 0x00],
            ),
            (
                tr(lang, "Right Click", "Chuột Phải"),
                [0x01, 0x02, 0x00, 0x00],
            ),
            (
                tr(lang, "Middle Click", "Chuột Giữa"),
                [0x01, 0x04, 0x00, 0x00],
            ),
            (
                tr(lang, "Forward (Browser Side 1)", "Tiến (Nút hông 1)"),
                [0x01, 0x10, 0x00, 0x00],
            ),
            (
                tr(lang, "Backward (Browser Side 2)", "Lùi (Nút hông 2)"),
                [0x01, 0x08, 0x00, 0x00],
            ),
            (
                tr(lang, "Double Click (Left x2)", "Nhấn đúp (Trái x2)"),
                [0x06, 0x01, 0x02, 0x1e],
            ),
            (tr(lang, "Scroll Up", "Cuộn Lên"), [0x01, 0x00, 0x01, 0x00]),
            (
                tr(lang, "Scroll Down", "Cuộn Xuống"),
                [0x01, 0x00, 0xff, 0x00],
            ),
        ];

        for (label, bytes) in options {
            let is_cur = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_cur, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_single_key(&mut self, ui: &mut egui::Ui, lang: Language) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.rebind_subtab, 0, tr(lang, "Letters", "Chữ cái"));
            ui.selectable_value(&mut self.rebind_subtab, 1, tr(lang, "Numbers", "Chữ số"));
            ui.selectable_value(
                &mut self.rebind_subtab,
                2,
                tr(lang, "Numpad", "Bàn phím số"),
            );
            ui.selectable_value(&mut self.rebind_subtab, 3, "F1..F12");
            ui.selectable_value(
                &mut self.rebind_subtab,
                4,
                tr(lang, "Navigation", "Điều hướng"),
            );
            ui.selectable_value(&mut self.rebind_subtab, 5, tr(lang, "Symbols", "Ký hiệu"));
        });
        ui.separator();

        match self.rebind_subtab {
            0 => {
                ui.horizontal_wrapped(|ui| {
                    for code in 0x04..=0x1d {
                        let name = format_hid_key_name(code);
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([32.0, 26.0], egui::Button::selectable(is_sel, name))
                            .clicked()
                        {
                            self.rebind_candidate = Some([0x02, 0x00, code, 0x00]);
                            self.rebind_key_code = code;
                        }
                    }
                });
            }
            1 => {
                ui.horizontal_wrapped(|ui| {
                    for code in 0x1e..=0x27 {
                        let name = format_hid_key_name(code);
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([36.0, 28.0], egui::Button::selectable(is_sel, name))
                            .clicked()
                        {
                            self.rebind_candidate = Some([0x02, 0x00, code, 0x00]);
                            self.rebind_key_code = code;
                        }
                    }
                });
            }
            2 => {
                ui.label(tr(
                    lang,
                    "Full Numpad keys (dedicated scancodes):",
                    "Phím bàn phím số Numpad (mã riêng biệt):",
                ));
                ui.add_space(4.0);
                let numpad_keys = [
                    (0x59, "Num 1"),
                    (0x5a, "Num 2"),
                    (0x5b, "Num 3"),
                    (0x5c, "Num 4"),
                    (0x5d, "Num 5"),
                    (0x5e, "Num 6"),
                    (0x5f, "Num 7"),
                    (0x60, "Num 8"),
                    (0x61, "Num 9"),
                    (0x62, "Num 0"),
                    (0x57, "Num +"),
                    (0x56, "Num -"),
                    (0x55, "Num *"),
                    (0x54, "Num /"),
                    (0x58, "Num Enter"),
                    (0x63, "Num ."),
                    (0x53, "Num Lock"),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (code, label) in numpad_keys {
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([72.0, 28.0], egui::Button::selectable(is_sel, label))
                            .clicked()
                        {
                            self.rebind_candidate = Some([0x02, 0x00, code, 0x00]);
                            self.rebind_key_code = code;
                        }
                    }
                });
            }
            3 => {
                ui.horizontal_wrapped(|ui| {
                    for code in 0x3a..=0x45 {
                        let name = format_hid_key_name(code);
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([42.0, 28.0], egui::Button::selectable(is_sel, name))
                            .clicked()
                        {
                            self.rebind_candidate = Some([0x02, 0x00, code, 0x00]);
                            self.rebind_key_code = code;
                        }
                    }
                });
            }
            4 => {
                let nav_keys = [
                    (0x4b, "Page Up"),
                    (0x4e, "Page Down"),
                    (0x4a, "Home"),
                    (0x4d, "End"),
                    (0x49, "Insert"),
                    (0x4c, "Delete"),
                    (0x52, tr(lang, "Up Arrow", "Mũi tên Lên")),
                    (0x51, tr(lang, "Down Arrow", "Mũi tên Xuống")),
                    (0x50, tr(lang, "Left Arrow", "Mũi tên Trái")),
                    (0x4f, tr(lang, "Right Arrow", "Mũi tên Phải")),
                    (0x28, "Enter"),
                    (0x29, "Esc"),
                    (0x2c, tr(lang, "Space", "Phím Cách")),
                    (0x2b, "Tab"),
                    (0x2a, "Backspace"),
                    (0x39, "Caps Lock"),
                    (0x46, "Print Screen"),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (code, label) in nav_keys {
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([92.0, 28.0], egui::Button::selectable(is_sel, label))
                            .clicked()
                        {
                            self.rebind_candidate = Some([0x02, 0x00, code, 0x00]);
                            self.rebind_key_code = code;
                        }
                    }
                });
            }
            _ => {
                let sym_keys = [
                    (0x2d, tr(lang, "- Minus", "- Dấu trừ")),
                    (0x2e, tr(lang, "= Equals", "= Dấu bằng")),
                    (0x2f, tr(lang, "[ Left Bracket", "[ Ngoặc mở")),
                    (0x30, tr(lang, "] Right Bracket", "] Ngoặc đóng")),
                    (0x31, tr(lang, "\\ Backslash", "\\ Gạch chéo ngược")),
                    (0x33, tr(lang, "; Semicolon", "; Chấm phẩy")),
                    (0x34, tr(lang, "' Quote", "' Nháy đơn")),
                    (0x35, tr(lang, "` Grave", "` Dấu huyền")),
                    (0x36, tr(lang, ", Comma", ", Dấu phẩy")),
                    (0x37, tr(lang, ". Period", ". Dấu chấm")),
                    (0x38, tr(lang, "/ Slash", "/ Gạch chéo")),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (code, label) in sym_keys {
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([122.0, 28.0], egui::Button::selectable(is_sel, label))
                            .clicked()
                        {
                            self.rebind_candidate = Some([0x02, 0x00, code, 0x00]);
                            self.rebind_key_code = code;
                        }
                    }
                });
            }
        }
    }

    fn render_category_shortcut(&mut self, ui: &mut egui::Ui, lang: Language) {
        ui.label(tr(lang, "Select modifier keys:", "Chọn phím bổ trợ:"));
        ui.horizontal(|ui| {
            let mut ctrl = (self.rebind_modifiers & 0x01) != 0;
            if ui.checkbox(&mut ctrl, "Ctrl").changed() {
                if ctrl {
                    self.rebind_modifiers |= 0x01;
                } else {
                    self.rebind_modifiers &= !0x01;
                }
            }

            let mut shift = (self.rebind_modifiers & 0x02) != 0;
            if ui.checkbox(&mut shift, "Shift").changed() {
                if shift {
                    self.rebind_modifiers |= 0x02;
                } else {
                    self.rebind_modifiers &= !0x02;
                }
            }

            let mut alt = (self.rebind_modifiers & 0x04) != 0;
            if ui.checkbox(&mut alt, "Alt").changed() {
                if alt {
                    self.rebind_modifiers |= 0x04;
                } else {
                    self.rebind_modifiers &= !0x04;
                }
            }

            let mut win = (self.rebind_modifiers & 0x08) != 0;
            if ui.checkbox(&mut win, "Win").changed() {
                if win {
                    self.rebind_modifiers |= 0x08;
                } else {
                    self.rebind_modifiers &= !0x08;
                }
            }
        });

        ui.add_space(6.0);
        ui.label(tr(lang, "Select target key:", "Chọn phím đích:"));
        egui::ComboBox::from_label("")
            .selected_text(format_hid_key_name(self.rebind_key_code))
            .show_ui(ui, |ui| {
                for code in 0x04..=0x1d {
                    ui.selectable_value(&mut self.rebind_key_code, code, format_hid_key_name(code));
                }
                for code in 0x1e..=0x27 {
                    ui.selectable_value(&mut self.rebind_key_code, code, format_hid_key_name(code));
                }
                for code in 0x3a..=0x45 {
                    ui.selectable_value(&mut self.rebind_key_code, code, format_hid_key_name(code));
                }
                for code in [0x28, 0x29, 0x2c, 0x2b, 0x2a, 0x4b, 0x4e, 0x4a, 0x4d] {
                    ui.selectable_value(&mut self.rebind_key_code, code, format_hid_key_name(code));
                }
            });

        self.rebind_candidate = Some([0x02, self.rebind_modifiers, self.rebind_key_code, 0x00]);
    }

    fn render_category_special(&mut self, ui: &mut egui::Ui, lang: Language) {
        let specials = [
            (
                tr(lang, "DPI Loop (Cycle All)", "Xoay vòng DPI"),
                [0x09, 0x00, 0x00, 0x00],
            ),
            ("DPI +", [0x09, 0x01, 0x00, 0x00]),
            ("DPI -", [0x09, 0x02, 0x00, 0x00]),
            (
                tr(lang, "Fire Key (Rapid Burst)", "Phím Bắn Nhanh (Fire Key)"),
                [0x06, 0x92, 0x00, 0x1e],
            ),
            (
                tr(lang, "Office Mode Switch", "Chuyển Chế độ Văn phòng"),
                [0x07, 0x80, 0x00, 0x00],
            ),
            (
                tr(lang, "Game Mode Switch", "Chuyển Chế độ Game"),
                [0x07, 0x81, 0x00, 0x00],
            ),
            (
                tr(lang, "Mode Cycle", "Xoay vòng Chế độ"),
                [0x07, 0x00, 0x00, 0x00],
            ),
            (
                tr(lang, "LED ON/OFF Toggle", "Bật/Tắt Đèn LED"),
                [0x08, 0x00, 0x00, 0x00],
            ),
            (
                tr(lang, "LED Mode Switch", "Đổi chế độ LED"),
                [0x0e, 0x00, 0x00, 0x00],
            ),
        ];

        for (label, bytes) in specials {
            let is_sel = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_sel, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_media(&mut self, ui: &mut egui::Ui, lang: Language) {
        let media = [
            (
                tr(lang, "Play / Pause", "Phát / Tạm dừng"),
                [0x03, 0x00, 0xcd, 0x00],
            ),
            (
                tr(lang, "Next Track", "Bài tiếp theo"),
                [0x03, 0x00, 0xb5, 0x00],
            ),
            (
                tr(lang, "Previous Track", "Bài trước"),
                [0x03, 0x00, 0xb6, 0x00],
            ),
            (tr(lang, "Stop", "Dừng phát"), [0x03, 0x00, 0xb7, 0x00]),
            (
                tr(lang, "Volume +", "Tăng âm lượng"),
                [0x03, 0x00, 0xe9, 0x00],
            ),
            (
                tr(lang, "Volume -", "Giảm âm lượng"),
                [0x03, 0x00, 0xea, 0x00],
            ),
            (tr(lang, "Mute", "Tắt tiếng"), [0x03, 0x00, 0xe2, 0x00]),
            (
                tr(lang, "Media Player", "Trình phát nhạc"),
                [0x03, 0x01, 0x83, 0x00],
            ),
        ];

        for (label, bytes) in media {
            let is_sel = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_sel, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_productivity(&mut self, ui: &mut egui::Ui, lang: Language) {
        let prod = [
            (
                tr(lang, "Desktop (Win+D)", "Màn hình chính (Win+D)"),
                [0x02, 0x08, 0x07, 0x00],
            ),
            (
                tr(lang, "Snip (Shift+Win+S)", "Chụp màn hình (Shift+Win+S)"),
                [0x02, 0x0a, 0x16, 0x00],
            ),
            (tr(lang, "Calculator", "Máy tính"), [0x03, 0x01, 0x92, 0x00]),
            (
                tr(lang, "My Computer", "Máy tính của tôi"),
                [0x03, 0x01, 0x94, 0x00],
            ),
            (
                tr(lang, "Email Client", "Ứng dụng Thư"),
                [0x03, 0x01, 0x8a, 0x00],
            ),
            (
                tr(lang, "Web Back", "Trình duyệt: Quay lại"),
                [0x03, 0x02, 0x24, 0x00],
            ),
            (
                tr(lang, "Web Forward", "Trình duyệt: Tiến tới"),
                [0x03, 0x02, 0x25, 0x00],
            ),
            (
                tr(lang, "Web Home", "Trình duyệt: Trang chủ"),
                [0x03, 0x02, 0x23, 0x00],
            ),
            (
                tr(lang, "Web Refresh", "Trình duyệt: Tải lại"),
                [0x03, 0x02, 0x27, 0x00],
            ),
            (
                tr(lang, "LED Mode Cycle", "Xoay vòng chế độ LED"),
                [0x0e, 0x00, 0x00, 0x00],
            ),
            (
                tr(lang, "LED ON/OFF Toggle", "Bật/Tắt Đèn LED"),
                [0x08, 0x00, 0x00, 0x00],
            ),
        ];

        for (label, bytes) in prod {
            let is_sel = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_sel, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_macro(&mut self, ui: &mut egui::Ui, lang: Language) {
        // Packs macros into EEPROM 0x01F0..0x03EF and writes [0x10, hi, lo, 0x00] button record.
        ui.label(
            egui::RichText::new(tr(
                lang,
                "Select a macro from Macro Manager:",
                "Chọn một macro từ Quản lý Macro:",
            ))
            .small(),
        );
        ui.add_space(6.0);
        if self.macro_bank.macros.is_empty() {
            ui.label(
                egui::RichText::new(tr(
                    lang,
                    "No macros in Macro Manager yet. Go to Macro Manager tab to create one.",
                    "Chưa có macro nào. Hãy vào mục Quản lý Macro để tạo mới.",
                ))
                .color(Color32::from_rgb(255, 180, 0)),
            );
            return;
        }

        let mut scratch = self.profile.raw.clone();
        match pack_macros_to_profile(&self.macro_bank, &mut scratch) {
            Ok(placements) => {
                for (idx, off, len) in placements {
                    let macro_item = &self.macro_bank.macros[idx];
                    let [hi, lo] = off.to_be_bytes();
                    let target = [0x10, hi, lo, 0x00];
                    let is_selected = self.rebind_candidate == Some(target);
                    // EEPROM byte offset: off
                    let label = match lang {
                        Language::English => format!(
                            "Macro #{}: {} ({} steps, {}B)",
                            idx + 1,
                            macro_item.name,
                            macro_item.actions.len(),
                            len
                        ),
                        Language::Vietnamese => format!(
                            "Macro #{}: {} ({} bước, {}B)",
                            idx + 1,
                            macro_item.name,
                            macro_item.actions.len(),
                            len
                        ),
                    };
                    if ui.selectable_label(is_selected, label).clicked() {
                        self.rebind_candidate = Some(target);
                    }
                }
            }
            Err(e) => {
                let err_text = match lang {
                    Language::English => {
                        format!("Cannot pack macros into 512B onboard memory: {e}")
                    }
                    Language::Vietnamese => {
                        format!("Không thể đóng gói macro vào bộ nhớ 512B trên chuột: {e}")
                    }
                };
                ui.label(egui::RichText::new(err_text).color(Color32::from_rgb(255, 71, 87)));
            }
        }
    }
}
