use super::config::{icon_label_colored, icon_label_spaced, Icons, ThemeMode, ThemePalette};
use super::Em624App;
use crate::font_service::{self, FontCheckState, FontSourceOption};
use crate::i18n::{Language, Strings};
use eframe::egui::{self, Color32, Margin, RichText, Stroke, Vec2};
use std::fs;
use std::path::PathBuf;

const MAX_CONTENT_WIDTH: f32 = 660.0;
const PILL_GAP: f32 = 8.0;

fn contrast_on_accent(theme: ThemeMode) -> Color32 {
    if theme == ThemeMode::LightWhite {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

fn pill_button(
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
            Stroke::new(1.0, pal.accent),
        )
    } else {
        (
            pal.panel_bg,
            pal.text_primary,
            Stroke::new(1.0, pal.card_border),
        )
    };
    let mut text = RichText::new(label).color(text_color);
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

fn section_subheading(ui: &mut egui::Ui, pal: &ThemePalette, label: &str) {
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(label)
                .strong()
                .size(13.0)
                .color(pal.text_primary),
        );
    });
    ui.add_space(6.0);
}

fn settings_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    card_w: f32,
    icon: &str,
    title: &str,
    subtitle: &str,
    add_body: impl FnOnce(&mut egui::Ui, f32),
) {
    let inner_w = (card_w - 40.0).max(240.0);
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.card_border))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(format!("{icon}  {title}"))
                        .strong()
                        .size(16.0)
                        .color(pal.accent),
                );
                if !subtitle.is_empty() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(subtitle).small().color(pal.text_secondary));
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);
            add_body(ui, inner_w);
        });
}

fn inset_panel(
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

impl Em624App {
    pub fn render_settings_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let lang = self.config.language;
        let theme = self.config.theme;

        let avail_w = ui.available_width();
        let content_w = (avail_w - 64.0).clamp(320.0, MAX_CONTENT_WIDTH);
        let side_margin = ((avail_w - content_w) * 0.5).max(16.0);

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(side_margin);
            ui.vertical(|ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                self.render_settings_header(ui, &pal, lang, content_w);
                ui.add_space(14.0);
                self.render_settings_notice(ui, theme, lang, content_w);
                ui.add_space(14.0);
                self.render_settings_appearance_card(ui, &pal, theme, lang, content_w);
                ui.add_space(14.0);
                self.render_settings_typography_card(ui, &pal, theme, lang, content_w);
                ui.add_space(14.0);
                self.render_settings_storage_card(ui, &pal, lang, content_w);
                ui.add_space(14.0);
                self.render_settings_safety_card(ui, &pal, theme, lang, content_w);
                ui.add_space(14.0);
                self.render_settings_about_card(ui, &pal, content_w);
                ui.add_space(20.0);
            });
            ui.add_space(side_margin);
        });
    }

    fn render_settings_header(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        lang: Language,
        content_w: f32,
    ) {
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(Strings::settings_title(lang))
                    .strong()
                    .size(22.0)
                    .color(pal.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(Strings::settings_desc(lang))
                    .small()
                    .color(pal.text_secondary),
            );
            ui.add_space(10.0);

            egui::Frame::NONE
                .fill(pal.card_bg)
                .stroke(Stroke::new(1.0, pal.card_border))
                .corner_radius(20.0)
                .inner_margin(Margin::symmetric(14, 6))
                .show(ui, |ui| {
                    ui.set_max_width((content_w - 24.0).max(220.0));
                    ui.horizontal(|ui| {
                        let dot_color = if self.device_connected {
                            Color32::from_rgb(46, 213, 115)
                        } else {
                            Color32::from_rgb(255, 71, 87)
                        };
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.5, dot_color);
                        ui.label(
                            RichText::new(&self.connected_info)
                                .small()
                                .strong()
                                .color(dot_color),
                        );
                        ui.add_space(8.0);
                        if ui
                            .small_button(icon_label_spaced(
                                Icons::REFRESH,
                                Strings::check_connection(lang),
                                6.0,
                            ))
                            .clicked()
                        {
                            self.check_connection();
                        }
                    });
                });
        });
    }

    fn render_settings_notice(
        &self,
        ui: &mut egui::Ui,
        theme: ThemeMode,
        lang: Language,
        content_w: f32,
    ) {
        let (fill, border, title_col, sub_col, body_col) = if theme == ThemeMode::LightWhite {
            (
                Color32::from_rgb(254, 243, 199),
                Color32::from_rgb(217, 119, 6),
                Color32::from_rgb(146, 64, 14),
                Color32::from_rgb(180, 83, 9),
                Color32::from_rgb(120, 53, 15),
            )
        } else {
            (
                Color32::from_rgb(36, 25, 10),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(253, 210, 110),
                Color32::from_rgb(230, 215, 190),
            )
        };

        let inner_w = (content_w - 32.0).max(240.0);
        egui::Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.2, border))
            .corner_radius(10.0)
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(format!("[!] {}", Strings::active_dev_warning_title(lang)))
                            .strong()
                            .size(14.0)
                            .color(title_col),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(Strings::active_dev_warning_body(lang))
                            .small()
                            .color(body_col),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(Strings::active_dev_mitigation_title(lang))
                            .strong()
                            .small()
                            .color(sub_col),
                    );
                    ui.label(
                        RichText::new(Strings::active_dev_mitigation_axes(lang))
                            .small()
                            .color(body_col),
                    );
                    ui.label(
                        RichText::new(Strings::active_dev_mitigation_buttons(lang))
                            .small()
                            .color(body_col),
                    );
                    ui.label(
                        RichText::new(Strings::active_dev_mitigation_s6(lang))
                            .small()
                            .color(body_col),
                    );
                });
            });
    }

    fn render_settings_appearance_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        content_w: f32,
    ) {
        let title = if lang == Language::Vietnamese {
            "Giao diện & Hiển thị"
        } else {
            "Appearance & Display"
        };
        let subtitle = if lang == Language::Vietnamese {
            "Ngôn ngữ, bảng màu tương phản cao, tỉ lệ DPI và kích thước cửa sổ"
        } else {
            "Language, high-contrast color palette, HiDPI scale, and window sizing"
        };

        settings_card(
            ui,
            pal,
            content_w,
            Icons::SETTINGS,
            title,
            subtitle,
            |ui, inner_w| {
                // Language (2 equal centered pills)
                section_subheading(ui, pal, Strings::lang_section_title(lang));
                let lang_w = ((inner_w - PILL_GAP) * 0.5).clamp(110.0, 220.0);
                let lang_pad = ((inner_w - (lang_w * 2.0 + PILL_GAP)) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(lang_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    if pill_button(
                        ui,
                        pal,
                        theme,
                        self.config.language == Language::English,
                        "English",
                        Vec2::new(lang_w, 30.0),
                    )
                    .clicked()
                    {
                        self.config.language = Language::English;
                        self.config.save();
                    }
                    if pill_button(
                        ui,
                        pal,
                        theme,
                        self.config.language == Language::Vietnamese,
                        "Tiếng Việt",
                        Vec2::new(lang_w, 30.0),
                    )
                    .clicked()
                    {
                        self.config.language = Language::Vietnamese;
                        self.config.save();
                    }
                });

                ui.add_space(14.0);

                // Color Theme (3 equal centered pills)
                section_subheading(ui, pal, Strings::theme_section_title(lang));
                let theme_w = ((inner_w - PILL_GAP * 2.0) / 3.0).clamp(120.0, 190.0);
                let theme_row_w = theme_w * 3.0 + PILL_GAP * 2.0;
                if theme_row_w <= inner_w {
                    let pad = (inner_w - theme_row_w) * 0.5;
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.spacing_mut().item_spacing.x = PILL_GAP;
                        self.render_theme_pills(ui, pal, theme, Vec2::new(theme_w, 32.0));
                    });
                } else {
                    ui.vertical_centered(|ui| {
                        self.render_theme_pills(ui, pal, theme, Vec2::new(inner_w * 0.75, 30.0));
                    });
                }

                ui.add_space(14.0);

                // UI Scale (5 equal centered pills)
                section_subheading(ui, pal, Strings::scale_section_title(lang));
                let scales = [
                    (1.00_f32, "100%"),
                    (1.25_f32, "125%"),
                    (1.50_f32, "150%"),
                    (1.75_f32, "175%"),
                    (2.00_f32, "200%"),
                ];
                let scale_w = ((inner_w - PILL_GAP * 4.0) / 5.0).clamp(64.0, 108.0);
                let scale_row_w = scale_w * 5.0 + PILL_GAP * 4.0;
                let scale_pad = ((inner_w - scale_row_w) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(scale_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    for (val, label) in scales {
                        let active = (self.config.ui_scale - val).abs() < 0.01;
                        if pill_button(ui, pal, theme, active, label, Vec2::new(scale_w, 28.0))
                            .clicked()
                        {
                            self.config.ui_scale = val;
                            self.config.save();
                        }
                    }
                });

                ui.add_space(14.0);

                // Window Sizing
                section_subheading(ui, pal, Strings::window_resize_title(lang));
                inset_panel(ui, pal, inner_w, |ui| {
                    ui.vertical_centered(|ui| {
                        let mut free_res = self.config.free_window_resize;
                        if ui
                        .checkbox(&mut free_res, Strings::window_resize_toggle(lang))
                        .on_hover_text(
                            "Unlocks minimum window size clamping so the window can scale freely.",
                        )
                        .changed()
                    {
                        self.toggle_free_window_resize(ui.ctx(), free_res);
                    }
                        ui.add_space(8.0);
                        let preset_w =
                            ((inner_w - 48.0 - PILL_GAP * 2.0) / 3.0).clamp(110.0, 175.0);
                        let preset_row_w = preset_w * 3.0 + PILL_GAP * 2.0;
                        if preset_row_w <= inner_w - 32.0 {
                            let pad = ((inner_w - 28.0 - preset_row_w) * 0.5).max(0.0);
                            ui.horizontal(|ui| {
                                ui.add_space(pad);
                                ui.spacing_mut().item_spacing.x = PILL_GAP;
                                self.render_window_preset_buttons(
                                    ui,
                                    lang,
                                    Vec2::new(preset_w, 28.0),
                                );
                            });
                        } else {
                            self.render_window_preset_buttons(
                                ui,
                                lang,
                                Vec2::new((inner_w - 48.0).max(160.0), 28.0),
                            );
                        }
                    });
                });
            },
        );
    }

    fn render_theme_pills(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        size: Vec2,
    ) {
        let choices = [
            (ThemeMode::PitchBlackOled, "Pitch Black (OLED)"),
            (ThemeMode::Windows11Dark, "Windows 11 Dark"),
            (ThemeMode::LightWhite, "High-Contrast White"),
        ];
        for (mode, label) in choices {
            if pill_button(ui, pal, theme, self.config.theme == mode, label, size).clicked() {
                self.config.theme = mode;
                self.config.save();
            }
        }
    }

    fn render_window_preset_buttons(&mut self, ui: &mut egui::Ui, lang: Language, size: Vec2) {
        let presets = [
            (Strings::window_size_default_btn(lang), 880.0_f32, 640.0_f32),
            (Strings::window_size_compact_btn(lang), 720.0_f32, 520.0_f32),
            (Strings::window_size_wide_btn(lang), 1120.0_f32, 740.0_f32),
        ];
        for (label, w, h) in presets {
            if ui.add_sized(size, egui::Button::new(label)).clicked() {
                self.set_window_size_preset(ui.ctx(), w, h);
            }
        }
    }

    fn render_settings_typography_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        content_w: f32,
    ) {
        settings_card(
            ui,
            pal,
            content_w,
            Icons::SEARCH,
            Strings::font_section_title(lang),
            Strings::font_section_desc(lang),
            |ui, inner_w| {
                let active_font = self
                    .config
                    .custom_font_name
                    .as_deref()
                    .unwrap_or("Dosis-Bold (Default)");
                ui.vertical_centered(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(Strings::current_font_label(lang)).strong());
                        ui.label(RichText::new(active_font).strong().color(pal.accent));
                    });
                });

                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(Strings::font_input_label(lang));
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.font_input_name)
                                .desired_width(180.0)
                                .hint_text("e.g. Inter, Roboto..."),
                        );
                        if resp.changed() {
                            self.font_check_state = FontCheckState::Idle;
                        }

                        ui.label(Strings::font_source_label(lang));
                        egui::ComboBox::from_id_salt("cloud_font_source_selector")
                            .selected_text(self.font_source_option.display_name())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.font_source_option,
                                    FontSourceOption::Auto,
                                    "Auto (Google Fonts + Fontshare)",
                                );
                                ui.selectable_value(
                                    &mut self.font_source_option,
                                    FontSourceOption::GoogleFonts,
                                    "Google Fonts (1500+ fonts)",
                                );
                                ui.selectable_value(
                                    &mut self.font_source_option,
                                    FontSourceOption::Fontshare,
                                    "Fontshare (Free Quality Fonts)",
                                );
                            });
                    });
                });

                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Quick Font Catalog (Google Fonts & Fontshare):")
                            .small()
                            .color(pal.text_secondary),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let mut clicked_font = None;
                        for name in &self.font_catalog_shown {
                            let is_active = self.font_input_name.eq_ignore_ascii_case(name);
                            if ui.selectable_label(is_active, name).clicked() {
                                clicked_font = Some(name.clone());
                            }
                        }
                        if let Some(font) = clicked_font {
                            self.font_input_name = font;
                            self.start_fetch_font_variants();
                            self.start_font_verification();
                        }
                        if ui
                            .button(RichText::new("+ See More").strong().color(pal.accent))
                            .on_hover_text("Fetch another 10 random fonts from the catalog")
                            .clicked()
                        {
                            font_service::get_random_font_batch(10, &mut self.font_catalog_shown);
                        }
                    });
                });

                ui.add_space(10.0);
                let font_selected = !self.font_input_name.trim().is_empty();
                inset_panel(ui, pal, inner_w, |ui| {
                    ui.add_enabled_ui(font_selected, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Font Variant / Weight:").strong());
                            if !font_selected {
                                ui.label(
                                    RichText::new("(Select or enter a font name first)")
                                        .italics()
                                        .color(pal.text_secondary),
                                );
                            } else if self.font_variants_loading {
                                ui.spinner();
                                ui.label("Fetching variants from cloud...");
                            } else if self.font_variants.is_empty() {
                                ui.label(
                                    RichText::new("Standard / Default Weight").color(pal.accent),
                                );
                            } else {
                                let current_label = self
                                    .selected_variant_idx
                                    .and_then(|idx| self.font_variants.get(idx))
                                    .map(|v| v.label.as_str())
                                    .unwrap_or("Select variant");
                                egui::ComboBox::from_id_salt("font_variant_selector_dropdown")
                                    .selected_text(current_label)
                                    .show_ui(ui, |ui| {
                                        let mut changed = false;
                                        for (idx, var) in self.font_variants.iter().enumerate() {
                                            let is_sel = self.selected_variant_idx == Some(idx);
                                            if ui.selectable_label(is_sel, &var.label).clicked() {
                                                self.selected_variant_idx = Some(idx);
                                                changed = true;
                                            }
                                        }
                                        if changed {
                                            self.start_font_verification();
                                        }
                                    });
                            }
                        });
                    });
                });

                ui.add_space(10.0);
                let action_w = ((inner_w - PILL_GAP * 2.0) / 3.0).clamp(110.0, 175.0);
                let action_pad = ((inner_w - (action_w * 3.0 + PILL_GAP * 2.0)) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(action_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;

                    let is_checking = matches!(self.font_check_state, FontCheckState::Checking(_));
                    let can_verify = !is_checking && !self.font_input_name.trim().is_empty();
                    if ui
                        .add_enabled(
                            can_verify,
                            egui::Button::new(icon_label_spaced(
                                Icons::SEARCH,
                                Strings::verify_font_btn(lang),
                                6.0,
                            ))
                            .min_size(Vec2::new(action_w, 30.0)),
                        )
                        .clicked()
                    {
                        self.start_font_verification();
                    }

                    let is_available =
                        matches!(self.font_check_state, FontCheckState::Available(_));
                    let apply_btn = if is_available {
                        egui::Button::new(icon_label_colored(
                            Icons::CHECK,
                            Strings::apply_font_btn(lang),
                            contrast_on_accent(theme),
                        ))
                        .fill(pal.accent)
                    } else {
                        egui::Button::new(icon_label_spaced(
                            Icons::CHECK,
                            Strings::apply_font_btn(lang),
                            6.0,
                        ))
                    };
                    if ui
                        .add_enabled(is_available, apply_btn.min_size(Vec2::new(action_w, 30.0)))
                        .clicked()
                    {
                        if let FontCheckState::Available(ref verified) =
                            self.font_check_state.clone()
                        {
                            self.apply_verified_font(ui.ctx(), verified);
                        }
                    }

                    if ui
                        .add_sized(
                            Vec2::new(action_w, 30.0),
                            egui::Button::new(Strings::reset_font_btn(lang)),
                        )
                        .clicked()
                    {
                        self.reset_to_default_font(ui.ctx());
                    }
                });

                ui.add_space(8.0);
                ui.vertical_centered(|ui| match &self.font_check_state {
                    FontCheckState::Idle => {
                        ui.label(
                            RichText::new("Verify a font before applying it across the app.")
                                .small()
                                .color(pal.text_secondary),
                        );
                    }
                    FontCheckState::Checking(name) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new(format!("Querying '{name}'..."))
                                    .color(Color32::from_rgb(255, 200, 80)),
                            );
                        });
                    }
                    FontCheckState::Available(verified) => {
                        ui.label(
                            RichText::new(format!(
                                "[OK] {} ({}, {} KB) ready to apply.",
                                verified.display_name, verified.source_name, verified.file_size_kb
                            ))
                            .strong()
                            .color(Color32::from_rgb(46, 213, 115)),
                        );
                    }
                    FontCheckState::NotFound(msg) => {
                        ui.label(
                            RichText::new(format!("[!] Unavailable: {msg}"))
                                .strong()
                                .color(Color32::from_rgb(255, 71, 87)),
                        );
                    }
                    FontCheckState::Error(err) => {
                        ui.label(
                            RichText::new(format!("[!] Error: {err}"))
                                .strong()
                                .color(Color32::from_rgb(255, 71, 87)),
                        );
                    }
                });
            },
        );
    }

    fn render_settings_storage_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        lang: Language,
        content_w: f32,
    ) {
        let title = Strings::master_dir_title(lang);
        let subtitle = Strings::master_dir_desc(lang);

        settings_card(
            ui,
            pal,
            content_w,
            Icons::FOLDER_OPEN,
            title,
            subtitle,
            |ui, inner_w| {
                let current_master = self.config.get_master_data_dir();
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Active Master Folder: {}",
                            current_master.display()
                        ))
                        .strong()
                        .color(pal.accent),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label("Root Path:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_dir_input)
                                .desired_width((inner_w - 280.0).clamp(160.0, 300.0)),
                        );
                        if ui.button("Browse...").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.custom_dir_input = folder.to_string_lossy().to_string();
                                let clone = self.custom_dir_input.clone();
                                self.change_custom_data_dir(&clone);
                            }
                        }
                        if ui.button("Apply").clicked() {
                            let clone = self.custom_dir_input.clone();
                            self.change_custom_data_dir(&clone);
                        }
                        if ui.button("Reset Default").clicked() {
                            self.change_custom_data_dir("");
                        }
                    });

                    if let Some(ref err) = self.custom_dir_error {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("[!] {err}"))
                                .strong()
                                .color(Color32::from_rgb(255, 71, 87)),
                        );
                    }
                });

                ui.add_space(12.0);
                section_subheading(ui, pal, "Quick Access Folders & Export");

                let btn_w = ((inner_w - PILL_GAP) * 0.5).clamp(150.0, 260.0);
                let pad = ((inner_w - (btn_w * 2.0 + PILL_GAP)) * 0.5).max(0.0);

                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 30.0),
                            egui::Button::new(icon_label_spaced(
                                Icons::FOLDER_OPEN,
                                "Open App Folder",
                                10.0,
                            )),
                        )
                        .clicked()
                    {
                        let app_dir = std::env::current_exe()
                            .ok()
                            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                            .unwrap_or_else(|| PathBuf::from("."));
                        let _ = em624_driver::platform::open_folder_in_file_manager(&app_dir);
                    }
                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 30.0),
                            egui::Button::new(icon_label_spaced(
                                Icons::FOLDER_OPEN,
                                "Open Data Folder",
                                10.0,
                            )),
                        )
                        .clicked()
                    {
                        let data_dir = self.config.data_dir();
                        let _ = fs::create_dir_all(&data_dir);
                        let _ = em624_driver::platform::open_folder_in_file_manager(&data_dir);
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 30.0),
                            egui::Button::new(icon_label_spaced(
                                Icons::FOLDER_OPEN,
                                "Open Cache Folder",
                                10.0,
                            )),
                        )
                        .clicked()
                    {
                        let cache_dir = self.config.cache_dir();
                        let _ = fs::create_dir_all(&cache_dir);
                        let _ = em624_driver::platform::open_folder_in_file_manager(&cache_dir);
                    }
                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 30.0),
                            egui::Button::new(icon_label_spaced(
                                Icons::CODE,
                                Strings::btn_export_bin(lang),
                                10.0,
                            )),
                        )
                        .on_hover_text(Strings::btn_export_bin_tooltip(lang))
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Stock Compatible Profile (*.bin)", &["bin"])
                            .set_file_name("em624_profile.bin")
                            .save_file()
                        {
                            self.sync_settings_to_profile();
                            if let Ok(()) = self.profile.export_bin(&path) {
                                self.status_message =
                                    format!("Exported .bin profile to: {}", path.display());
                            }
                        }
                    }
                });
            },
        );
    }

    fn render_settings_safety_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        content_w: f32,
    ) {
        settings_card(
            ui,
            pal,
            content_w,
            Icons::COGS,
            Strings::safety_title(lang),
            Strings::safety_desc(lang),
            |ui, inner_w| {
                inset_panel(ui, pal, inner_w, |ui| {
                    let mut allow_s6 = self.config.allow_stage_6;
                    if ui
                        .checkbox(&mut allow_s6, Strings::allow_s6_label(lang))
                        .on_hover_text(
                            "Stock firmware Stage 6 bit can suspend physical clicks until USB replug.",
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
                        self.sync_settings_to_profile();
                    }

                    ui.add_space(4.0);
                    let mut show_mode = self.config.show_mode_switcher;
                    let mode_label = if lang == Language::Vietnamese {
                        "Hiển thị nút chuyển chế độ ở thanh dưới (Gaming / Office)"
                    } else {
                        "Show Mode Switcher in Bottom Bar (Gaming / Office)"
                    };
                    if ui
                        .checkbox(&mut show_mode, mode_label)
                        .on_hover_text(
                            "Enables live mode toggle (0x01 Gaming / 0x00 Office via 0x00A4 reload).",
                        )
                        .changed()
                    {
                        self.config.show_mode_switcher = show_mode;
                        self.config.save();
                    }
                });

                ui.add_space(12.0);
                let btn_w = ((inner_w - PILL_GAP) * 0.5).clamp(170.0, 290.0);
                let pad = ((inner_w - (btn_w * 2.0 + PILL_GAP)) * 0.5).max(0.0);

                let repair_label = if lang == Language::Vietnamese {
                    "Sửa hướng cảm biến (180°)"
                } else {
                    "Repair Sensor Orientation (180°)"
                };
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 32.0),
                            egui::Button::new(icon_label_colored(
                                Icons::REFRESH,
                                repair_label,
                                pal.accent,
                            ))
                            .stroke(Stroke::new(1.0, pal.card_border)),
                        )
                        .on_hover_text(
                            "Restores SPCP6662 sensor orientation register (0x0006 = 0x7F) and flashes.",
                        )
                        .clicked()
                    {
                        self.repair_sensor_orientation_now();
                    }

                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 32.0),
                            egui::Button::new(icon_label_colored(
                                Icons::TERMINAL,
                                Strings::launch_terminal_btn(lang),
                                contrast_on_accent(theme),
                            ))
                            .fill(pal.accent),
                        )
                        .clicked()
                    {
                        self.spawn_native_terminal();
                    }
                });
            },
        );
    }

    fn render_settings_about_card(&self, ui: &mut egui::Ui, pal: &ThemePalette, content_w: f32) {
        let lang = self.config.language;
        settings_card(
            ui,
            pal,
            content_w,
            Icons::CODE,
            Strings::about_title(lang),
            "",
            |ui, _inner_w| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(Strings::about_desc(lang)).color(pal.text_secondary));
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("Version v{}", env!("CARGO_PKG_VERSION")))
                            .strong()
                            .color(Color32::from_rgb(16, 185, 129)),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(Strings::author(lang)).strong());
                        ui.hyperlink_to("AlexAn75541", "https://github.com/AlexAn75541");
                        ui.label("|");
                        ui.hyperlink_to(
                            "GitHub Repository",
                            "https://github.com/AlexAn75541/em624reverse",
                        );
                    });
                });
            },
        );
    }
}
