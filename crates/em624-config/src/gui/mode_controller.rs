use super::config::{icon_label_sized, Icon, Tab, ThemeMode};
use super::Em624App;
use crate::i18n::{tr, Strings};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

impl Em624App {
    /// Check whether mouse profile is currently in Gaming mode (0x01) vs Office mode (0x00)
    pub fn is_hardware_gaming_mode(&self) -> bool {
        self.profile.raw.get(0x00a4).copied().unwrap_or(0x01) == 0x01
    }

    /// Renders a top navigation tab item cleanly without an inline active badge.
    pub fn render_mode_tab_item(&mut self, ui: &mut egui::Ui, target_mode_is_gaming: bool) {
        let is_tab_active = self.active_tab
            == if target_mode_is_gaming {
                Tab::GameMode
            } else {
                Tab::OfficeMode
            };
        let lang = self.config.language;
        let (icon, title) = if target_mode_is_gaming {
            (Icon::Gamepad, Strings::tab_game(lang))
        } else {
            (Icon::Briefcase, Strings::tab_office(lang))
        };

        if ui
            .selectable_label(is_tab_active, icon_label_sized(icon, title, 15.5, None))
            .clicked()
        {
            self.active_tab = if target_mode_is_gaming {
                Tab::GameMode
            } else {
                Tab::OfficeMode
            };
        }
    }

    /// Renders the hardware load state button (`LOADED` when active, `CLICK TO LOAD` when inactive) at exact `size`.
    pub fn render_mode_load_button(
        &mut self,
        ui: &mut egui::Ui,
        target_mode_is_gaming: bool,
        size: Vec2,
    ) {
        let lang = self.config.language;
        let pal = self.palette();
        let is_hw_active = self.is_hardware_gaming_mode() == target_mode_is_gaming;
        let busy = self.is_io_busy();

        if is_hw_active {
            let btn = egui::Button::new(
                RichText::new(tr(lang, "LOADED", "ĐANG DÙNG"))
                    .strong()
                    .color(pal.text_secondary),
            )
            .fill(pal.panel_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border))
            .corner_radius(6.0);

            // Active hardware mode register: 0x00A4 (0x00=Office, 0x01=Gaming).
            ui.add_enabled_ui(false, |ui| {
                ui.add_sized(size, btn).on_disabled_hover_text(tr(
                    lang,
                    "This mode is currently loaded on mouse hardware",
                    "Chế độ này đang được kích hoạt trên chuột",
                ));
            });
        } else {
            let text_col = if self.config.theme == ThemeMode::LightWhite {
                Color32::WHITE
            } else {
                Color32::BLACK
            };
            let btn = egui::Button::new(
                RichText::new(tr(lang, "CLICK TO LOAD", "NHẤN ĐỂ KÍCH HOẠT"))
                    .strong()
                    .color(text_col),
            )
            .fill(pal.accent)
            .stroke(Stroke::new(1.5_f32, pal.accent_hover))
            .corner_radius(6.0);

            let mut clicked = false;
            ui.add_enabled_ui(!busy, |ui| {
                if ui
                    .add_sized(size, btn)
                    .on_hover_text(tr(
                        lang,
                        "Click to load this mode onto mouse hardware",
                        "Nhấn để kích hoạt chế độ này lên chuột",
                    ))
                    .clicked()
                {
                    clicked = true;
                }
            });
            if clicked {
                self.switch_mode_and_forward(target_mode_is_gaming);
            }
        }
    }
}
