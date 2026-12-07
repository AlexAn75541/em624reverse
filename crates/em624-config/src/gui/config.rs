use crate::i18n::Language;
use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum Tab {
    GameMode,
    OfficeMode,
    Advanced,
    LedLighting,
    MacroManager,
    Settings,
}

#[derive(Default, Debug, PartialEq, Clone, Copy, Serialize, Deserialize)]
pub enum ThemeMode {
    PitchBlackOled,
    #[default]
    Windows11Dark,
    LightWhite,
}

#[allow(dead_code)]
pub struct ThemePalette {
    pub bg_base: Color32,
    pub panel_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub mouse_bg: Color32,
    pub badge_bg: Color32,
    pub badge_text: Color32,
    pub badge_border: Color32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct AppConfig {
    pub ui_scale: f32,
    pub debug_mode: bool,
    pub last_profile: Option<String>,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub custom_data_dir: Option<String>,
    #[serde(default)]
    pub allow_stage_6: bool,
    #[serde(default)]
    pub show_mode_switcher: bool,
    #[serde(default)]
    pub custom_font_name: Option<String>,
    #[serde(default)]
    pub free_window_resize: bool,
    #[serde(default)]
    pub auto_sync_led: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ui_scale: 1.25,
            debug_mode: false,
            last_profile: None,
            theme: ThemeMode::Windows11Dark,
            language: Language::English,
            custom_data_dir: None,
            allow_stage_6: false,
            show_mode_switcher: false,
            custom_font_name: None,
            free_window_resize: false,
            auto_sync_led: false,
        }
    }
}

impl AppConfig {
    pub fn data_dir(&self) -> PathBuf {
        self.get_master_data_dir()
    }

    pub fn fonts_dir(&self) -> PathBuf {
        self.get_master_data_dir().join(".fonts")
    }

    pub fn get_master_data_dir(&self) -> PathBuf {
        if let Some(ref custom) = self.custom_data_dir {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.file_name().map(|n| n == "em624").unwrap_or(false) {
                    return p;
                } else {
                    return p.join("em624");
                }
            }
        }
        PathBuf::from("em624")
    }

    pub fn config_dir(&self) -> PathBuf {
        self.get_master_data_dir().join(".config")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.get_master_data_dir().join(".cache")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.get_master_data_dir().join(".logs")
    }

    pub fn pointer_file() -> PathBuf {
        PathBuf::from("em624/.config/settings_path.txt")
    }

    pub fn load() -> Self {
        let ptr_file = Self::pointer_file();
        if let Ok(ptr_content) = fs::read_to_string(&ptr_file) {
            let target_cfg = PathBuf::from(ptr_content.trim());
            if target_cfg.exists() {
                if let Ok(data) = fs::read_to_string(&target_cfg) {
                    if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
                        return cfg;
                    }
                }
            }
        }

        let default_path = Path::new("em624/.config/settings.json");
        if let Ok(data) = fs::read_to_string(default_path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
                return cfg;
            }
        }

        let legacy_path = Path::new(".config/settings.json");
        if let Ok(data) = fs::read_to_string(legacy_path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
                cfg.save();
                return cfg;
            }
        }

        let cfg = Self::default();
        cfg.save();
        cfg
    }

    pub fn save(&self) {
        let dir = self.config_dir();
        let _ = fs::create_dir_all(&dir);
        let settings_path = dir.join("settings.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(&settings_path, json);
        }

        if let Some(ref _custom) = self.custom_data_dir {
            let _ = fs::create_dir_all("em624/.config");
            let _ = fs::write(
                Self::pointer_file(),
                settings_path.to_string_lossy().as_bytes(),
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Gamepad,
    Briefcase,
    Cogs,
    Lightbulb,
    Code,
    Settings,
    Download,
    Upload,
    FolderOpen,
    Save,
    Refresh,
    Check,
    Times,
    Terminal,
    Search,
    UsbReplug,
}

impl Icon {
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Gamepad => "\u{f11b}",
            Self::Briefcase => "\u{f0b1}",
            Self::Cogs => "\u{f085}",
            Self::Lightbulb => "\u{f0eb}",
            Self::Code => "\u{f121}",
            Self::Settings => "\u{f013}",
            Self::Download => "\u{f019}",
            Self::Upload => "\u{f093}",
            Self::FolderOpen => "\u{f07c}",
            Self::Save => "\u{f0c7}",
            Self::Refresh => "\u{f021}",
            Self::Check => "\u{f00c}",
            Self::Times => "\u{f00d}",
            Self::Terminal => "\u{f120}",
            Self::Search => "\u{f002}",
            Self::UsbReplug => "\u{f1e6}",
        }
    }

    pub const fn gap_ratio(self) -> f32 {
        match self {
            Self::Code
            | Self::Cogs
            | Self::Gamepad
            | Self::FolderOpen
            | Self::Terminal
            | Self::Briefcase
            | Self::UsbReplug => 1.05,
            _ => 0.72,
        }
    }
}

pub fn icon_text(icon: Icon, text: &str, size: f32, color: Option<Color32>) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::default();
    let icon_fmt = egui::TextFormat {
        font_id: egui::FontId::monospace(size * 0.90),
        color: color.unwrap_or(Color32::PLACEHOLDER),
        ..Default::default()
    };
    let text_fmt = egui::TextFormat {
        font_id: egui::FontId::proportional(size),
        color: color.unwrap_or(Color32::PLACEHOLDER),
        ..Default::default()
    };
    job.append(&format!("{} ", icon.glyph()), 0.0, icon_fmt);
    job.append(text, (size * icon.gap_ratio()).max(10.0), text_fmt);
    egui::WidgetText::from(job)
}

pub fn icon_label_sized(
    icon: Icon,
    text: &str,
    size: f32,
    color: Option<Color32>,
) -> egui::WidgetText {
    icon_text(icon, text, size, color)
}

pub fn icon_label(icon: Icon, text: &str) -> egui::WidgetText {
    icon_text(icon, text, 14.0, None)
}

pub fn icon_label_colored(icon: Icon, text: &str, color: Color32) -> egui::WidgetText {
    icon_text(icon, text, 14.0, Some(color))
}

pub fn sanitize_font_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn configure_fonts(ctx: &egui::Context, custom_font: Option<(&str, &[u8])>) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "Dosis-Bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../../../../assets/fonts/Dosis-Bold.ttf"))
            .into(),
    );

    fonts.font_data.insert(
        "CascadiaMono-NF".to_owned(),
        egui::FontData::from_static(include_bytes!(
            "../../../../assets/fonts/CaskaydiaMonoNerdFont-Bold.ttf"
        ))
        .into(),
    );

    let mut prop = Vec::new();
    let mut mono = Vec::new();

    if let Some((custom_name, custom_bytes)) = custom_font {
        fonts.font_data.insert(
            custom_name.to_owned(),
            egui::FontData::from_owned(custom_bytes.to_vec()).into(),
        );
        prop.push(custom_name.to_owned());
        mono.push(custom_name.to_owned());
    }

    prop.push("Dosis-Bold".to_owned());
    prop.push("CascadiaMono-NF".to_owned());

    mono.push("CascadiaMono-NF".to_owned());
    mono.push("Dosis-Bold".to_owned());

    fonts.families.insert(egui::FontFamily::Proportional, prop);
    fonts.families.insert(egui::FontFamily::Monospace, mono);

    ctx.set_fonts(fonts);
}

pub fn format_time_date_log() -> String {
    let now = chrono::Local::now();
    now.format("%H-%M-%S_%Y-%m-%d.log").to_string()
}

pub fn trim_working_set() {
    em624_driver::platform::trim_working_set();
}
