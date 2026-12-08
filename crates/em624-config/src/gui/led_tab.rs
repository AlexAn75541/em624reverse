use super::config::{icon_label_colored, Icon, ThemeMode, ThemePalette};
use super::Em624App;
use crate::i18n::{tr, Language, Strings};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, RichText, Stroke, Vec2};
use em624_driver::profile::RgbColor;

const MAX_STUDIO_WIDTH: f32 = 960.0;
const CROP_U_MIN: f32 = 148.0 / 600.0;
const CROP_U_MAX: f32 = 444.0 / 600.0;
const CROP_V_MIN: f32 = 40.0 / 600.0;
const CROP_V_MAX: f32 = 562.0 / 600.0;

// Normalized (u, v) LED strip centerlines extracted from pixel analysis of assets/damouse.png.
const LEFT_SIDE_STRIP: &[(f32, f32)] = &[
    (0.0807, 0.3393),
    (0.0880, 0.3700),
    (0.1016, 0.4068),
    (0.1161, 0.4441),
    (0.1289, 0.4797),
    (0.1376, 0.5171),
    (0.1425, 0.5547),
    (0.1425, 0.5925),
    (0.1380, 0.6296),
    (0.1328, 0.6666),
    (0.1260, 0.7039),
    (0.1221, 0.7406),
    (0.1231, 0.7776),
    (0.1305, 0.8147),
    (0.1431, 0.8439),
];

const RIGHT_SIDE_STRIP: &[(f32, f32)] = &[
    (0.8919, 0.2918),
    (0.8912, 0.3256),
    (0.8877, 0.3611),
    (0.8816, 0.3993),
    (0.8760, 0.4371),
    (0.8687, 0.4752),
    (0.8638, 0.5134),
    (0.8612, 0.5514),
    (0.8613, 0.5902),
    (0.8643, 0.6284),
    (0.8658, 0.6666),
    (0.8667, 0.7047),
    (0.8636, 0.7431),
    (0.8555, 0.7811),
    (0.8457, 0.8101),
];

const SCROLL_LEFT_RIM: &[(f32, f32)] = &[
    (0.4376, 0.2156),
    (0.4371, 0.2338),
    (0.4393, 0.2575),
    (0.4387, 0.2772),
    (0.4357, 0.3016),
    (0.4351, 0.3241),
];

const SCROLL_RIGHT_RIM: &[(f32, f32)] = &[
    (0.5293, 0.2146),
    (0.5311, 0.2262),
    (0.5311, 0.2424),
    (0.5297, 0.2595),
    (0.5295, 0.2730),
    (0.5307, 0.2892),
    (0.5310, 0.3056),
    (0.5282, 0.3331),
];

const DPI_LEFT_ARC: &[(f32, f32)] = &[
    (0.4782, 0.3974),
    (0.4370, 0.4224),
    (0.4363, 0.4387),
    (0.4363, 0.4607),
    (0.4364, 0.5048),
    (0.4363, 0.5268),
    (0.4418, 0.5493),
    (0.4825, 0.5644),
];

const DPI_RIGHT_ARC: &[(f32, f32)] = &[
    (0.5140, 0.4020),
    (0.5287, 0.4234),
    (0.5287, 0.4406),
    (0.5287, 0.4617),
    (0.5287, 0.5039),
    (0.5287, 0.5249),
    (0.5262, 0.5463),
    (0.5120, 0.5603),
];

const DPI_TOP_CAP: &[(f32, f32)] = &[(0.4782, 0.3974), (0.5140, 0.4020)];
const DPI_BOTTOM_CAP: &[(f32, f32)] = &[(0.4825, 0.5644), (0.5120, 0.5603)];
const DPI_CENTER_BAR: &[(f32, f32)] = &[(0.4364, 0.4812), (0.5287, 0.4812)];

const LOGO_UV_MIN_X: f32 = (272.0 - 148.0) / 296.0;
const LOGO_UV_MIN_Y: f32 = (420.0 - 40.0) / 522.0;
const LOGO_UV_MAX_X: f32 = (312.0 - 148.0) / 296.0;
const LOGO_UV_MAX_Y: f32 = (510.0 - 40.0) / 522.0;

fn uv_to_pos(img_rect: Rect, u: f32, v: f32) -> Pos2 {
    Pos2::new(
        img_rect.min.x + u * img_rect.width(),
        img_rect.min.y + v * img_rect.height(),
    )
}

fn glow_premultiplied(color: Color32, gain: f32, alpha: u8) -> Color32 {
    let a = f32::from(alpha) / 255.0;
    Color32::from_rgba_premultiplied(
        (f32::from(color.r()) * gain * a).clamp(0.0, 255.0) as u8,
        (f32::from(color.g()) * gain * a).clamp(0.0, 255.0) as u8,
        (f32::from(color.b()) * gain * a).clamp(0.0, 255.0) as u8,
        alpha,
    )
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[allow(clippy::too_many_arguments)]
fn sample_led_color(
    mode: u8,
    speed_factor: f64,
    bright_mult: f32,
    stage_color: &RgbColor,
    time: f64,
    phase_u: f32,
    side_bias: f32,
) -> Color32 {
    match mode {
        // 0: CPI Breathing
        0 => {
            let wave = ((time * speed_factor * 1.4).sin() * 0.5 + 0.5) as f32;
            let intensity = (0.18 + 0.82 * wave) * bright_mult;
            Color32::from_rgb(
                (f32::from(stage_color.r) * intensity) as u8,
                (f32::from(stage_color.g) * intensity) as u8,
                (f32::from(stage_color.b) * intensity) as u8,
            )
        }
        // 1: Multicolor Breathing
        1 => {
            let wave = ((time * speed_factor * 1.3).sin() * 0.5 + 0.5) as f32;
            let intensity = (0.22 + 0.78 * wave) * bright_mult;
            let hue = ((time * speed_factor * 0.18) as f32 + phase_u * 0.15).rem_euclid(1.0);
            let rgb = hsl_to_rgb(hue, 1.0, 0.52 * intensity);
            Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        }
        // 2: Rainbow / Steady
        2 => {
            let hue = (phase_u * 0.85 + side_bias * 0.08 + (time * 0.05) as f32).rem_euclid(1.0);
            let rgb = hsl_to_rgb(hue, 1.0, 0.52 * bright_mult);
            Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        }
        // 3: Floe Light (Flow)
        3 => {
            let hue = ((time * speed_factor * 0.42) as f32 - phase_u * 0.9 + side_bias * 0.1)
                .rem_euclid(1.0);
            let pulse = 0.72
                + 0.28
                    * ((time * speed_factor * 3.0) as f32 - phase_u * std::f32::consts::TAU).sin();
            let rgb = hsl_to_rgb(hue, 1.0, (0.54 * pulse).clamp(0.1, 0.65) * bright_mult);
            Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        }
        // 4: Waltz
        4 => {
            let beat = time * speed_factor * 1.1;
            let side_phase = beat + f64::from(side_bias) * 0.9 + f64::from(phase_u) * 1.2;
            let hue = ((beat * 0.12 + f64::from(side_bias) * 0.25).rem_euclid(1.0)) as f32;
            let wave = (0.25 + 0.75 * (side_phase.sin() * 0.5 + 0.5)) as f32 * bright_mult;
            let rgb = hsl_to_rgb(hue, 0.95, 0.52 * wave);
            Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        }
        // 5: Four Seasons
        5 => {
            const SEASONS: [[f32; 3]; 4] = [
                [46.0, 213.0, 115.0],
                [255.0, 185.0, 60.0],
                [255.0, 71.0, 95.0],
                [35.0, 150.0, 255.0],
            ];
            let cycle = (time * speed_factor * 0.28 + f64::from(phase_u) * 0.35).rem_euclid(4.0);
            let idx0 = (cycle.floor() as usize) % 4;
            let idx1 = (idx0 + 1) % 4;
            let frac = (cycle - cycle.floor()) as f32;
            let mix = lerp_rgb(SEASONS[idx0], SEASONS[idx1], frac);
            Color32::from_rgb(
                (mix[0] * bright_mult) as u8,
                (mix[1] * bright_mult) as u8,
                (mix[2] * bright_mult) as u8,
            )
        }
        _ => Color32::from_rgb(35, 42, 55),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_led_strip(
    painter: &egui::Painter,
    img_rect: Rect,
    pts: &[(f32, f32)],
    width_scale: f32,
    side_bias: f32,
    mode: u8,
    speed_factor: f64,
    bright_mult: f32,
    stage_color: &RgbColor,
    time: f64,
) {
    let n = pts.len().saturating_sub(1).max(1) as f32;
    for (idx, win) in pts.windows(2).enumerate() {
        let p0 = uv_to_pos(img_rect, win[0].0, win[0].1);
        let p1 = uv_to_pos(img_rect, win[1].0, win[1].1);
        let phase_u = (win[0].1 + win[1].1) * 0.5 + (idx as f32 / n) * 0.05;
        let col = sample_led_color(
            mode,
            speed_factor,
            bright_mult,
            stage_color,
            time,
            phase_u,
            side_bias,
        );
        painter.line_segment(
            [p0, p1],
            Stroke::new(8.5 * width_scale, glow_premultiplied(col, 0.38, 42)),
        );
        painter.line_segment(
            [p0, p1],
            Stroke::new(4.2 * width_scale, glow_premultiplied(col, 0.65, 115)),
        );
        painter.line_segment([p0, p1], Stroke::new(2.0 * width_scale, col));
    }
}

fn studio_card(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    width: f32,
    title: &str,
    subtitle: &str,
    add_body: impl FnOnce(&mut egui::Ui, f32),
) {
    let inner_w = (width - 32.0).max(200.0);
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.card_border))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.label(RichText::new(title).strong().size(15.0).color(pal.accent));
                if !subtitle.is_empty() {
                    ui.label(RichText::new(subtitle).small().color(pal.text_secondary));
                }
                ui.add_space(8.0);
                add_body(ui, inner_w);
            });
        });
}

impl Em624App {
    pub fn render_led_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let lang = self.config.language;
        let theme = self.config.theme;
        let time = ui.input(|i| i.time);

        let cur_mode = self.profile.get_led_mode();
        let cur_speed = self.profile.get_led_speed();
        let cur_brightness_half = self.profile.get_led_brightness() == 1;
        let (_num_stages, cur_stage_idx) = self.profile.get_active_dpi_config();
        let cur_stage_color = self.profile.dpi_stages[cur_stage_idx as usize % 6]
            .color
            .clone();

        let speed_factor = 0.5 + f64::from(cur_speed) * 0.45;
        let bright_mult = if cur_brightness_half {
            0.55_f32
        } else {
            1.0_f32
        };

        if cur_mode != 6 {
            ui.ctx().request_repaint();
        }

        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let content_w = (avail_w - 28.0).clamp(300.0, MAX_STUDIO_WIDTH);
        let side_margin = ((avail_w - content_w) * 0.5).max(8.0);

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(side_margin);
            ui.vertical(|ui| {
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                self.render_led_header(
                    ui,
                    &pal,
                    lang,
                    cur_mode,
                    cur_speed,
                    cur_brightness_half,
                    &cur_stage_color,
                    speed_factor,
                    bright_mult,
                    time,
                );
                ui.add_space(10.0);

                let sim_card_h = (avail_h - 115.0).clamp(320.0, 440.0);
                if content_w >= 660.0 {
                    let sim_card_w = (content_w * 0.36).clamp(270.0, 345.0);
                    let gap = 14.0;
                    let controls_w = (content_w - sim_card_w - gap).max(320.0);

                    ui.horizontal_top(|ui| {
                        self.render_led_simulator_card(
                            ui,
                            &pal,
                            sim_card_w,
                            sim_card_h,
                            cur_mode,
                            cur_brightness_half,
                            &cur_stage_color,
                            speed_factor,
                            bright_mult,
                            time,
                        );
                        ui.add_space(gap);
                        ui.vertical(|ui| {
                            ui.set_min_width(controls_w);
                            ui.set_max_width(controls_w);
                            self.render_led_controls_column(
                                ui,
                                &pal,
                                theme,
                                lang,
                                controls_w,
                                cur_mode,
                                cur_speed,
                                cur_brightness_half,
                                cur_stage_idx,
                            );
                        });
                    });
                } else {
                    self.render_led_simulator_card(
                        ui,
                        &pal,
                        content_w,
                        sim_card_h,
                        cur_mode,
                        cur_brightness_half,
                        &cur_stage_color,
                        speed_factor,
                        bright_mult,
                        time,
                    );
                    ui.add_space(10.0);
                    self.render_led_controls_column(
                        ui,
                        &pal,
                        theme,
                        lang,
                        content_w,
                        cur_mode,
                        cur_speed,
                        cur_brightness_half,
                        cur_stage_idx,
                    );
                }

                ui.add_space(10.0);
            });
            ui.add_space(side_margin);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_led_header(
        &self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        lang: Language,
        cur_mode: u8,
        cur_speed: u8,
        cur_brightness_half: bool,
        stage_color: &RgbColor,
        speed_factor: f64,
        bright_mult: f32,
        time: f64,
    ) {
        let swatch = if cur_mode == 6 {
            Color32::from_rgb(65, 72, 85)
        } else {
            sample_led_color(
                cur_mode,
                speed_factor,
                bright_mult,
                stage_color,
                time,
                0.5,
                0.0,
            )
        };

        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(Strings::tab_led(lang))
                    .strong()
                    .size(21.0)
                    .color(pal.text_primary),
            );
            ui.add_space(2.0);
            let sync_mode_hint = if self.config.auto_sync_led {
                tr(
                    lang,
                    "Auto-Sync LED: ON (changes send immediately)",
                    "Tự đồng bộ LED: BẬT (gửi xuống chuột ngay khi chỉnh)",
                )
            } else {
                tr(
                    lang,
                    "Auto-Sync LED: OFF (edits stage locally until Flash or Force Resync in App Settings)",
                    "Tự đồng bộ LED: TẮT (chỉ lưu tạm tới khi Nạp vào chuột hoặc Đồng bộ lại)",
                )
            };
            ui.label(
                RichText::new(format!(
                    "{} | {sync_mode_hint}",
                    tr(
                        lang,
                        "Multi-zone RGB simulator, 7 hardware modes, speed, brightness & DPI colors",
                        "Mô phỏng RGB đa vùng, 7 chế độ phần cứng, tốc độ, độ sáng & màu DPI",
                    )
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
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.5, swatch);
                        ui.label(
                            RichText::new(format!(
                                "{}  |  {} {}/8  |  {} {}",
                                Strings::led_mode_name(lang, cur_mode),
                                tr(lang, "Speed", "Tốc độ"),
                                cur_speed,
                                tr(lang, "Brightness", "Độ sáng"),
                                if cur_brightness_half { "50%" } else { "100%" }
                            ))
                            .monospace()
                            .size(11.0)
                            .color(pal.text_primary),
                        );
                    });
                });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_led_simulator_card(
        &self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        card_w: f32,
        card_h: f32,
        cur_mode: u8,
        _cur_brightness_half: bool,
        stage_color: &RgbColor,
        speed_factor: f64,
        bright_mult: f32,
        time: f64,
    ) {
        let inner_w = (card_w - 24.0).max(180.0);
        let sim_h = (card_h - 24.0).max(280.0);

        egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.0, pal.card_border))
            .corner_radius(10.0)
            .inner_margin(Margin::symmetric(12, 12))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);

                    let (sim_rect, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, sim_h), egui::Sense::hover());
                    let painter = ui.painter_at(sim_rect);

                    painter.rect(
                        sim_rect,
                        8.0,
                        Color32::from_rgb(12, 15, 22),
                        Stroke::new(1.0_f32, pal.card_border),
                        egui::StrokeKind::Middle,
                    );

                    let mouse_aspect = 296.0 / 522.0;
                    let max_h = (sim_rect.height() - 20.0).max(180.0);
                    let max_w = (sim_rect.width() - 20.0).max(140.0);
                    let (img_w, img_h) = if max_w / max_h > mouse_aspect {
                        (max_h * mouse_aspect, max_h)
                    } else {
                        (max_w, max_w / mouse_aspect)
                    };
                    let img_rect =
                        Rect::from_center_size(sim_rect.center(), Vec2::new(img_w, img_h));

                    // Use desaturated LED-OFF chassis base so only active simulator illumination glows.
                    let base_tex = self
                        .mouse_led_off_texture
                        .as_ref()
                        .or(self.mouse_texture.as_ref());
                    if let Some(tex) = base_tex {
                        painter.image(
                            tex.id(),
                            img_rect,
                            Rect::from_min_max(
                                Pos2::new(CROP_U_MIN, CROP_V_MIN),
                                Pos2::new(CROP_U_MAX, CROP_V_MAX),
                            ),
                            Color32::WHITE,
                        );
                    }

                    if cur_mode != 6 {
                        let scale = (img_h / 360.0).clamp(0.65, 1.35);

                        draw_led_strip(
                            &painter,
                            img_rect,
                            LEFT_SIDE_STRIP,
                            scale,
                            -1.0,
                            cur_mode,
                            speed_factor,
                            bright_mult,
                            stage_color,
                            time,
                        );
                        draw_led_strip(
                            &painter,
                            img_rect,
                            RIGHT_SIDE_STRIP,
                            scale,
                            1.0,
                            cur_mode,
                            speed_factor,
                            bright_mult,
                            stage_color,
                            time,
                        );

                        draw_led_strip(
                            &painter,
                            img_rect,
                            SCROLL_LEFT_RIM,
                            scale * 0.72,
                            -0.4,
                            cur_mode,
                            speed_factor,
                            bright_mult,
                            stage_color,
                            time,
                        );
                        draw_led_strip(
                            &painter,
                            img_rect,
                            SCROLL_RIGHT_RIM,
                            scale * 0.72,
                            0.4,
                            cur_mode,
                            speed_factor,
                            bright_mult,
                            stage_color,
                            time,
                        );

                        for seg in [
                            DPI_LEFT_ARC,
                            DPI_RIGHT_ARC,
                            DPI_TOP_CAP,
                            DPI_BOTTOM_CAP,
                            DPI_CENTER_BAR,
                        ] {
                            draw_led_strip(
                                &painter,
                                img_rect,
                                seg,
                                scale * 0.60,
                                0.0,
                                cur_mode,
                                speed_factor,
                                bright_mult,
                                stage_color,
                                time,
                            );
                        }

                        let logo_tint = sample_led_color(
                            cur_mode,
                            speed_factor,
                            bright_mult,
                            stage_color,
                            time,
                            0.82,
                            0.0,
                        );
                        let logo_rect = Rect::from_min_max(
                            uv_to_pos(img_rect, LOGO_UV_MIN_X, LOGO_UV_MIN_Y),
                            uv_to_pos(img_rect, LOGO_UV_MAX_X, LOGO_UV_MAX_Y),
                        );
                        if let Some(ref mask_tex) = self.mouse_logo_mask_texture {
                            let soft_glow = glow_premultiplied(logo_tint, 0.55, 110);
                            painter.image(
                                mask_tex.id(),
                                logo_rect.expand(2.0 * scale),
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                soft_glow,
                            );
                            painter.image(
                                mask_tex.id(),
                                logo_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                logo_tint,
                            );
                        }
                    }
                });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_led_controls_column(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        theme: ThemeMode,
        lang: Language,
        col_w: f32,
        cur_mode: u8,
        cur_speed: u8,
        cur_brightness_half: bool,
        cur_stage_idx: u8,
    ) {
        // Card 1: Hardware Illumination Modes
        // Hardware LED registers: 0x00A5 / 0x03F8 + commit 0x40 0x01 0x07 0xB4.
        studio_card(
            ui,
            pal,
            col_w,
            tr(
                lang,
                "Hardware Illumination Modes",
                "Chế độ Chiếu sáng Phần cứng",
            ),
            tr(
                lang,
                "Select onboard lighting effect for all mouse illumination zones",
                "Chọn hiệu ứng đèn cho tất cả vùng LED trên thân chuột",
            ),
            |ui, inner_w| {
                let mut selected_mode = None;
                let cols = if inner_w >= 430.0 { 2 } else { 1 };
                let card_w = if cols == 2 {
                    ((inner_w - 8.0) * 0.5).max(180.0)
                } else {
                    inner_w
                };

                egui::Grid::new("led_mode_grid")
                    .num_columns(cols)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for (idx, m_val) in (0u8..=6u8).enumerate() {
                            let title = Strings::led_mode_name(lang, m_val);
                            let desc = Strings::led_mode_desc(lang, m_val);
                            let is_active = cur_mode == m_val;
                            let bg = if is_active { pal.panel_bg } else { pal.card_bg };
                            let border = if is_active {
                                pal.accent
                            } else {
                                pal.card_border
                            };

                            let (rect, resp) = ui
                                .allocate_exact_size(Vec2::new(card_w, 46.0), egui::Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                selected_mode = Some(m_val);
                            }

                            let p = ui.painter_at(rect);
                            p.rect(
                                rect,
                                7.0,
                                bg,
                                Stroke::new(if is_active { 1.6 } else { 1.0 }, border),
                                egui::StrokeKind::Middle,
                            );

                            let dot_col = if is_active {
                                pal.accent
                            } else {
                                pal.card_border
                            };
                            p.circle_filled(
                                Pos2::new(rect.min.x + 15.0, rect.center().y),
                                4.5,
                                dot_col,
                            );
                            p.text(
                                Pos2::new(rect.min.x + 28.0, rect.min.y + 15.0),
                                egui::Align2::LEFT_CENTER,
                                title,
                                egui::FontId::proportional(12.5),
                                if is_active {
                                    pal.accent
                                } else {
                                    pal.text_primary
                                },
                            );
                            p.text(
                                Pos2::new(rect.min.x + 28.0, rect.min.y + 32.0),
                                egui::Align2::LEFT_CENTER,
                                desc,
                                egui::FontId::proportional(10.0),
                                pal.text_secondary,
                            );

                            if cols == 1 || (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });

                if let Some(m) = selected_mode {
                    self.profile.set_led_mode(m);
                    let m_name = Strings::led_mode_name(lang, m);
                    self.log_debug(&format!("[UI_LED] mode={} ({})", m, m_name));
                    let desc = match lang {
                        Language::English => format!("Mode {} ({})", m, m_name),
                        Language::Vietnamese => format!("Chế độ {} ({})", m, m_name),
                    };
                    self.sync_led_and_forward(&desc);
                }
            },
        );

        ui.add_space(12.0);

        // Card 2: Speed & Brightness
        studio_card(
            ui,
            pal,
            col_w,
            tr(lang, "Speed & Brightness", "Tốc độ & Độ sáng"),
            tr(
                lang,
                "Tune hardware animation rate (1..=8) and output intensity",
                "Điều chỉnh tốc độ hiệu ứng (1..=8) và cường độ sáng",
            ),
            |ui, inner_w| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(lang, "Animation Speed:", "Tốc độ hiệu ứng:")).strong(),
                    );
                    let mut s = cur_speed;
                    let resp = ui.add(egui::Slider::new(&mut s, 1..=8).show_value(true));
                    if resp.changed() {
                        self.profile.set_led_speed(s);
                    }
                    if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                        self.log_debug(&format!("[UI_LED] speed={s}/8"));
                        let desc = match lang {
                            Language::English => format!("Speed Step {}", s),
                            Language::Vietnamese => format!("Tốc độ mức {}", s),
                        };
                        self.sync_led_and_forward(&desc);
                    }
                    let cycle_ms = 7000 - (u32::from(s) * 750);
                    ui.label(
                        RichText::new(match lang {
                            Language::English => format!("(~{} ms cycle)", cycle_ms),
                            Language::Vietnamese => format!("(~{} ms/chu kỳ)", cycle_ms),
                        })
                        .small()
                        .color(pal.text_secondary),
                    );
                });

                ui.add_space(10.0);
                let is_full = !cur_brightness_half;
                let pill_w = ((inner_w - 8.0) * 0.5).clamp(130.0, 260.0);
                let text_on_accent = if theme == ThemeMode::LightWhite {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let full_btn = egui::Button::new(icon_label_colored(
                        Icon::Lightbulb,
                        tr(lang, "100% Full Brightness", "Sáng tối đa (100%)"),
                        if is_full {
                            text_on_accent
                        } else {
                            pal.text_primary
                        },
                    ))
                    .fill(if is_full { pal.accent } else { pal.panel_bg })
                    .stroke(Stroke::new(
                        1.0,
                        if is_full { pal.accent } else { pal.card_border },
                    ))
                    .corner_radius(6.0);
                    if ui.add_sized(Vec2::new(pill_w, 30.0), full_btn).clicked() && !is_full {
                        self.profile.set_led_brightness(false);
                        // Register 0x03F9 bit 7 cleared (0x04 = Full).
                        self.log_debug("[UI_LED] brightness=100% (0x03F9=0x04)");
                        self.sync_led_and_forward(tr(lang, "Brightness 100%", "Độ sáng 100%"));
                    }

                    let half_btn = egui::Button::new(
                        RichText::new(tr(lang, "50% Half Brightness", "Giảm sáng (50%)"))
                            .strong()
                            .size(11.5)
                            .color(if !is_full {
                                text_on_accent
                            } else {
                                pal.text_primary
                            }),
                    )
                    .fill(if !is_full { pal.accent } else { pal.panel_bg })
                    .stroke(Stroke::new(
                        1.0,
                        if !is_full {
                            pal.accent
                        } else {
                            pal.card_border
                        },
                    ))
                    .corner_radius(6.0);
                    if ui.add_sized(Vec2::new(pill_w, 30.0), half_btn).clicked() && is_full {
                        self.profile.set_led_brightness(true);
                        // Register 0x03F9 bit 7 set (0x84 = Half).
                        self.log_debug("[UI_LED] brightness=50% (0x03F9=0x84)");
                        self.sync_led_and_forward(tr(lang, "Brightness 50%", "Độ sáng 50%"));
                    }
                });
            },
        );

        ui.add_space(12.0);

        // Card 3: DPI Stage RGB Colors
        // Per-stage RGB color table: 0x0057..0x0068.
        studio_card(
            ui,
            pal,
            col_w,
            tr(lang, "DPI Stage RGB Colors", "Màu RGB theo Mức DPI"),
            tr(
                lang,
                "Per-stage indicator & CPI Breathing color",
                "Màu hiển thị cho từng mức DPI & chế độ Nhấp nháy CPI",
            ),
            |ui, inner_w| {
                let cols = if inner_w >= 430.0 { 3 } else { 2 };
                let tile_w = ((inner_w - 8.0 * (cols - 1) as f32) / cols as f32).max(115.0);

                egui::Grid::new("dpi_stage_rgb_grid")
                    .num_columns(cols)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for i in 0..6 {
                            let c = self.profile.dpi_stages[i].color.clone();
                            let dpi_val = self.profile.dpi_stages[i].approx_dpi;
                            let is_cur = usize::from(cur_stage_idx) == i;
                            let mut rgb = [c.r, c.g, c.b];

                            egui::Frame::NONE
                                .fill(pal.panel_bg)
                                .stroke(Stroke::new(
                                    if is_cur { 1.4 } else { 1.0 },
                                    if is_cur { pal.accent } else { pal.card_border },
                                ))
                                .corner_radius(7.0)
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_min_width((tile_w - 16.0).max(95.0));
                                    ui.set_max_width((tile_w - 16.0).max(95.0));
                                    ui.horizontal(|ui| {
                                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                                            self.profile.set_stage_color(
                                                i,
                                                RgbColor {
                                                    r: rgb[0],
                                                    g: rgb[1],
                                                    b: rgb[2],
                                                },
                                            );
                                            self.log_debug(&format!(
                                                "[UI_LED] stage={} color=#{:02X}{:02X}{:02X}",
                                                i + 1,
                                                rgb[0],
                                                rgb[1],
                                                rgb[2]
                                            ));
                                            let desc = match lang {
                                                Language::English => {
                                                    format!("Stage {} Color", i + 1)
                                                }
                                                Language::Vietnamese => {
                                                    format!("Màu Mức {}", i + 1)
                                                }
                                            };
                                            self.sync_led_and_forward(&desc);
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(match lang {
                                                    Language::English => {
                                                        format!("Stage {} ({} DPI)", i + 1, dpi_val)
                                                    }
                                                    Language::Vietnamese => {
                                                        format!("Mức {} ({} DPI)", i + 1, dpi_val)
                                                    }
                                                })
                                                .strong()
                                                .size(11.0)
                                                .color(if is_cur {
                                                    pal.accent
                                                } else {
                                                    pal.text_primary
                                                }),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "#{:02X}{:02X}{:02X}",
                                                    rgb[0], rgb[1], rgb[2]
                                                ))
                                                .monospace()
                                                .size(10.0)
                                                .color(pal.text_secondary),
                                            );
                                        });
                                    });
                                });

                            if (i + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            },
        );
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h * 6.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;

    let (r, g, b) = match (h * 6.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    [
        ((r + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).clamp(0.0, 255.0) as u8,
    ]
}
