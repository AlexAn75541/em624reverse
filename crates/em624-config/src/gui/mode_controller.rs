use super::config::{icon_label_sized, Icon, Tab, ThemeMode};
use super::Em624App;
use crate::i18n::Strings;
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

    /// Renders the in-panel hardware load state button (`LOADED` when active, `CLICK TO LOAD` when inactive).
    pub fn render_mode_load_button(&mut self, ui: &mut egui::Ui, target_mode_is_gaming: bool) {
        let pal = self.palette();
        let is_hw_active = self.is_hardware_gaming_mode() == target_mode_is_gaming;
        let busy = self.is_io_busy();

        if is_hw_active {
            let btn = egui::Button::new(
                RichText::new("LOADED")
                    .strong()
                    .size(11.0)
                    .color(pal.text_secondary),
            )
            .fill(pal.panel_bg)
            .stroke(Stroke::new(1.0_f32, pal.card_border))
            .corner_radius(6.0)
            .min_size(Vec2::new(108.0, 26.0));

            ui.add_enabled(false, btn).on_disabled_hover_text(
                "This mode is currently loaded on mouse hardware (Register 0x00A4)",
            );
        } else {
            let text_col = if self.config.theme == ThemeMode::LightWhite {
                Color32::WHITE
            } else {
                Color32::BLACK
            };
            let btn = egui::Button::new(
                RichText::new("CLICK TO LOAD")
                    .strong()
                    .size(11.0)
                    .color(text_col),
            )
            .fill(pal.accent)
            .stroke(Stroke::new(1.5_f32, pal.accent_hover))
            .corner_radius(6.0)
            .min_size(Vec2::new(118.0, 26.0));

            if ui
                .add_enabled(!busy, btn)
                .on_hover_text("Click to load this mode onto mouse hardware via live 0x00A4 reload")
                .clicked()
            {
                self.switch_mode_and_forward(target_mode_is_gaming);
            }
        }
    }
}
