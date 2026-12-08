use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use eframe::egui::{self, Color32, ProgressBar, RichText};
use em624_driver::macro_engine::{
    estimate_packed_bytes, pack_macros_to_profile, MacroAction, MacroCycleMode, MacroEntry,
    MouseButton, HW_MACRO_REGION_LEN,
};
use em624_driver::profile::format_hid_key_name;

const KEY_CHOICES: &[u8] = &[
    0x2c, 0x28, 0x29, 0x2b, 0x2a, // Space, Enter, Esc, Tab, Backspace
    0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13,
    0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, // A..Z
    0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, // 1..0
    0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, // F1..F12
];

impl Em624App {
    pub(crate) fn log_macro_budget(&self, action: &str) {
        let used_bytes = estimate_packed_bytes(&self.macro_bank);
        let pct = (used_bytes * 100) / HW_MACRO_REGION_LEN;
        self.log_debug(&format!(
            "[MACRO_BUDGET] action={action} used={used_bytes}/{HW_MACRO_REGION_LEN}B ({pct}%) macros={}",
            self.macro_bank.macros.len()
        ));
    }

    pub fn render_macro_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let lang = self.config.language;
        let mut budget_event: Option<&'static str> = None;

        let avail_w = ui.available_width();
        let content_w = (avail_w - 28.0).clamp(300.0, 1020.0);
        let side_margin = ((avail_w - content_w) * 0.5).max(8.0);

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(side_margin);
            ui.vertical(|ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(Strings::tab_macro(lang))
                            .strong()
                            .size(21.0)
                            .color(pal.text_primary),
                    );
                    ui.add_space(2.0);
                    // Hardware macro EEPROM region: 0x01F0..0x03EF.
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "Create, edit, and pack hardware keystroke & click sequences into onboard memory.",
                            "Tạo, chỉnh sửa và đóng gói chuỗi phím & nhấp chuột vào bộ nhớ trên chuột.",
                        ))
                        .small()
                        .color(pal.text_secondary),
                    );
                    if self.config.show_macro_budget {
                        ui.add_space(8.0);
                        let used_bytes = estimate_packed_bytes(&self.macro_bank);
                        let budget_frac =
                            (used_bytes as f32 / HW_MACRO_REGION_LEN as f32).clamp(0.0, 1.0);
                        ui.horizontal(|ui| {
                            let budget_w = 370.0_f32.min(content_w);
                            ui.add_space(((content_w - budget_w) * 0.5).max(0.0));
                            ui.label(
                                RichText::new(match lang {
                                    Language::English => format!(
                                        "Macro Memory Budget: {} / {} bytes",
                                        used_bytes, HW_MACRO_REGION_LEN
                                    ),
                                    Language::Vietnamese => format!(
                                        "Dung lượng Macro: {} / {} byte",
                                        used_bytes, HW_MACRO_REGION_LEN
                                    ),
                                })
                                .monospace()
                                .size(11.0)
                                .color(if used_bytes > HW_MACRO_REGION_LEN {
                                    Color32::from_rgb(255, 71, 87)
                                } else {
                                    pal.accent
                                }),
                            );
                            ui.add(ProgressBar::new(budget_frac).desired_width(160.0));
                        });
                    }
                });
                ui.add_space(10.0);

                let col1_w = (content_w * 0.24).clamp(170.0, 230.0);
                let col2_w = (content_w * 0.46).max(280.0);
                let col3_w = (content_w - col1_w - col2_w - 36.0).max(200.0);

                // No hardcoded height clamps: columns expand naturally inside outer ScrollArea::both()
                let card_frame = egui::Frame::NONE
                    .fill(pal.card_bg)
                    .stroke(egui::Stroke::new(1.0, pal.card_border))
                    .corner_radius(8.0)
                    .inner_margin(10);

                ui.horizontal_top(|ui| {
            // Column 1: Macro Library
            ui.vertical(|ui| {
                ui.set_width(col1_w);
                ui.label(RichText::new(tr(lang, "Macro Library", "Thư viện Macro")).strong());
                ui.add_space(4.0);

                card_frame.show(ui, |ui| {
                    ui.set_min_width(col1_w - 16.0);
                    if self.macro_bank.macros.is_empty() {
                        ui.label(
                            RichText::new(tr(lang, "(No macros)", "(Chưa có macro)"))
                                .small()
                                .color(pal.text_secondary),
                        );
                    } else {
                        for (i, m) in self.macro_bank.macros.iter().enumerate() {
                            let selected = self.selected_macro == Some(i);
                            if ui.selectable_label(selected, &m.name).clicked() {
                                self.selected_macro = Some(i);
                                match m.cycle_mode {
                                    MacroCycleMode::HoldToRepeat => self.macro_loop_mode = 1,
                                    MacroCycleMode::ReleaseStop => self.macro_loop_mode = 3,
                                    MacroCycleMode::RepeatCount(1) => self.macro_loop_mode = 0,
                                    MacroCycleMode::RepeatCount(n) => {
                                        self.macro_loop_mode = 2;
                                        self.macro_repeat_count = u32::from(n);
                                    }
                                }
                            }
                        }
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "New Macro", "Tạo Macro")).clicked() {
                        let new_name = format!("Macro {}", self.macro_bank.macros.len() + 1);
                        self.macro_bank.macros.push(MacroEntry::new(&new_name));
                        self.selected_macro = Some(self.macro_bank.macros.len() - 1);
                        budget_event = Some("new_macro");
                    }
                    if ui.button(tr(lang, "Delete", "Xóa")).clicked() {
                        if let Some(idx) = self.selected_macro {
                            if idx < self.macro_bank.macros.len() {
                                self.macro_bank.macros.remove(idx);
                                self.selected_macro = if self.macro_bank.macros.is_empty() {
                                    None
                                } else {
                                    Some(idx.saturating_sub(1))
                                };
                                budget_event = Some("delete_macro");
                            }
                        }
                    }
                });
            });

            ui.separator();

            // Column 2: Macro Content / Sequence Timeline
            ui.vertical(|ui| {
                ui.set_width(col2_w);
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Macro Sequence Timeline",
                        "Dòng thời gian chuỗi Macro",
                    ))
                    .strong(),
                );
                ui.add_space(4.0);

                let delay_ms = match self.macro_timing_mode {
                    0 => 50,
                    1 => self.macro_custom_delay_ms.clamp(10, 2550),
                    _ => 10,
                };

                card_frame.show(ui, |ui| {
                    ui.set_min_width(col2_w - 16.0);
                    if let Some(idx) = self.selected_macro {
                        if let Some(macro_item) = self.macro_bank.macros.get_mut(idx) {
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "Name:", "Tên:"));
                                if ui.text_edit_singleline(&mut macro_item.name).changed() {
                                    budget_event = Some("rename_macro");
                                }
                            });
                            ui.separator();

                            if macro_item.actions.is_empty() {
                                ui.label(
                                    RichText::new(tr(lang, "(Empty sequence)", "(Chuỗi trống)"))
                                        .small()
                                        .color(pal.text_secondary),
                                );
                            } else {
                                let mut to_remove = None;
                                for (step_idx, action) in macro_item.actions.iter_mut().enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}.", step_idx + 1))
                                                .monospace()
                                                .color(pal.accent),
                                        );
                                        match action {
                                            MacroAction::MouseDown(btn) => {
                                                let lbl = Strings::mouse_button_name(lang, *btn);
                                                ui.label(format!(
                                                    "{} [{}]",
                                                    tr(lang, "Mouse Down", "Nhấn chuột"),
                                                    lbl
                                                ));
                                            }
                                            MacroAction::MouseUp(btn) => {
                                                let lbl = Strings::mouse_button_name(lang, *btn);
                                                ui.label(format!(
                                                    "{} [{}]",
                                                    tr(lang, "Mouse Up", "Nhả chuột"),
                                                    lbl
                                                ));
                                            }
                                            MacroAction::KeyDown(k) => {
                                                ui.label(format!(
                                                    "{} [{}]",
                                                    tr(lang, "Key Down", "Nhấn phím"),
                                                    format_hid_key_name(*k)
                                                ));
                                            }
                                            MacroAction::KeyUp(k) => {
                                                ui.label(format!(
                                                    "{} [{}]",
                                                    tr(lang, "Key Up", "Nhả phím"),
                                                    format_hid_key_name(*k)
                                                ));
                                            }
                                            MacroAction::ModifierDown(m) => {
                                                ui.label(format!(
                                                    "{} [{}]",
                                                    tr(lang, "Modifier Down", "Nhấn bổ trợ"),
                                                    Strings::modifier_key_name(lang, *m)
                                                ));
                                            }
                                            MacroAction::ModifierUp(m) => {
                                                ui.label(format!(
                                                    "{} [{}]",
                                                    tr(lang, "Modifier Up", "Nhả bổ trợ"),
                                                    Strings::modifier_key_name(lang, *m)
                                                ));
                                            }
                                            MacroAction::Delay(ms) => {
                                                ui.label(tr(lang, "Delay:", "Độ trễ:"));
                                                if ui
                                                    .add(
                                                        egui::DragValue::new(ms)
                                                            .suffix(" ms")
                                                            .range(10..=2550),
                                                    )
                                                    .changed()
                                                {
                                                    budget_event = Some("edit_delay");
                                                }
                                            }
                                            MacroAction::Loop(c) => {
                                                ui.label(tr(lang, "Loop repeat:", "Số lần lặp:"));
                                                if ui
                                                    .add(egui::DragValue::new(c).range(1..=250))
                                                    .changed()
                                                {
                                                    budget_event = Some("edit_loop");
                                                }
                                            }
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("X").clicked() {
                                                    to_remove = Some(step_idx);
                                                }
                                            },
                                        );
                                    });
                                }
                                if let Some(rem_idx) = to_remove {
                                    macro_item.actions.remove(rem_idx);
                                    budget_event = Some("remove_step");
                                }
                            }
                        }
                    } else {
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "(No macro selected)",
                                "(Chưa chọn macro nào)",
                            ))
                            .small()
                            .color(pal.text_secondary),
                        );
                    }
                });

                ui.add_space(6.0);
                if let Some(idx) = self.selected_macro {
                    if let Some(macro_item) = self.macro_bank.macros.get_mut(idx) {
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("macro_key_picker")
                                .selected_text(format_hid_key_name(self.macro_key_select))
                                .width(100.0)
                                .show_ui(ui, |ui| {
                                    for &k in KEY_CHOICES {
                                        ui.selectable_value(
                                            &mut self.macro_key_select,
                                            k,
                                            format_hid_key_name(k),
                                        );
                                    }
                                });
                            if ui.button(tr(lang, "+ Add Key", "+ Thêm Phím")).clicked() {
                                macro_item
                                    .actions
                                    .push(MacroAction::KeyDown(self.macro_key_select));
                                macro_item.actions.push(MacroAction::Delay(delay_ms));
                                macro_item
                                    .actions
                                    .push(MacroAction::KeyUp(self.macro_key_select));
                                budget_event = Some("add_key");
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("macro_mouse_picker")
                                .selected_text(Strings::mouse_button_name(
                                    lang,
                                    self.macro_mouse_select,
                                ))
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    for btn in [
                                        MouseButton::Left,
                                        MouseButton::Right,
                                        MouseButton::Middle,
                                        MouseButton::Forward,
                                        MouseButton::Backward,
                                    ] {
                                        ui.selectable_value(
                                            &mut self.macro_mouse_select,
                                            btn,
                                            Strings::mouse_button_name(lang, btn),
                                        );
                                    }
                                });
                            if ui
                                .button(tr(lang, "+ Add Click", "+ Thêm Nhấp Chuột"))
                                .clicked()
                            {
                                macro_item
                                    .actions
                                    .push(MacroAction::MouseDown(self.macro_mouse_select));
                                macro_item.actions.push(MacroAction::Delay(delay_ms));
                                macro_item
                                    .actions
                                    .push(MacroAction::MouseUp(self.macro_mouse_select));
                                budget_event = Some("add_click");
                            }
                            if ui.button(tr(lang, "+ Add Delay", "+ Thêm Trễ")).clicked() {
                                macro_item.actions.push(MacroAction::Delay(delay_ms));
                                budget_event = Some("add_delay");
                            }
                        });
                    }
                }
            });

            ui.separator();

            // Column 3: Execution & Storage Options
            ui.vertical(|ui| {
                ui.set_width(col3_w);
                ui.label(
                    RichText::new(tr(lang, "Execution & Storage", "Chế độ chạy & Lưu trữ"))
                        .strong(),
                );
                ui.add_space(4.0);

                card_frame.show(ui, |ui| {
                    ui.set_min_width(col3_w - 16.0);
                    ui.label(tr(lang, "Playback Mode:", "Chế độ lặp:"));
                    let mut loop_changed = false;
                    if ui
                        .radio_value(
                            &mut self.macro_loop_mode,
                            0,
                            tr(lang, "Play Once", "Chạy một lần"),
                        )
                        .changed()
                    {
                        loop_changed = true;
                    }
                    if ui
                        .radio_value(
                            &mut self.macro_loop_mode,
                            1,
                            tr(lang, "Hold Until Released", "Giữ để lặp tới khi thả"),
                        )
                        .changed()
                    {
                        loop_changed = true;
                    }
                    if ui
                        .radio_value(
                            &mut self.macro_loop_mode,
                            2,
                            tr(lang, "Repeat N Times", "Lặp lại N lần"),
                        )
                        .changed()
                    {
                        loop_changed = true;
                    }
                    if ui
                        .radio_value(
                            &mut self.macro_loop_mode,
                            3,
                            tr(lang, "Stop on Next Key", "Dừng khi bấm phím kế tiếp"),
                        )
                        .changed()
                    {
                        loop_changed = true;
                    }
                    if self.macro_loop_mode == 2 {
                        ui.horizontal(|ui| {
                            ui.label(tr(lang, "Times:", "Số lần:"));
                            if ui
                                .add(
                                    egui::DragValue::new(&mut self.macro_repeat_count)
                                        .range(1..=250),
                                )
                                .changed()
                            {
                                loop_changed = true;
                            }
                        });
                    }

                    if loop_changed {
                        if let Some(idx) = self.selected_macro {
                            if let Some(m) = self.macro_bank.macros.get_mut(idx) {
                                m.cycle_mode = match self.macro_loop_mode {
                                    1 => MacroCycleMode::HoldToRepeat,
                                    2 => MacroCycleMode::RepeatCount(
                                        self.macro_repeat_count.clamp(1, 250) as u8,
                                    ),
                                    3 => MacroCycleMode::ReleaseStop,
                                    _ => MacroCycleMode::RepeatCount(1),
                                };
                                budget_event = Some("set_playback_mode");
                            }
                        }
                    }

                    ui.add_space(10.0);
                    ui.label(tr(lang, "Default Step Timing:", "Độ trễ bước mặc định:"));
                    if ui
                        .radio_value(
                            &mut self.macro_timing_mode,
                            0,
                            tr(lang, "Default (50ms)", "Mặc định (50ms)"),
                        )
                        .changed()
                    {
                        budget_event = Some("set_timing_mode");
                    }
                    if ui
                        .radio_value(
                            &mut self.macro_timing_mode,
                            1,
                            tr(lang, "Custom Delay", "Tùy chỉnh"),
                        )
                        .changed()
                    {
                        budget_event = Some("set_timing_mode");
                    }
                    if self.macro_timing_mode == 1 {
                        ui.horizontal(|ui| {
                            ui.label(tr(lang, "Step ms:", "Trễ (ms):"));
                            if ui
                                .add(
                                    egui::DragValue::new(&mut self.macro_custom_delay_ms)
                                        .suffix(" ms")
                                        .range(10..=2550),
                                )
                                .changed()
                            {
                                budget_event = Some("set_timing_ms");
                            }
                        });
                    }
                    if ui
                        .radio_value(
                            &mut self.macro_timing_mode,
                            2,
                            tr(lang, "Fastest (10ms tick)", "Nhanh nhất (10ms)"),
                        )
                        .changed()
                    {
                        budget_event = Some("set_timing_mode");
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(6.0);

                    if ui
                        .button(tr(
                            lang,
                            "Sync to Mouse Profile",
                            "Đồng bộ vào Hồ sơ Chuột",
                        ))
                        .clicked()
                    {
                        budget_event = Some("sync_profile");
                        match pack_macros_to_profile(&self.macro_bank, &mut self.profile.raw) {
                            Ok(placements) => {
                                self.profile.recalculate_checksums();
                                self.save_to_cached_profile();
                                self.log_debug(&format!(
                                    "[UI_MACRO] packed {} macro(s) to EEPROM 0x01F0..0x03EF",
                                    placements.len()
                                ));
                                self.status_message = match lang {
                                    Language::English => format!(
                                        "Packed {} macro(s) into onboard profile.",
                                        placements.len()
                                    ),
                                    Language::Vietnamese => format!(
                                        "Đã đóng gói {} macro vào hồ sơ bộ nhớ chuột.",
                                        placements.len()
                                    ),
                                };
                            }
                            Err(e) => {
                                self.log_debug(&format!("[UI_MACRO_ERR] pack failed: {e}"));
                                self.status_message = match lang {
                                    Language::English => format!("Macro pack warning: {e}"),
                                    Language::Vietnamese => format!("Cảnh báo đóng gói macro: {e}"),
                                };
                            }
                        }
                    }

                    ui.add_space(6.0);
                    if ui
                        .button(tr(
                            lang,
                            "Save Macro Bank to Disk",
                            "Lưu Thư viện Macro ra Đĩa",
                        ))
                        .clicked()
                    {
                        budget_event = Some("save_bank");
                        let macro_path = self.config.cache_dir().join("macros.bin");
                        if let Err(e) = self.macro_bank.save_file(&macro_path) {
                            self.log_debug(&format!("[UI_MACRO_ERR] save failed: {e}"));
                            self.status_message = match lang {
                                Language::English => format!("Failed to save macro bank: {e}"),
                                Language::Vietnamese => format!("Lưu thư viện macro thất bại: {e}"),
                            };
                        } else {
                            self.log_debug(&format!(
                                "[UI_MACRO] saved {} macros to {}",
                                self.macro_bank.macros.len(),
                                macro_path.display()
                            ));
                            self.status_message = match lang {
                                Language::English => format!(
                                    "Macro bank saved to disk ({} macros).",
                                    self.macro_bank.macros.len()
                                ),
                                Language::Vietnamese => format!(
                                    "Đã lưu thư viện macro ra đĩa ({} macro).",
                                    self.macro_bank.macros.len()
                                ),
                            };
                        }
                    }
                });
            });
                });
                ui.add_space(16.0);
            });
            ui.add_space(side_margin);
        });

        if let Some(action) = budget_event {
            self.log_macro_budget(action);
        }
    }
}
