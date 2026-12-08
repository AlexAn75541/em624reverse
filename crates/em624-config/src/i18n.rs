use em624_driver::macro_engine::{ModifierKey, MouseButton};
use em624_driver::profile::{format_hid_key_name, format_modifiers};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::Vietnamese];

    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Vietnamese => "Tiếng Việt",
        }
    }
}

/// Pick localized text by active `Language`. Exhaustive `match` guarantees
/// compile-time enforcement whenever a new language is added.
#[inline]
pub fn tr<'a>(lang: Language, en: &'a str, vi: &'a str) -> &'a str {
    match lang {
        Language::English => en,
        Language::Vietnamese => vi,
    }
}

pub struct Strings;

impl Strings {
    pub fn app_subtitle(lang: Language) -> &'static str {
        match lang {
            Language::English => "GAMING MOUSE CONFIGURATOR",
            Language::Vietnamese => "TRÌNH CẤU HÌNH CHUỘT GAMING",
        }
    }

    pub fn tab_game(lang: Language) -> &'static str {
        match lang {
            Language::English => "Game Mode",
            Language::Vietnamese => "Chế độ Game",
        }
    }

    pub fn tab_office(lang: Language) -> &'static str {
        match lang {
            Language::English => "Office Mode",
            Language::Vietnamese => "Chế độ Văn phòng",
        }
    }

    pub fn tab_advanced(lang: Language) -> &'static str {
        match lang {
            Language::English => "Advanced",
            Language::Vietnamese => "Nâng cao",
        }
    }

    pub fn tab_led(lang: Language) -> &'static str {
        match lang {
            Language::English => "LED Lighting",
            Language::Vietnamese => "Đèn LED RGB",
        }
    }

    pub fn tab_macro(lang: Language) -> &'static str {
        match lang {
            Language::English => "Macro Manager",
            Language::Vietnamese => "Quản lý Macro",
        }
    }

    pub fn tab_settings(lang: Language) -> &'static str {
        match lang {
            Language::English => "App Settings",
            Language::Vietnamese => "Cài đặt Ứng dụng",
        }
    }

    pub fn connected(lang: Language) -> &'static str {
        match lang {
            Language::English => "CONNECTED",
            Language::Vietnamese => "ĐÃ KẾT NỐI",
        }
    }

    pub fn disconnected(lang: Language) -> &'static str {
        match lang {
            Language::English => "DISCONNECTED",
            Language::Vietnamese => "CHƯA KẾT NỐI",
        }
    }

    pub fn check_connection(lang: Language) -> &'static str {
        match lang {
            Language::English => "Check Connection",
            Language::Vietnamese => "Kiểm tra kết nối",
        }
    }

    pub fn btn_read(lang: Language) -> &'static str {
        match lang {
            Language::English => "Read from Mouse",
            Language::Vietnamese => "Đọc từ chuột",
        }
    }

    pub fn btn_flash(lang: Language) -> &'static str {
        match lang {
            Language::English => "Flash to Mouse",
            Language::Vietnamese => "Nạp vào chuột",
        }
    }

    pub fn btn_flash_and_replug(lang: Language) -> &'static str {
        match lang {
            Language::English => "Flash & Soft-Replug",
            Language::Vietnamese => "Nạp & Cắm lại mềm",
        }
    }

    pub fn active_apply_btn_name(lang: Language, hybrid: bool) -> &'static str {
        if hybrid {
            Self::btn_flash_and_replug(lang)
        } else {
            Self::btn_flash(lang)
        }
    }

    pub fn btn_mode_gaming(lang: Language) -> &'static str {
        match lang {
            Language::English => "Mode: [Gaming]",
            Language::Vietnamese => "Chế độ: [Game]",
        }
    }

    pub fn btn_mode_office(lang: Language) -> &'static str {
        match lang {
            Language::English => "Mode: [Office]",
            Language::Vietnamese => "Chế độ: [Văn phòng]",
        }
    }

    pub fn btn_load(lang: Language) -> &'static str {
        match lang {
            Language::English => "Load Profile",
            Language::Vietnamese => "Mở hồ sơ",
        }
    }

    pub fn btn_save(lang: Language) -> &'static str {
        match lang {
            Language::English => "Save Profile",
            Language::Vietnamese => "Lưu hồ sơ",
        }
    }

    pub fn btn_export_bin(lang: Language) -> &'static str {
        match lang {
            Language::English => "Export Current Settings to .bin",
            Language::Vietnamese => "Xuất cài đặt hiện tại ra .bin",
        }
    }

    pub fn btn_export_bin_tooltip(lang: Language) -> &'static str {
        match lang {
            Language::English => {
                "Export profile as a 2048-byte .bin file fully compatible with the stock EM624 software"
            }
            Language::Vietnamese => {
                "Xuất hồ sơ dưới dạng tệp .bin 2048 byte tương thích 100% với phần mềm gốc EM624"
            }
        }
    }

    pub fn game_mode_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Gaming Mode Bindings",
            Language::Vietnamese => "Gán phím Chế độ Game",
        }
    }

    pub fn office_mode_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Office Mode Bindings",
            Language::Vietnamese => "Gán phím Chế độ Văn phòng",
        }
    }

    pub fn select_key_hint(lang: Language) -> &'static str {
        match lang {
            Language::English => {
                "Click a key to select, or double-click / press 'Change Key Bind' to remap:"
            }
            Language::Vietnamese => {
                "Nhấn để chọn phím, hoặc nhấp đúp / bấm 'Đổi phím gán' để cấu hình:"
            }
        }
    }

    pub fn change_key_bind_btn(lang: Language, slot_num: u8) -> String {
        match lang {
            Language::English => format!("Change Key Bind (Button [{}])", slot_num),
            Language::Vietnamese => format!("Đổi phím gán (Nút [{}])", slot_num),
        }
    }

    pub fn rebind_title(lang: Language, btn_num: u8, mode_name: &str) -> String {
        match lang {
            Language::English => format!("Remap Button [{}] ({})", btn_num, mode_name),
            Language::Vietnamese => format!("Gán lại chức năng Nút [{}] ({})", btn_num, mode_name),
        }
    }

    pub fn step1_cat(lang: Language) -> &'static str {
        match lang {
            Language::English => "Step 1: Pick Category",
            Language::Vietnamese => "Bước 1: Chọn nhóm chức năng",
        }
    }

    pub fn step2_key(lang: Language) -> &'static str {
        match lang {
            Language::English => "Step 2: Pick Key or Action",
            Language::Vietnamese => "Bước 2: Chọn phím hoặc tác vụ",
        }
    }

    pub fn done_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Done Keybinding",
            Language::Vietnamese => "Hoàn tất gán phím",
        }
    }

    pub fn cancel_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Cancel",
            Language::Vietnamese => "Hủy bỏ",
        }
    }

    pub fn settings_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Application Settings & Configuration",
            Language::Vietnamese => "Cài đặt Ứng dụng & Cấu hình",
        }
    }

    pub fn settings_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => {
                "Configure display theme, interface scaling, storage paths, and hardware diagnostics."
            }
            Language::Vietnamese => {
                "Định cấu hình giao diện, độ phóng đại, đường dẫn lưu trữ và chẩn đoán phần cứng."
            }
        }
    }

    pub fn lang_section_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Language / Ngôn ngữ",
            Language::Vietnamese => "Ngôn ngữ / Language",
        }
    }

    pub fn lang_section_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => "Select application display language:",
            Language::Vietnamese => "Chọn ngôn ngữ hiển thị giao diện:",
        }
    }

    pub fn theme_section_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Theme Palette",
            Language::Vietnamese => "Giao diện màu sắc",
        }
    }

    pub fn theme_section_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => "Select an interface appearance theme:",
            Language::Vietnamese => "Chọn chủ đề hiển thị giao diện:",
        }
    }

    pub fn scale_section_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Display Scale Factor",
            Language::Vietnamese => "Độ phóng đại hiển thị",
        }
    }

    pub fn scale_section_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => "Select a comfortable zoom level for your display resolution:",
            Language::Vietnamese => "Chọn mức thu phóng phù hợp với độ phân giải màn hình:",
        }
    }

    pub fn master_dir_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Master Data Directory (Multi-Install & Sync)",
            Language::Vietnamese => "Thư mục dữ liệu chính (Đồng bộ đa cài đặt)",
        }
    }

    pub fn master_dir_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => {
                "Configure central storage path for profiles, cache, logs, and settings:"
            }
            Language::Vietnamese => {
                "Định cấu hình đường dẫn lưu trữ hồ sơ, bộ nhớ đệm, nhật ký và cài đặt:"
            }
        }
    }

    pub fn dev_debug_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Developer & Debug Mode",
            Language::Vietnamese => "Chế độ Gỡ lỗi & Lập trình viên",
        }
    }

    pub fn dev_debug_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => {
                "Launch dedicated native OS terminal to view live hardware logs and USB HID packets:"
            }
            Language::Vietnamese => {
                "Mở cửa sổ dòng lệnh hệ thống để xem nhật ký phần cứng và gói tin USB HID trực tiếp:"
            }
        }
    }

    pub fn launch_terminal_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Launch Live Debug Terminal",
            Language::Vietnamese => "Mở Cửa sổ Gỡ lỗi Trực tiếp",
        }
    }

    pub fn safety_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Hardware Safety & Driver Features",
            Language::Vietnamese => "An toàn phần cứng & Tính năng Driver",
        }
    }

    pub fn safety_desc(lang: Language) -> &'static str {
        // Controls for SunplusIT SPCP6651B MCU and SPCP6662 optical sensor.
        match lang {
            Language::English => "Safety controls for mouse firmware and optical sensor:",
            Language::Vietnamese => "Kiểm soát an toàn cho firmware chuột và cảm biến quang học:",
        }
    }

    pub fn allow_s6_label(lang: Language) -> &'static str {
        match lang {
            Language::English => "Allow Experimental Stage 6 DPI (Bypass Safety Clamp)",
            Language::Vietnamese => "Cho phép Stage 6 DPI thử nghiệm (Bỏ giới hạn an toàn)",
        }
    }

    pub fn about_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "About E-DRA EM624 Configurator",
            Language::Vietnamese => "Giới thiệu E-DRA EM624 Configurator",
        }
    }

    pub fn about_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => "E-DRA EM624 Mouse Configurator is an open-source, lightweight native configurator paired with em624-driver and em624-cli, built by reverse-engineering the stock firmware and USB HID protocol. It provides fast, offline profile management, calibrated 15-step DPI tuning, switch remapping, hardware macros, and onboard profile flashing without web protocols or background bloat.",
            Language::Vietnamese => "E-DRA EM624 Mouse Configurator là trình cấu hình mã nguồn mở, siêu nhẹ đi kèm em624-driver và em624-cli, được phát triển bằng kỹ thuật dịch ngược firmware và giao thức USB HID. Hỗ trợ quản lý hồ sơ ngoại tuyến, tinh chỉnh 15 mức DPI chuẩn xác, gán lại nút bấm phần cứng, macro và nạp hồ sơ trực tiếp vào chuột không dùng giao thức web.",
        }
    }

    pub fn author(lang: Language) -> &'static str {
        match lang {
            Language::English => "Author:",
            Language::Vietnamese => "Tác giả:",
        }
    }

    pub fn github_repo(lang: Language) -> &'static str {
        match lang {
            Language::English => "GitHub Repository:",
            Language::Vietnamese => "Kho lưu trữ GitHub:",
        }
    }

    pub fn active_dev_warning_title(lang: Language) -> &'static str {
        // Legacy notice title kept commented out per project status update:
        // "HARDWARE SAFETY NOTICE: E-DRA EM624 DRIVER" / "LƯU Ý AN TOÀN PHẦN CỨNG: TRÌNH ĐIỀU KHIỂN E-DRA EM624"
        match lang {
            Language::English => "HARDWARE SAFETY & DEVELOPMENT STATUS",
            Language::Vietnamese => "AN TOÀN PHẦN CỨNG & TRẠNG THÁI PHÁT TRIỂN",
        }
    }

    pub fn active_dev_warning_body(lang: Language) -> &'static str {
        // Legacy warning body kept commented out:
        // "Always inspect custom profiles before flashing. If optical tracking axes or button mappings behave unexpectedly after flashing, use the recovery actions below or restore DailyUse.em624 via em624-cli."
        // "Luôn kiểm tra hồ sơ trước khi nạp vào chuột. Nếu hướng cảm biến hoặc nút bấm hoạt động bất thường sau khi nạp, dùng công cụ khôi phục bên dưới hoặc nạp lại DailyUse.em624 bằng em624-cli."
        // Hardware refs: 2048B EEPROM, orientation register 0x0006=0x7F, macro region 0x01F0..0x03EF.
        match lang {
            Language::English => "Verified: Onboard profile read/write/checksums, DPI stages, LED modes/speed/brightness, keybinds, sensor orientation guard, macro packing, and firmware soft-replug. Unfinished / awaiting hardware check: USB Polling Rate, Fire Key auxiliary burst, and Linux pointer speed.",
            Language::Vietnamese => "Đã kiểm chứng: Đọc/ghi hồ sơ bộ nhớ chuột & checksum, các mức DPI, chế độ/tốc độ/độ sáng LED, gán phím, bảo vệ hướng cảm biến, đóng gói macro và cắm lại USB qua firmware. Chưa hoàn thiện / cần kiểm tra: Tần số USB Polling Rate, chuỗi Fire Key phụ và tốc độ trỏ trên Linux.",
        }
    }

    pub fn active_dev_mitigation_title(lang: Language) -> &'static str {
        // Legacy mitigation title kept commented out:
        // "Hardware Recovery & Safety Guidelines:" / "Hướng dẫn khắc phục sự cố & An toàn phần cứng:"
        match lang {
            Language::English => "Recovery & Verification Tools:",
            Language::Vietnamese => "Công cụ Khôi phục & Kiểm tra Phần cứng:",
        }
    }

    pub fn active_dev_mitigation_axes(lang: Language) -> &'static str {
        // Legacy axes guideline kept commented out:
        // "• Inverted / Swapped Sensor Tracking: The driver enforces standard 180° PCB orientation (0x0006 = 0x7F). If optical tracking is flipped or inverted, click 'Calibrate & Fix Sensor Tracking Orientation' in the Safety section below."
        // Sensor orientation register: 0x0006 = 0x7F.
        match lang {
            Language::English => "- Orientation Guard: 180° sensor alignment is enforced on flash; use Repair Sensor Orientation below if cursor axes swap.",
            Language::Vietnamese => "- Bảo vệ hướng cảm biến: Luôn khóa góc 180° khi nạp; dùng nút Sửa hướng cảm biến bên dưới nếu bị đảo trục.",
        }
    }

    pub fn active_dev_mitigation_buttons(lang: Language) -> &'static str {
        // Legacy buttons guideline kept commented out:
        // "• Unresponsive Buttons: If custom keybinds cause dead clicks, unplug USB for 5s to trigger MCU power-cycle, or run: em624-cli apply-profile exampleProfiles/DailyUse.em624"
        match lang {
            Language::English => "- Unresponsive Mouse / USB Refresh: Click 'Replug USB' in the bottom bar, unplug USB for 5s, or run: em624-cli apply-profile exampleProfiles/DailyUse.em624",
            Language::Vietnamese => "- Đơ nút bấm / Làm mới USB: Bấm 'Cắm lại USB' ở thanh dưới, rút cáp 5 giây, hoặc chạy: em624-cli apply-profile exampleProfiles/DailyUse.em624",
        }
    }

    pub fn active_dev_mitigation_s6(lang: Language) -> &'static str {
        // Legacy Stage 6 guideline kept commented out:
        // "• MCU Deadlock Protection: Stage 6 DPI remains locked by default (allow_stage_6 = false) to prevent Sunplus MCU interrupt deadlock."
        match lang {
            Language::English => "- Diagnostics & Raw Rate Check: Hardware telemetry is now in CLI (`em624-cli telemetry`) and Stage 6 stays capped by default unless unlocked below.",
            Language::Vietnamese => "- Chẩn đoán & Đo tần số thật: Công cụ đo Telemetry đã chuyển sang CLI (`em624-cli telemetry`) và Stage 6 mặc định được giới hạn an toàn.",
        }
    }

    pub fn font_section_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Typography & Application Font",
            Language::Vietnamese => "Phông chữ & Kiểu chữ Giao diện",
        }
    }

    pub fn font_section_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => "Customize the application font. Type any font name from Google Fonts, Fontshare, or paste a direct TTF URL to verify and fetch from free public CDNs without server-side setups:",
            Language::Vietnamese => "Tùy chỉnh phông chữ giao diện. Nhập tên phông chữ từ Google Fonts, Fontshare hoặc dán liên kết TTF trực tiếp để kiểm tra và tải từ các CDN công cộng miễn phí không cần máy chủ:",
        }
    }

    pub fn current_font_label(lang: Language) -> &'static str {
        match lang {
            Language::English => "Active Font:",
            Language::Vietnamese => "Phông chữ hiện tại:",
        }
    }

    pub fn font_input_label(lang: Language) -> &'static str {
        match lang {
            Language::English => "Font Name / URL:",
            Language::Vietnamese => "Tên phông / URL:",
        }
    }

    pub fn font_source_label(lang: Language) -> &'static str {
        match lang {
            Language::English => "Cloud Repository:",
            Language::Vietnamese => "Kho lưu trữ đám mây:",
        }
    }

    pub fn verify_font_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Verify Font",
            Language::Vietnamese => "Kiểm tra phông",
        }
    }

    pub fn apply_font_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Apply Font",
            Language::Vietnamese => "Áp dụng phông chữ",
        }
    }

    pub fn reset_font_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Reset to Default Font (Dosis)",
            Language::Vietnamese => "Đặt lại phông mặc định (Dosis)",
        }
    }

    pub fn window_resize_title(lang: Language) -> &'static str {
        match lang {
            Language::English => "Window Dimensions & Aspect Ratio Restrictions",
            Language::Vietnamese => "Kích thước & Giới hạn Tỷ lệ Cửa sổ",
        }
    }

    pub fn window_resize_desc(lang: Language) -> &'static str {
        match lang {
            Language::English => "Control window resizing constraints. Toggle between free unrestricted resizing and standard bounded proportions:",
            Language::Vietnamese => "Kiểm soát giới hạn kích thước cửa sổ. Bật/tắt giữa chế độ tự do thu phóng và tỷ lệ tiêu chuẩn:",
        }
    }

    pub fn window_resize_toggle(lang: Language) -> &'static str {
        match lang {
            Language::English => {
                "Unlock Window Sizing Restrictions (Allow Free Resizing Without Minimum Bounds)"
            }
            Language::Vietnamese => {
                "Bỏ khóa giới hạn kích thước cửa sổ (Cho phép tự do thu phóng mọi kích cỡ)"
            }
        }
    }

    pub fn window_size_default_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Default Size (880 x 640)",
            Language::Vietnamese => "Kích thước chuẩn (880 x 640)",
        }
    }

    pub fn window_size_compact_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Compact Size (720 x 520)",
            Language::Vietnamese => "Kích thước gọn (720 x 520)",
        }
    }

    pub fn window_size_wide_btn(lang: Language) -> &'static str {
        match lang {
            Language::English => "Wide Studio (1120 x 740)",
            Language::Vietnamese => "Kích thước rộng (1120 x 740)",
        }
    }

    pub fn window_title(lang: Language) -> String {
        match lang {
            Language::English => format!(
                "E-DRA EM624 Gaming Mouse Configurator v{}",
                env!("CARGO_PKG_VERSION")
            ),
            Language::Vietnamese => format!(
                "Trình Cấu Hình Chuột Gaming E-DRA EM624 v{}",
                env!("CARGO_PKG_VERSION")
            ),
        }
    }

    pub fn replug_usb(lang: Language) -> &'static str {
        tr(lang, "Replug USB", "Cắm lại USB")
    }

    pub fn led_mode_name(lang: Language, mode: u8) -> &'static str {
        match (lang, mode) {
            (Language::English, 0) => "CPI Breathing",
            (Language::Vietnamese, 0) => "Nhấp nháy theo CPI",
            (Language::English, 1) => "Multicolor Breathing",
            (Language::Vietnamese, 1) => "Nhấp nháy đa sắc",
            (Language::English, 2) => "Rainbow / Steady",
            (Language::Vietnamese, 2) => "Cầu vồng / Tĩnh",
            (Language::English, 3) => "Floe Light (Flow)",
            (Language::Vietnamese, 3) => "Dải sáng trôi (Flow)",
            (Language::English, 4) => "Waltz",
            (Language::Vietnamese, 4) => "Vũ điệu Waltz",
            (Language::English, 5) => "Four Seasons",
            (Language::Vietnamese, 5) => "Bốn mùa (Four Seasons)",
            (Language::English, _) => "LED OFF",
            (Language::Vietnamese, _) => "Tắt LED",
        }
    }

    pub fn led_mode_desc(lang: Language, mode: u8) -> &'static str {
        match (lang, mode) {
            (Language::English, 0) => "Pulses active DPI stage color",
            (Language::Vietnamese, 0) => "Nhịp thở theo màu mức DPI hiện tại",
            (Language::English, 1) => "Breathing automatic spectrum shift",
            (Language::Vietnamese, 1) => "Nhịp thở tự động chuyển dải màu",
            (Language::English, 2) => "Full-chassis static spectrum gradient",
            (Language::Vietnamese, 2) => "Dải màu cầu vồng phủ toàn thân chuột",
            (Language::English, 3) => "Streaming rainbow wave across strips",
            (Language::Vietnamese, 3) => "Sóng cầu vồng chạy dọc các dải LED",
            (Language::English, 4) => "Alternating complementary color dance",
            (Language::Vietnamese, 4) => "Đổi màu luân phiên hai bên thân chuột",
            (Language::English, 5) => "Emerald -> Gold -> Crimson -> Azure",
            (Language::Vietnamese, 5) => "Lục bảo -> Vàng -> Đỏ thẫm -> Xanh biếc",
            (Language::English, _) => "All chassis illumination disabled",
            (Language::Vietnamese, _) => "Tắt toàn bộ đèn LED trên thân chuột",
        }
    }

    pub fn mouse_button_name(lang: Language, btn: MouseButton) -> &'static str {
        match (lang, btn) {
            (Language::English, MouseButton::Left) => "Left",
            (Language::Vietnamese, MouseButton::Left) => "Chuột Trái",
            (Language::English, MouseButton::Right) => "Right",
            (Language::Vietnamese, MouseButton::Right) => "Chuột Phải",
            (Language::English, MouseButton::Middle) => "Middle",
            (Language::Vietnamese, MouseButton::Middle) => "Chuột Giữa",
            (Language::English, MouseButton::Forward) => "Forward",
            (Language::Vietnamese, MouseButton::Forward) => "Tiến (Hông 1)",
            (Language::English, MouseButton::Backward) => "Backward",
            (Language::Vietnamese, MouseButton::Backward) => "Lùi (Hông 2)",
        }
    }

    pub fn modifier_key_name(lang: Language, m: ModifierKey) -> String {
        match m {
            ModifierKey::Ctrl => "Ctrl".to_string(),
            ModifierKey::Shift => "Shift".to_string(),
            ModifierKey::Alt => "Alt".to_string(),
            ModifierKey::Win => "Win".to_string(),
            ModifierKey::Other(_) => tr(lang, "Modifier", "Phím bổ trợ").to_string(),
        }
    }

    pub fn format_binding_desc(bytes: &[u8; 4], lang: Language) -> String {
        let key_type = bytes[0];
        let p1 = bytes[1];
        let p2 = bytes[2];
        let p3 = bytes[3];
        match key_type {
            0x01 => match (p1, p2) {
                (0x01, _) => tr(lang, "Left Click", "Chuột Trái").to_string(),
                (0x02, _) => tr(lang, "Right Click", "Chuột Phải").to_string(),
                (0x04, _) => tr(lang, "Middle Click", "Chuột Giữa").to_string(),
                (0x08, _) => tr(lang, "Backward (Side 2)", "Lùi (Hông 2)").to_string(),
                (0x10, _) => tr(lang, "Forward (Side 1)", "Tiến (Hông 1)").to_string(),
                (0x00, 0x01) => tr(lang, "Scroll Up", "Cuộn Lên").to_string(),
                (0x00, 0xff) => tr(lang, "Scroll Down", "Cuộn Xuống").to_string(),
                _ => tr(lang, "Mouse Button (Custom)", "Nút chuột (Tùy chỉnh)").to_string(),
            },
            0x02 => {
                let mod_str = format_modifiers(p1);
                let key_name = format_hid_key_name(p2);
                let prefix = tr(lang, "Key:", "Phím:");
                if key_name == "Unknown Key" {
                    format!("{prefix} {mod_str}{}", tr(lang, "Custom", "Tùy chỉnh"))
                } else {
                    format!("{prefix} {mod_str}{key_name}")
                }
            }
            0x03 => match (p1, p2) {
                (0xb5, 0x00) | (0x00, 0xb5) => {
                    tr(lang, "Media: Next Track", "Phương tiện: Bài tiếp").to_string()
                }
                (0xb6, 0x00) | (0x00, 0xb6) => {
                    tr(lang, "Media: Prev Track", "Phương tiện: Bài trước").to_string()
                }
                (0xb7, 0x00) | (0x00, 0xb7) => {
                    tr(lang, "Media: Stop", "Phương tiện: Dừng").to_string()
                }
                (0xcd, 0x00) | (0x00, 0xcd) => {
                    tr(lang, "Media: Play/Pause", "Phương tiện: Phát/Tạm dừng").to_string()
                }
                (0xe2, 0x00) | (0x00, 0xe2) => {
                    tr(lang, "Media: Mute", "Phương tiện: Tắt tiếng").to_string()
                }
                (0xe9, 0x00) | (0x00, 0xe9) => {
                    tr(lang, "Media: Vol+", "Phương tiện: Tăng âm").to_string()
                }
                (0xea, 0x00) | (0x00, 0xea) => {
                    tr(lang, "Media: Vol-", "Phương tiện: Giảm âm").to_string()
                }
                (0x83, 0x01) | (0x01, 0x83) => {
                    tr(lang, "Media: Player", "Phương tiện: Trình phát").to_string()
                }
                (0x23, 0x02) | (0x02, 0x23) | (0x00, 0x81) => {
                    tr(lang, "Browser: Home", "Trình duyệt: Trang chủ").to_string()
                }
                (0x27, 0x02) | (0x02, 0x27) | (0x00, 0x82) => {
                    tr(lang, "Browser: Refresh", "Trình duyệt: Tải lại").to_string()
                }
                (0x24, 0x02) | (0x02, 0x24) | (0x00, 0x83) => {
                    tr(lang, "Browser: Back", "Trình duyệt: Quay lại").to_string()
                }
                (0x25, 0x02) | (0x02, 0x25) | (0x00, 0x84) => {
                    tr(lang, "Browser: Forward", "Trình duyệt: Tiến tới").to_string()
                }
                (0x8a, 0x01) | (0x01, 0x8a) | (0x00, 0x8a) => {
                    tr(lang, "App: Mail", "Ứng dụng: Thư").to_string()
                }
                (0x92, 0x01) | (0x01, 0x92) | (0x00, 0x92) => {
                    tr(lang, "App: Calculator", "Ứng dụng: Máy tính").to_string()
                }
                (0x94, 0x01) | (0x01, 0x94) | (0x00, 0x94) => {
                    tr(lang, "App: My Computer", "Ứng dụng: Máy tính của tôi").to_string()
                }
                _ => tr(lang, "Media (Custom)", "Phương tiện (Tùy chỉnh)").to_string(),
            },
            0x04 => match p1 {
                0x01 => tr(lang, "System: Power", "Hệ thống: Nguồn").to_string(),
                0x02 => tr(lang, "System: Sleep", "Hệ thống: Ngủ").to_string(),
                0x03 => tr(lang, "System: Wake", "Hệ thống: Đánh thức").to_string(),
                _ => tr(lang, "System Action", "Tác vụ hệ thống").to_string(),
            },
            0x06 => {
                if p1 == 0x01 && p2 == 0x02 {
                    tr(lang, "Double Click (Left x2)", "Nhấn đúp (Trái x2)").to_string()
                } else {
                    tr(lang, "Fire Key (Rapid Burst)", "Phím Bắn Nhanh (Fire Key)").to_string()
                }
            }
            0x07 => match p1 {
                0x80 => tr(lang, "Office Mode Switch", "Chuyển Chế độ Văn phòng").to_string(),
                0x81 => tr(lang, "Gaming Mode Switch", "Chuyển Chế độ Game").to_string(),
                0x82 => tr(lang, "Third Mode Switch", "Chuyển Chế độ 3").to_string(),
                0x00 => tr(lang, "Mode Cycle", "Xoay vòng Chế độ").to_string(),
                _ => tr(lang, "Mode Switch", "Chuyển Chế độ").to_string(),
            },
            0x08 => tr(lang, "LED ON/OFF Toggle", "Bật/Tắt Đèn LED").to_string(),
            0x09 => match p1 {
                0x00 => tr(lang, "DPI Loop (Cycle All)", "Xoay vòng DPI").to_string(),
                0x01 => "DPI +".to_string(),
                0x02 => "DPI -".to_string(),
                _ => tr(lang, "DPI Control", "Điều chỉnh DPI").to_string(),
            },
            0x0a | 0x0e => tr(lang, "LED Mode Switch", "Đổi chế độ LED").to_string(),
            0x05 => format!("Macro #{}", p2.saturating_add(1)),
            // Hardware macro record: [0x10, off_hi, off_lo, len].
            0x10 => {
                if p3 == 0 {
                    tr(lang, "Macro (Onboard)", "Macro (Bộ nhớ chuột)").to_string()
                } else {
                    format!("Macro ({}B)", p3)
                }
            }
            0x00 => tr(lang, "Disabled (None)", "Vô hiệu hóa (Trống)").to_string(),
            _ => tr(lang, "Custom Action", "Tác vụ tùy chỉnh").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_return_non_empty_core_strings() {
        for lang in Language::ALL {
            let checks = [
                Strings::app_subtitle(lang),
                Strings::tab_game(lang),
                Strings::tab_office(lang),
                Strings::tab_advanced(lang),
                Strings::tab_led(lang),
                Strings::tab_macro(lang),
                Strings::tab_settings(lang),
                Strings::connected(lang),
                Strings::disconnected(lang),
                Strings::check_connection(lang),
                Strings::btn_read(lang),
                Strings::btn_flash(lang),
                Strings::btn_flash_and_replug(lang),
                Strings::active_apply_btn_name(lang, true),
                Strings::active_apply_btn_name(lang, false),
                Strings::btn_load(lang),
                Strings::btn_save(lang),
                Strings::replug_usb(lang),
                Strings::settings_title(lang),
                Strings::active_dev_warning_title(lang),
                Strings::active_dev_warning_body(lang),
            ];
            for s in checks {
                assert!(!s.trim().is_empty());
                assert!(!s.contains("0x"));
                assert!(!s.contains("EEPROM"));
            }
            for mode in 0..=6 {
                assert!(!Strings::led_mode_name(lang, mode).is_empty());
                assert!(!Strings::led_mode_desc(lang, mode).is_empty());
            }
        }
    }

    #[test]
    fn english_and_vietnamese_translations_differ_for_ui_labels() {
        assert_ne!(
            tr(Language::English, "Disabled", "Vô hiệu hóa"),
            tr(Language::Vietnamese, "Disabled", "Vô hiệu hóa")
        );
        let samples = [
            [0x01, 0x01, 0x00, 0x00],
            [0x02, 0x01, 0x04, 0x00],
            [0x03, 0x00, 0xe9, 0x00],
            [0x07, 0x80, 0x00, 0x00],
            [0x08, 0x00, 0x00, 0x00],
            [0x09, 0x00, 0x00, 0x00],
            [0x0e, 0x00, 0x00, 0x00],
            [0x10, 0x01, 0xf0, 0x00],
            [0x00, 0x00, 0x00, 0x00],
        ];
        for bytes in samples {
            let en = Strings::format_binding_desc(&bytes, Language::English);
            let vi = Strings::format_binding_desc(&bytes, Language::Vietnamese);
            assert!(!en.is_empty() && !en.contains("0x"));
            assert!(!vi.is_empty() && !vi.contains("0x"));
            assert_ne!(en, vi);
        }
        assert_eq!(
            Strings::format_binding_desc(&[0x01, 0x08, 0x00, 0x00], Language::English),
            "Backward (Side 2)"
        );
        assert_eq!(
            Strings::format_binding_desc(&[0x01, 0x08, 0x00, 0x00], Language::Vietnamese),
            "Lùi (Hông 2)"
        );
        assert_eq!(
            Strings::format_binding_desc(&[0x01, 0x10, 0x00, 0x00], Language::English),
            "Forward (Side 1)"
        );
        assert_eq!(
            Strings::format_binding_desc(&[0x01, 0x10, 0x00, 0x00], Language::Vietnamese),
            "Tiến (Hông 1)"
        );
    }
}
