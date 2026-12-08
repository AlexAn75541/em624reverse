use super::config::{
    icon_label, icon_label_colored, icon_label_sized, Icon, ThemeMode, ThemePalette,
};
use super::Em624App;
use crate::font_service::FontCheckState;
use crate::i18n::{tr, Language, Strings};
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
    icon: Icon,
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
                ui.label(icon_label_sized(icon, title, 16.0, Some(pal.accent)));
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
        let content_w = (avail_w - 28.0).clamp(300.0, MAX_CONTENT_WIDTH);
        let side_margin = ((avail_w - content_w) * 0.5).max(8.0);

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(side_margin);
            ui.vertical(|ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                self.render_settings_header(ui, &pal, lang);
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

    fn render_settings_header(&self, ui: &mut egui::Ui, pal: &ThemePalette, lang: Language) {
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
        });
        // Removed duplicate Check Connection pill here; top bar provides connection status & Check Connection.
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
                    // Old notice lines commented out after architecture & protocol audit:
                    // ui.label(RichText::new("[!] HARDWARE SAFETY NOTICE: E-DRA EM624 DRIVER").strong().size(14.0).color(title_col));
                    // ui.label(RichText::new("Always inspect custom profiles before flashing. If optical tracking axes or button mappings behave unexpectedly after flashing, use the recovery actions below or restore DailyUse.em624 via em624-cli.").small().color(body_col));
                    // ui.label(RichText::new("• Inverted / Swapped Sensor Tracking: The driver enforces standard 180° PCB orientation (0x0006 = 0x7F)...").small().color(body_col));
                    // ui.label(RichText::new("• Unresponsive Buttons: If custom keybinds cause dead clicks, unplug USB for 5s...").small().color(body_col));
                    // ui.label(RichText::new("• MCU Deadlock Protection: Stage 6 DPI remains locked by default (allow_stage_6 = false)...").small().color(body_col));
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
            Icon::Settings,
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
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(
                            Strings::window_title(Language::English),
                        ));
                        self.status_message = "Language switched to English.".to_string();
                        self.log_debug("[UI_SETTINGS] language=English");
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
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(
                            Strings::window_title(Language::Vietnamese),
                        ));
                        self.status_message = "Đã chuyển ngôn ngữ sang Tiếng Việt.".to_string();
                        self.log_debug("[UI_SETTINGS] language=Vietnamese");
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
                        self.render_theme_pills(ui, pal, theme, lang, Vec2::new(theme_w, 32.0));
                    });
                } else {
                    ui.vertical_centered(|ui| {
                        self.render_theme_pills(
                            ui,
                            pal,
                            theme,
                            lang,
                            Vec2::new(inner_w * 0.75, 30.0),
                        );
                    });
                }

                ui.add_space(14.0);

                // UI Scale (Auto + 80%..200% in 2 clean centered rows of 4 pills)
                section_subheading(ui, pal, Strings::scale_section_title(lang));
                let auto_zoom_pct = (super::compute_auto_zoom(ui.ctx()) * 100.0).round() as u32;
                let auto_label = match lang {
                    Language::English => format!("Auto ({auto_zoom_pct}%)"),
                    Language::Vietnamese => format!("Tự động ({auto_zoom_pct}%)"),
                };
                let scale_w = ((inner_w - PILL_GAP * 3.0) / 4.0).clamp(72.0, 125.0);
                let scale_row_w = scale_w * 4.0 + PILL_GAP * 3.0;
                let scale_pad = ((inner_w - scale_row_w) * 0.5).max(0.0);

                ui.horizontal(|ui| {
                    ui.add_space(scale_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    if pill_button(
                        ui,
                        pal,
                        theme,
                        self.config.auto_scale,
                        &auto_label,
                        Vec2::new(scale_w, 28.0),
                    )
                    .on_hover_text(tr(
                        lang,
                        "Automatically chooses zoom factor from monitor dimensions so panels fit without scrolling.",
                        "Tự động chọn độ thu phóng theo độ phân giải màn hình để vừa khung hiển thị.",
                    ))
                    .clicked()
                    {
                        self.config.auto_scale = true;
                        self.config.save();
                        self.log_debug(&format!(
                            "[UI_SETTINGS] auto_scale=true ({auto_zoom_pct}%)"
                        ));
                    }
                    for (val, label) in [(0.80_f32, "80%"), (0.90_f32, "90%"), (1.00_f32, "100%")]
                    {
                        let active =
                            !self.config.auto_scale && (self.config.ui_scale - val).abs() < 0.01;
                        if pill_button(ui, pal, theme, active, label, Vec2::new(scale_w, 28.0))
                            .clicked()
                        {
                            self.config.auto_scale = false;
                            self.config.ui_scale = val;
                            self.config.save();
                            self.log_debug(&format!(
                                "[UI_SETTINGS] ui_scale={val} auto_scale=false"
                            ));
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(scale_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    for (val, label) in [
                        (1.25_f32, "125%"),
                        (1.50_f32, "150%"),
                        (1.75_f32, "175%"),
                        (2.00_f32, "200%"),
                    ] {
                        let active =
                            !self.config.auto_scale && (self.config.ui_scale - val).abs() < 0.01;
                        if pill_button(ui, pal, theme, active, label, Vec2::new(scale_w, 28.0))
                            .clicked()
                        {
                            self.config.auto_scale = false;
                            self.config.ui_scale = val;
                            self.config.save();
                            self.log_debug(&format!(
                                "[UI_SETTINGS] ui_scale={val} auto_scale=false"
                            ));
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
                        .on_hover_text(tr(
                            lang,
                            "Unlocks minimum window size clamping so the window can scale freely.",
                            "Mở khóa giới hạn kích thước tối thiểu để thu phóng cửa sổ tự do.",
                        ))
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
        lang: Language,
        size: Vec2,
    ) {
        let choices = [
            (
                ThemeMode::PitchBlackOled,
                tr(lang, "Pitch Black (OLED)", "Đen Tuyền (OLED)"),
            ),
            (
                ThemeMode::Windows11Dark,
                tr(lang, "Windows 11 Dark", "Tối Windows 11"),
            ),
            (
                ThemeMode::LightWhite,
                tr(lang, "High-Contrast White", "Trắng Tương Phản Cao"),
            ),
        ];
        for (mode, label) in choices {
            if pill_button(ui, pal, theme, self.config.theme == mode, label, size).clicked() {
                self.config.theme = mode;
                self.config.save();
                self.log_debug(&format!("[UI_SETTINGS] theme={mode:?}"));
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
        const QUICK_FONTS: &[&str] = &[
            "Inter",
            "Roboto",
            "Montserrat",
            "Space Grotesk",
            "JetBrains Mono",
            "Outfit",
        ];

        settings_card(
            ui,
            pal,
            content_w,
            Icon::Search,
            Strings::font_section_title(lang),
            tr(
                lang,
                "Switch UI typography in one click from curated presets or any Google/Fontshare font name:",
                "Đổi phông chữ giao diện bằng một lần bấm từ mẫu có sẵn hoặc tên phông Google/Fontshare:",
            ),
            |ui, inner_w| {
                let default_active_lbl = tr(lang, "Dosis-Bold (Default)", "Dosis-Bold (Mặc định)");
                let active_font = self
                    .config
                    .custom_font_name
                    .as_deref()
                    .unwrap_or(default_active_lbl);
                let active_box_w = (inner_w * 0.72).clamp(240.0, 420.0);
                let active_box_pad = ((inner_w - active_box_w) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(active_box_pad);
                    egui::Frame::NONE
                        .fill(pal.panel_bg)
                        .stroke(Stroke::new(1.0, pal.card_border))
                        .corner_radius(16.0)
                        .inner_margin(Margin::symmetric(14, 6))
                        .show(ui, |ui| {
                            ui.set_min_width((active_box_w - 28.0).max(200.0));
                            ui.set_max_width((active_box_w - 28.0).max(200.0));
                            ui.vertical_centered(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(Strings::current_font_label(lang)).strong(),
                                    );
                                    ui.label(
                                        RichText::new(active_font).strong().color(pal.accent),
                                    );
                                });
                            });
                        });
                });

                ui.add_space(14.0);
                section_subheading(
                    ui,
                    pal,
                    tr(lang, "Curated Font Presets", "Phông chữ đề xuất"),
                );

                // Symmetric 4 + 3 equal-width preset pills aligned to Display Scale grid geometry.
                let preset_w = ((inner_w - PILL_GAP * 3.0) / 4.0).clamp(80.0, 148.0);
                let row1_pad = ((inner_w - (preset_w * 4.0 + PILL_GAP * 3.0)) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(row1_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    let is_default = self.config.custom_font_name.is_none();
                    if pill_button(
                        ui,
                        pal,
                        theme,
                        is_default,
                        tr(lang, "Dosis (Default)", "Dosis (Mặc định)"),
                        Vec2::new(preset_w, 28.0),
                    )
                    .clicked()
                    {
                        self.reset_to_default_font(ui.ctx());
                    }
                    for &preset in &QUICK_FONTS[..3] {
                        let is_active = self
                            .config
                            .custom_font_name
                            .as_deref()
                            .is_some_and(|n| n.eq_ignore_ascii_case(preset));
                        if pill_button(
                            ui,
                            pal,
                            theme,
                            is_active,
                            preset,
                            Vec2::new(preset_w, 28.0),
                        )
                        .clicked()
                        {
                            self.font_input_name = preset.to_string();
                            self.start_font_verification();
                        }
                    }
                });

                ui.add_space(6.0);
                let row2_pad = ((inner_w - (preset_w * 3.0 + PILL_GAP * 2.0)) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(row2_pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    for &preset in &QUICK_FONTS[3..] {
                        let is_active = self
                            .config
                            .custom_font_name
                            .as_deref()
                            .is_some_and(|n| n.eq_ignore_ascii_case(preset));
                        if pill_button(
                            ui,
                            pal,
                            theme,
                            is_active,
                            preset,
                            Vec2::new(preset_w, 28.0),
                        )
                        .clicked()
                        {
                            self.font_input_name = preset.to_string();
                            self.start_font_verification();
                        }
                    }
                });

                ui.add_space(14.0);
                inset_panel(ui, pal, inner_w, |ui| {
                    let box_inner_w = (inner_w - 24.0).max(200.0);
                    section_subheading(
                        ui,
                        pal,
                        Strings::font_input_label(lang).trim_end_matches(':'),
                    );

                    let is_checking =
                        matches!(self.font_check_state, FontCheckState::Checking(_));
                    let can_fetch = !is_checking && !self.font_input_name.trim().is_empty();

                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.font_input_name)
                            .desired_width(box_inner_w)
                            .hint_text(tr(lang, "Custom font name...", "Nhập tên phông chữ...")),
                    );
                    if resp.changed() {
                        self.font_check_state = FontCheckState::Idle;
                    }

                    ui.add_space(8.0);
                    let action_w = ((box_inner_w - PILL_GAP) * 0.5).max(110.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = PILL_GAP;
                        let apply_btn = egui::Button::new(icon_label_colored(
                            Icon::Check,
                            Strings::apply_font_btn(lang),
                            contrast_on_accent(theme),
                        ))
                        .fill(pal.accent)
                        .corner_radius(6.0);
                        if ui
                            .add_enabled(can_fetch, apply_btn.min_size(Vec2::new(action_w, 30.0)))
                            .clicked()
                        {
                            self.start_font_verification();
                        }

                        if ui
                            .add_sized(
                                Vec2::new(action_w, 30.0),
                                egui::Button::new(Strings::reset_font_btn(lang))
                                    .stroke(Stroke::new(1.0, pal.card_border))
                                    .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            self.reset_to_default_font(ui.ctx());
                        }
                    });

                    if !matches!(self.font_check_state, FontCheckState::Idle) {
                        ui.add_space(8.0);
                        ui.vertical_centered(|ui| match &self.font_check_state {
                            FontCheckState::Idle => {}
                            FontCheckState::Checking(name) => {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new(match lang {
                                            Language::English => {
                                                format!("Fetching & applying '{name}'...")
                                            }
                                            Language::Vietnamese => {
                                                format!("Đang tải và áp dụng '{name}'...")
                                            }
                                        })
                                        .color(Color32::from_rgb(255, 200, 80)),
                                    );
                                });
                            }
                            FontCheckState::Available(verified) => {
                                ui.label(
                                    RichText::new(match lang {
                                        Language::English => format!(
                                            "[OK] Active: {} ({})",
                                            verified.display_name, verified.source_name
                                        ),
                                        Language::Vietnamese => format!(
                                            "[OK] Đang dùng: {} ({})",
                                            verified.display_name, verified.source_name
                                        ),
                                    })
                                    .strong()
                                    .color(Color32::from_rgb(46, 213, 115)),
                                );
                            }
                            FontCheckState::NotFound(msg) => {
                                ui.label(
                                    RichText::new(match lang {
                                        Language::English => format!("[!] Unavailable: {msg}"),
                                        Language::Vietnamese => {
                                            format!("[!] Không khả dụng: {msg}")
                                        }
                                    })
                                    .strong()
                                    .color(Color32::from_rgb(255, 71, 87)),
                                );
                            }
                            FontCheckState::Error(err) => {
                                ui.label(
                                    RichText::new(match lang {
                                        Language::English => format!("[!] Error: {err}"),
                                        Language::Vietnamese => format!("[!] Lỗi: {err}"),
                                    })
                                    .strong()
                                    .color(Color32::from_rgb(255, 71, 87)),
                                );
                            }
                        });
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
            Icon::FolderOpen,
            title,
            subtitle,
            |ui, inner_w| {
                let current_master = self.config.get_master_data_dir();
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(match lang {
                            Language::English => {
                                format!("Active Master Folder: {}", current_master.display())
                            }
                            Language::Vietnamese => {
                                format!("Thư mục chính hiện tại: {}", current_master.display())
                            }
                        })
                        .strong()
                        .color(pal.accent),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(tr(lang, "Root Path:", "Đường dẫn gốc:"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_dir_input)
                                .desired_width((inner_w - 280.0).clamp(160.0, 300.0)),
                        );
                        if ui
                            .button(tr(lang, "Browse...", "Chọn thư mục..."))
                            .clicked()
                        {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.custom_dir_input = folder.to_string_lossy().to_string();
                                let clone = self.custom_dir_input.clone();
                                self.change_custom_data_dir(&clone);
                            }
                        }
                        if ui.button(tr(lang, "Apply", "Áp dụng")).clicked() {
                            let clone = self.custom_dir_input.clone();
                            self.change_custom_data_dir(&clone);
                        }
                        if ui.button(tr(lang, "Reset Default", "Mặc định")).clicked() {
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
                section_subheading(
                    ui,
                    pal,
                    tr(
                        lang,
                        "Quick Access Folders & Export",
                        "Mở nhanh Thư mục & Xuất hồ sơ",
                    ),
                );

                let btn_w = ((inner_w - PILL_GAP) * 0.5).clamp(150.0, 260.0);
                let pad = ((inner_w - (btn_w * 2.0 + PILL_GAP)) * 0.5).max(0.0);

                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = PILL_GAP;
                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 30.0),
                            egui::Button::new(icon_label(
                                Icon::FolderOpen,
                                tr(lang, "Open App Folder", "Mở Thư mục Ứng dụng"),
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
                            egui::Button::new(icon_label(
                                Icon::FolderOpen,
                                tr(lang, "Open Data Folder", "Mở Thư mục Dữ liệu"),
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
                            egui::Button::new(icon_label(
                                Icon::FolderOpen,
                                tr(lang, "Open Cache Folder", "Mở Thư mục Bộ nhớ đệm"),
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
                            egui::Button::new(icon_label(
                                Icon::Code,
                                Strings::btn_export_bin(lang),
                            )),
                        )
                        .on_hover_text(Strings::btn_export_bin_tooltip(lang))
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                tr(
                                    lang,
                                    "Stock Compatible Profile (*.bin)",
                                    "Hồ sơ tương thích phần mềm gốc (*.bin)",
                                ),
                                &["bin"],
                            )
                            .set_file_name("em624_profile.bin")
                            .save_file()
                        {
                            self.sync_settings_to_profile();
                            if let Ok(()) = self.profile.export_bin(&path) {
                                self.log_debug(&format!(
                                    "[EXPORT_BIN] Exported 2048B profile to {}",
                                    path.display()
                                ));
                                self.status_message = match lang {
                                    Language::English => {
                                        format!("Exported .bin profile to: {}", path.display())
                                    }
                                    Language::Vietnamese => {
                                        format!("Đã xuất tệp hồ sơ .bin tới: {}", path.display())
                                    }
                                };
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
            Icon::Cogs,
            Strings::safety_title(lang),
            Strings::safety_desc(lang),
            |ui, inner_w| {
                inset_panel(ui, pal, inner_w, |ui| {
                    let mut allow_s6 = self.config.allow_stage_6;
                    if ui
                        .checkbox(&mut allow_s6, Strings::allow_s6_label(lang))
                        .on_hover_text(tr(
                            lang,
                            "Stock firmware Stage 6 bit can suspend physical clicks until USB replug.",
                            "Mức DPI thứ 6 có thể làm đơ nút trên một số bản firmware cho tới khi cắm lại USB.",
                        ))
                        .changed()
                    {
                        self.config.allow_stage_6 = allow_s6;
                        self.config.save();
                        self.log_debug(&format!("[CONFIG] allow_stage_6={allow_s6}"));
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
                    let mut hybrid = self.config.hybrid_flash_replug;
                    let hybrid_label = tr(
                        lang,
                        "Hybrid 'Flash & Soft-Replug' button (auto-replug after flashing)",
                        "Nút gộp 'Nạp & Cắm lại mềm' (tự động cắm lại sau khi nạp)",
                    );
                    if ui
                        .checkbox(&mut hybrid, hybrid_label)
                        .on_hover_text(tr(
                            lang,
                            "When enabled (default), combines Flash and Soft-Replug into one button. Disable to show separate 'Flash to Mouse' and 'Replug USB' buttons.",
                            "Khi bật (mặc định), gộp Nạp và Cắm lại mềm thành một nút duy nhất. Tắt để hiển thị riêng hai nút 'Nạp vào chuột' và 'Cắm lại USB'.",
                        ))
                        .changed()
                    {
                        self.config.hybrid_flash_replug = hybrid;
                        self.config.save();
                        self.log_debug(&format!("[CONFIG] hybrid_flash_replug={hybrid}"));
                    }

                    ui.add_space(4.0);
                    let mut show_mode = self.config.show_mode_switcher;
                    let mode_label = if lang == Language::Vietnamese {
                        "Hiển thị nút chuyển chế độ ở thanh dưới (Gaming / Office)"
                    } else {
                        "Show Mode Switcher in Bottom Bar (Gaming / Office)"
                    };
                    // Live mode toggle writes 0x01 (Gaming) / 0x00 (Office) via register 0x00A4 reload.
                    if ui
                        .checkbox(&mut show_mode, mode_label)
                        .on_hover_text(tr(
                            lang,
                            "Enables live Gaming / Office mode toggle in the bottom bar.",
                            "Hiển thị nút chuyển nhanh Chế độ Game / Văn phòng ở thanh thao tác dưới.",
                        ))
                        .changed()
                    {
                        self.config.show_mode_switcher = show_mode;
                        self.config.save();
                        self.log_debug(&format!("[CONFIG] show_mode_switcher={show_mode}"));
                    }

                    ui.add_space(4.0);
                    let mut auto_led = self.config.auto_sync_led;
                    let auto_led_label = if lang == Language::Vietnamese {
                        "Tự động đồng bộ LED xuống chuột ngay khi chỉnh (mặc định TẮT)"
                    } else {
                        "Auto-sync LED changes to mouse immediately (default OFF)"
                    };
                    if ui
                        .checkbox(&mut auto_led, auto_led_label)
                        .on_hover_text(tr(
                            lang,
                            "When unchecked (default), LED changes only update local profile & simulator until you click 'Flash to Mouse' or Force Resync below.",
                            "Khi tắt (mặc định), chỉnh LED chỉ cập nhật mô phỏng tới khi bấm 'Nạp vào chuột' hoặc Đồng bộ lại bên dưới.",
                        ))
                        .changed()
                    {
                        self.config.auto_sync_led = auto_led;
                        self.config.save();
                        self.log_debug(&format!("[CONFIG] auto_sync_led={auto_led}"));
                    }

                    ui.add_space(4.0);
                    let mut show_budget = self.config.show_macro_budget;
                    let budget_label = tr(
                        lang,
                        "Show Macro Memory Budget bar in Macro Manager (default OFF)",
                        "Hiển thị thanh dung lượng bộ nhớ Macro trong Quản lý Macro (mặc định TẮT)",
                    );
                    if ui
                        .checkbox(&mut show_budget, budget_label)
                        .on_hover_text(tr(
                            lang,
                            "When unchecked (default), macro memory budget is only recorded in debug logs whenever a macro is modified.",
                            "Khi tắt (mặc định), dung lượng bộ nhớ macro chỉ được ghi vào nhật ký gỡ lỗi mỗi khi chỉnh sửa macro.",
                        ))
                        .changed()
                    {
                        self.config.show_macro_budget = show_budget;
                        self.config.save();
                        self.log_debug(&format!("[CONFIG] show_macro_budget={show_budget}"));
                    }

                    ui.add_space(4.0);
                    let mut verbose_dbg = self.config.debug_mode;
                    let verbose_label = if lang == Language::Vietnamese {
                        "Ghi nhật ký gỡ lỗi chi tiết (lưu mọi thao tác UI & gói USB)"
                    } else {
                        "Verbose Debug Logging (record all UI actions & hardware traces)"
                    };
                    if ui
                        .checkbox(&mut verbose_dbg, verbose_label)
                        .on_hover_text(tr(
                            lang,
                            "Writes detailed diagnostic traces to em624/.logs/debug.log.",
                            "Ghi nhật ký chẩn đoán chi tiết vào tệp em624/.logs/debug.log.",
                        ))
                        .changed()
                    {
                        self.config.debug_mode = verbose_dbg;
                        self.config.save();
                        em624_driver::debug_log::set_verbose(verbose_dbg);
                        self.log_debug(&format!("[CONFIG] debug_mode={verbose_dbg}"));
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
                                Icon::Refresh,
                                repair_label,
                                pal.accent,
                            ))
                            .stroke(Stroke::new(1.0, pal.card_border)),
                        )
                        // Restores SPCP6662 sensor orientation register (0x0006 = 0x7F) and flashes.
                        .on_hover_text(tr(
                            lang,
                            "Restores standard 180° sensor orientation and flashes to mouse.",
                            "Khôi phục hướng cảm biến chuẩn 180° và gửi xuống chuột.",
                        ))
                        .clicked()
                    {
                        self.repair_sensor_orientation_now();
                    }

                    if ui
                        .add_sized(
                            Vec2::new(btn_w, 32.0),
                            egui::Button::new(icon_label_colored(
                                Icon::Terminal,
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

                ui.add_space(8.0);
                let resync_w = (btn_w * 2.0 + PILL_GAP).min(inner_w);
                let resync_pad = ((inner_w - resync_w) * 0.5).max(0.0);
                // Force LED resync sequence: 0x40 0x05, 0x07 stream, and 0x40 0x01 0x07 0xB4 0x30 commit.
                let resync_label = if lang == Language::Vietnamese {
                    "Đồng bộ lại phần cứng LED"
                } else {
                    "Force Hardware LED Resync"
                };
                ui.horizontal(|ui| {
                    ui.add_space(resync_pad);
                    if ui
                        .add_sized(
                            Vec2::new(resync_w, 32.0),
                            egui::Button::new(icon_label_colored(
                                Icon::Refresh,
                                resync_label,
                                pal.accent,
                            ))
                            .stroke(Stroke::new(1.0, pal.card_border)),
                        )
                        .on_hover_text(tr(
                            lang,
                            "Re-sends all lighting settings and commits them directly to the mouse.",
                            "Gửi lại toàn bộ thiết lập đèn LED và áp dụng trực tiếp lên chuột.",
                        ))
                        .clicked()
                    {
                        self.force_sync_led_now(tr(
                            lang,
                            "Manual Hardware Resync",
                            "Đồng bộ LED thủ công",
                        ));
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
            Icon::Code,
            Strings::about_title(lang),
            "",
            |ui, _inner_w| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(Strings::about_desc(lang)).color(pal.text_secondary));
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(match lang {
                            Language::English => format!("Version v{}", env!("CARGO_PKG_VERSION")),
                            Language::Vietnamese => {
                                format!("Phiên bản v{}", env!("CARGO_PKG_VERSION"))
                            }
                        })
                        .strong()
                        .color(Color32::from_rgb(16, 185, 129)),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(Strings::author(lang)).strong());
                        ui.hyperlink_to("AlexAn75541", "https://github.com/AlexAn75541");
                        ui.label("|");
                        ui.hyperlink_to(
                            Strings::github_repo(lang).trim_end_matches(':'),
                            "https://github.com/AlexAn75541/em624reverse",
                        );
                    });
                });
            },
        );
    }
}
