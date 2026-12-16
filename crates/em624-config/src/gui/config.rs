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

fn default_true() -> bool {
    true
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
    #[serde(default)]
    pub auto_scale: bool,
    #[serde(default)]
    pub show_macro_budget: bool,
    #[serde(default = "default_true")]
    pub hybrid_flash_replug: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ui_scale: 1.00,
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
            auto_scale: false,
            show_macro_budget: false,
            hybrid_flash_replug: true,
        }
    }
}

const MAX_CONFIG_BYTES: usize = 128 * 1024;

#[cfg(any(windows, test))]
fn data_dir_for_executable(executable_path: &Path) -> PathBuf {
    executable_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("em624")
}

fn default_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        match std::env::current_exe() {
            Ok(executable_path) => return data_dir_for_executable(&executable_path),
            Err(error) => em624_driver::debug_log::log(
                "SEC_CFG",
                &format!("failed to resolve executable path for data directory: {error}"),
            ),
        }
    }

    PathBuf::from("em624")
}

fn read_bounded_string(path: &Path, max_bytes: usize) -> Option<String> {
    use std::io::Read as _;
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > max_bytes {
        em624_driver::debug_log::log(
            "SEC_CFG",
            &format!(
                "rejected oversized config file {} (> {max_bytes} bytes)",
                path.display()
            ),
        );
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn is_safe_pointer_target(path: &Path) -> bool {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        em624_driver::debug_log::log(
            "SEC_CFG",
            &format!(
                "rejected unsafe config pointer traversal: {}",
                path.display()
            ),
        );
        return false;
    }
    if path.file_name().and_then(|n| n.to_str()) != Some("settings.json") {
        em624_driver::debug_log::log(
            "SEC_CFG",
            &format!(
                "rejected pointer target with unexpected filename: {}",
                path.display()
            ),
        );
        return false;
    }
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            em624_driver::debug_log::log(
                "SEC_CFG",
                &format!("rejected symlink pointer target: {}", path.display()),
            );
            return false;
        }
    }
    true
}

fn atomic_write_bytes(path: &Path, bytes: &[u8], restrict_mode: bool) -> std::io::Result<()> {
    use std::io::Write as _;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let tmp = parent.join(format!(".{name}.tmp.{}", std::process::id()));

    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if restrict_mode {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let _ = restrict_mode;

    {
        let mut f = opts.open(&tmp)?;
        if let Err(e) = f.write_all(bytes).and_then(|()| f.flush()) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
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
        default_data_dir()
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
        default_data_dir().join(".config").join("settings_path.txt")
    }

    pub fn sanitize(&mut self) {
        let next_scale = if !self.ui_scale.is_finite() {
            1.00
        } else {
            self.ui_scale.clamp(0.75, 1.50)
        };
        if (next_scale - self.ui_scale).abs() > f32::EPSILON || !self.ui_scale.is_finite() {
            em624_driver::debug_log::log(
                "SEC_CFG",
                &format!("clamped ui_scale from {} to {next_scale}", self.ui_scale),
            );
            self.ui_scale = next_scale;
        }
    }

    pub fn load() -> Self {
        let ptr_file = Self::pointer_file();
        #[cfg(windows)]
        let (ptr_content, used_legacy_pointer) = {
            let current_pointer = read_bounded_string(&ptr_file, 4096);
            let legacy_pointer = Path::new("em624/.config/settings_path.txt");
            if current_pointer.is_some() || legacy_pointer == ptr_file.as_path() {
                (current_pointer, false)
            } else {
                let legacy_content = read_bounded_string(legacy_pointer, 4096);
                let used_legacy = legacy_content.is_some();
                (legacy_content, used_legacy)
            }
        };
        #[cfg(not(windows))]
        let ptr_content = read_bounded_string(&ptr_file, 4096);
        if let Some(ptr_content) = ptr_content {
            let target_cfg = PathBuf::from(ptr_content.trim());
            if is_safe_pointer_target(&target_cfg) && target_cfg.exists() {
                if let Some(data) = read_bounded_string(&target_cfg, MAX_CONFIG_BYTES) {
                    if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&data) {
                        cfg.sanitize();
                        #[cfg(windows)]
                        if used_legacy_pointer {
                            cfg.save();
                        }
                        return cfg;
                    }
                }
            }
        }

        let default_path = default_data_dir().join(".config").join("settings.json");
        if let Some(data) = read_bounded_string(&default_path, MAX_CONFIG_BYTES) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&data) {
                cfg.sanitize();
                return cfg;
            }
        }

        let legacy_path = Path::new(".config/settings.json");
        if let Some(data) = read_bounded_string(legacy_path, MAX_CONFIG_BYTES) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&data) {
                cfg.sanitize();
                cfg.save();
                return cfg;
            }
        }

        #[cfg(windows)]
        {
            let legacy_path = Path::new("em624/.config/settings.json");
            let current_default_path = default_data_dir().join(".config").join("settings.json");
            if legacy_path != current_default_path.as_path() {
                if let Some(data) = read_bounded_string(legacy_path, MAX_CONFIG_BYTES) {
                    if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&data) {
                        cfg.sanitize();
                        cfg.save();
                        return cfg;
                    }
                }
            }
        }

        let cfg = Self::default();
        cfg.save();
        cfg
    }

    pub fn save(&self) {
        let mut clean = self.clone();
        clean.sanitize();
        let dir = clean.config_dir();
        let settings_path = dir.join("settings.json");
        if let Ok(json) = serde_json::to_string_pretty(&clean) {
            if let Err(e) = atomic_write_bytes(&settings_path, json.as_bytes(), true) {
                em624_driver::debug_log::log(
                    "SEC_CFG",
                    &format!("failed atomic write of {}: {e}", settings_path.display()),
                );
            }
        }

        if let Some(ref _custom) = clean.custom_data_dir {
            let _ = atomic_write_bytes(
                &Self::pointer_file(),
                settings_path.to_string_lossy().as_bytes(),
                false,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_directory_is_next_to_executable() {
        let executable_path = Path::new("app").join("em624-config.exe");
        assert_eq!(
            data_dir_for_executable(&executable_path),
            Path::new("app").join("em624")
        );
    }

    #[test]
    fn hybrid_flash_replug_defaults_true_for_legacy_json() {
        let cfg: AppConfig = serde_json::from_str(r#"{"ui_scale": 1.0}"#).unwrap();
        assert!(cfg.hybrid_flash_replug);
    }

    #[test]
    fn sanitize_clamps_invalid_ui_scale() {
        let mut cfg = AppConfig {
            ui_scale: 9.5,
            ..Default::default()
        };
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.50).abs() < f32::EPSILON);

        cfg.ui_scale = f32::NAN;
        cfg.sanitize();
        assert!((cfg.ui_scale - 1.00).abs() < f32::EPSILON);
    }

    #[test]
    fn rejects_unsafe_pointer_targets() {
        assert!(!is_safe_pointer_target(Path::new(
            "../outside/settings.json"
        )));
        assert!(!is_safe_pointer_target(Path::new("/tmp/other.json")));
        assert!(is_safe_pointer_target(Path::new(
            "/tmp/em624/.config/settings.json"
        )));
    }
}
