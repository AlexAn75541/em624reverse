use super::buttons_tab::{format_binding_desc, slot_idx_to_button_num};
use super::Em624App;
use crate::i18n::Strings;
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
            0x06 | 0x08 | 0x09 => {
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
            0x07 | 0x0a => {
                self.rebind_category = 5;
            }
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
        let btn_num = slot_idx_to_button_num(slot_idx);
        let mode_label = if is_gaming {
            Strings::game_mode_title(self.config.language)
        } else {
            Strings::office_mode_title(self.config.language)
        };
        let title = Strings::rebind_title(self.config.language, btn_num, mode_label);

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(460.0);

                ui.label(
                    egui::RichText::new(
                        "Hardware bindings write to active mode table (0x00C0 Office or 0x00F1 Gaming) unless sync-both is checked.",
                    )
                    .small()
                    .color(Color32::from_rgb(140, 180, 230)),
                );
                ui.checkbox(
                    &mut self.rebind_sync_both_modes,
                    "Sync binding to both Gaming & Office modes",
                );
                ui.add_space(4.0);

                ui.label(
                    egui::RichText::new(Strings::step1_cat(self.config.language))
                        .strong()
                        .color(Color32::from_rgb(0, 242, 254)),
                );
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.rebind_category, 0, "Mouse");
                    ui.selectable_value(&mut self.rebind_category, 1, "Keyboard (Single)");
                    ui.selectable_value(&mut self.rebind_category, 2, "Shortcut (Combo)");
                    ui.selectable_value(&mut self.rebind_category, 3, "DPI / Special");
                    ui.selectable_value(&mut self.rebind_category, 4, "Media");
                    ui.selectable_value(&mut self.rebind_category, 5, "Productivity");
                    ui.selectable_value(&mut self.rebind_category, 7, "Macro");
                    ui.selectable_value(&mut self.rebind_category, 6, "Disable");
                });

                ui.separator();

                ui.label(
                    egui::RichText::new(Strings::step2_key(self.config.language))
                        .strong()
                        .color(Color32::from_rgb(0, 242, 254)),
                );
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| match self.rebind_category {
                        0 => self.render_category_mouse(ui),
                        1 => self.render_category_single_key(ui),
                        2 => self.render_category_shortcut(ui),
                        3 => self.render_category_special(ui),
                        4 => self.render_category_media(ui),
                        5 => self.render_category_productivity(ui),
                        7 => self.render_category_macro(ui),
                        _ => {
                            self.rebind_candidate = Some([0x00, 0x00, 0x00, 0x00]);
                            ui.label("This button will be disabled (no action).");
                        }
                    });

                ui.separator();

                let preview_text = if let Some(bytes) = &self.rebind_candidate {
                    format_binding_desc(bytes)
                } else {
                    "None".to_string()
                };

                ui.horizontal(|ui| {
                    ui.label("New Assignment:");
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
                                egui::RichText::new(Strings::done_btn(self.config.language))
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
                            egui::Button::new(Strings::cancel_btn(self.config.language)),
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
                }
                if self.rebind_sync_both_modes {
                    self.profile.set_button_binding(slot_idx - 1, binding);
                } else {
                    self.profile
                        .set_mode_button_binding(is_gaming, slot_idx - 1, binding);
                }
                self.save_to_cached_profile();
                let desc = format_binding_desc(&binding);
                self.log_debug(&format!(
                    "[REBIND_APPLY] mode={} both={} btn={} slot={} bytes={:02X?} desc='{}'",
                    if is_gaming { "Gaming" } else { "Office" },
                    self.rebind_sync_both_modes,
                    btn_num,
                    slot_idx,
                    binding,
                    desc
                ));
                self.status_message = format!(
                    "Button {} ({}) configured to '{}'. Click 'Flash to Mouse' to apply.",
                    btn_num,
                    if self.rebind_sync_both_modes {
                        "Both Modes"
                    } else if is_gaming {
                        "Gaming"
                    } else {
                        "Office"
                    },
                    desc
                );
            }
            self.editing_slot = None;
        } else if close_modal {
            self.log_debug(&format!("[REBIND_CANCEL] btn={btn_num} slot={slot_idx}"));
            self.editing_slot = None;
        }
    }

    fn render_category_mouse(&mut self, ui: &mut egui::Ui) {
        ui.label("Standard mouse buttons:");
        ui.add_space(4.0);

        let options = [
            ("Left Click", [0x01, 0x01, 0x00, 0x00]),
            ("Right Click", [0x01, 0x02, 0x00, 0x00]),
            ("Middle Click", [0x01, 0x04, 0x00, 0x00]),
            ("Forward (Browser Side 1)", [0x01, 0x08, 0x00, 0x00]),
            ("Backward (Browser Side 2)", [0x01, 0x10, 0x00, 0x00]),
            ("Double Click (Left x2)", [0x06, 0x01, 0x02, 0x1e]),
            ("Scroll Up", [0x01, 0x00, 0x01, 0x00]),
            ("Scroll Down", [0x01, 0x00, 0xff, 0x00]),
        ];

        for (label, bytes) in options {
            let is_cur = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_cur, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_single_key(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.rebind_subtab, 0, "Letters");
            ui.selectable_value(&mut self.rebind_subtab, 1, "Numbers");
            ui.selectable_value(&mut self.rebind_subtab, 2, "Numpad");
            ui.selectable_value(&mut self.rebind_subtab, 3, "F1..F12");
            ui.selectable_value(&mut self.rebind_subtab, 4, "Navigation");
            ui.selectable_value(&mut self.rebind_subtab, 5, "Symbols");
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
                ui.label("Full Numpad keys (dedicated scancodes):");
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
                    (0x52, "Up Arrow"),
                    (0x51, "Down Arrow"),
                    (0x50, "Left Arrow"),
                    (0x4f, "Right Arrow"),
                    (0x28, "Enter"),
                    (0x29, "Esc"),
                    (0x2c, "Space"),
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
                            .add_sized([80.0, 28.0], egui::Button::selectable(is_sel, label))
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
                    (0x2d, "- Minus"),
                    (0x2e, "= Equals"),
                    (0x2f, "[ Left Bracket"),
                    (0x30, "] Right Bracket"),
                    (0x31, "\\ Backslash"),
                    (0x33, "; Semicolon"),
                    (0x34, "' Quote"),
                    (0x35, "` Grave"),
                    (0x36, ", Comma"),
                    (0x37, ". Period"),
                    (0x38, "/ Slash"),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (code, label) in sym_keys {
                        let is_sel = self
                            .rebind_candidate
                            .map(|b| b[0] == 0x02 && b[1] == 0x00 && b[2] == code)
                            .unwrap_or(false);
                        if ui
                            .add_sized([110.0, 28.0], egui::Button::selectable(is_sel, label))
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

    fn render_category_shortcut(&mut self, ui: &mut egui::Ui) {
        ui.label("Select modifier keys:");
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
        ui.label("Select target key:");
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

    fn render_category_special(&mut self, ui: &mut egui::Ui) {
        let specials = [
            ("DPI Loop (Cycle All)", [0x08, 0x00, 0x00, 0x00]),
            ("DPI +", [0x09, 0x02, 0x00, 0x00]),
            ("DPI -", [0x09, 0x03, 0x00, 0x00]),
            ("Fire Key (Rapid Burst)", [0x06, 0x92, 0x00, 0x1e]),
            ("Office Mode Switch", [0x09, 0x00, 0x00, 0x00]),
            ("Game Mode Switch", [0x09, 0x01, 0x00, 0x00]),
            ("LED Mode Switch", [0x0a, 0x01, 0x00, 0x00]),
        ];

        for (label, bytes) in specials {
            let is_sel = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_sel, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_media(&mut self, ui: &mut egui::Ui) {
        let media = [
            ("Play / Pause", [0x03, 0x00, 0xcd, 0x00]),
            ("Next Track", [0x03, 0x00, 0xb5, 0x00]),
            ("Previous Track", [0x03, 0x00, 0xb6, 0x00]),
            ("Stop", [0x03, 0x00, 0xb7, 0x00]),
            ("Volume +", [0x03, 0x00, 0xe9, 0x00]),
            ("Volume -", [0x03, 0x00, 0xea, 0x00]),
            ("Mute", [0x03, 0x00, 0xe2, 0x00]),
            ("Media Player", [0x03, 0x01, 0x83, 0x00]),
        ];

        for (label, bytes) in media {
            let is_sel = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_sel, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_productivity(&mut self, ui: &mut egui::Ui) {
        let prod = [
            ("Desktop (Win+D)", [0x02, 0x08, 0x07, 0x00]),
            ("Snip (Shift+Win+S)", [0x02, 0x0a, 0x16, 0x00]),
            ("Calculator", [0x03, 0x01, 0x92, 0x00]),
            ("My Computer", [0x03, 0x01, 0x94, 0x00]),
            ("Email Client", [0x03, 0x01, 0x8a, 0x00]),
            ("Web Back", [0x03, 0x02, 0x24, 0x00]),
            ("Web Forward", [0x03, 0x02, 0x25, 0x00]),
            ("Web Home", [0x03, 0x02, 0x23, 0x00]),
            ("Web Refresh", [0x03, 0x02, 0x27, 0x00]),
            ("LED Mode Cycle", [0x0a, 0x01, 0x00, 0x00]),
        ];

        for (label, bytes) in prod {
            let is_sel = self.rebind_candidate == Some(bytes);
            if ui.selectable_label(is_sel, label).clicked() {
                self.rebind_candidate = Some(bytes);
            }
        }
    }

    fn render_category_macro(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(
                "Select a macro from Macro Manager (packs to EEPROM 0x01F0..0x03EF and binds [0x10, hi, lo, 0x00]):",
            )
            .small(),
        );
        ui.add_space(6.0);
        if self.macro_bank.macros.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No macros in Macro Manager yet. Go to Macro Manager tab to create one.",
                )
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
                    let label = format!(
                        "Macro #{}: {} ({} steps, {}B @0x{:04X})",
                        idx + 1,
                        macro_item.name,
                        macro_item.actions.len(),
                        len,
                        off
                    );
                    if ui.selectable_label(is_selected, label).clicked() {
                        self.rebind_candidate = Some(target);
                    }
                }
            }
            Err(e) => {
                ui.label(
                    egui::RichText::new(format!("Cannot pack macros into 512B EEPROM: {e}"))
                        .color(Color32::from_rgb(255, 71, 87)),
                );
            }
        }
    }
}
