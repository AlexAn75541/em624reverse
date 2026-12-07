use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

impl Language {
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Vietnamese => "Tiếng Việt",
        }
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
            Language::English => "Select a key below, then click 'Change Key Bind':",
            Language::Vietnamese => "Chọn một phím bên dưới, rồi bấm 'Đổi phím gán':",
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
        match lang {
            Language::English => {
                "Safety controls for SunplusIT SPCP6651B MCU and SPCP6662 optical sensor:"
            }
            Language::Vietnamese => {
                "Kiểm soát an toàn cho vi điều khiển SunplusIT SPCP6651B và cảm biến SPCP6662:"
            }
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
            Language::English => "E-DRA EM624 Mouse Configurator is an open-source, lightweight native configurator paired with em624-driver and em624-cli, built by reverse-engineering the stock SunplusIT firmware and USB HID protocol. It provides fast, offline profile management, calibrated 15-step DPI tuning, switch remapping, hardware macros, and EEPROM flashing without web protocols or background bloat.",
            Language::Vietnamese => "E-DRA EM624 Mouse Configurator là trình cấu hình mã nguồn mở, siêu nhẹ đi kèm em624-driver và em624-cli, được phát triển bằng kỹ thuật dịch ngược firmware và giao thức USB HID của SunplusIT. Hỗ trợ quản lý hồ sơ ngoại tuyến, tinh chỉnh 15 mức DPI chuẩn xác, gán lại nút bấm phần cứng, macro và nạp EEPROM không dùng giao thức web.",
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
        match lang {
            Language::English => "Verified: 2048B EEPROM read/write/checksums, DPI stages, sensor orientation (0x0006=0x7F), and macro packing (0x01F0..0x03EF). Unfinished / awaiting hardware check: Key Bindings, LED register sync (opt-in below), USB Polling Rate, Fire Key, and Linux pointer speed.",
            Language::Vietnamese => "Đã kiểm chứng: Đọc/ghi EEPROM 2048B & checksum, các mức DPI, hướng cảm biến (0x0006=0x7F), đóng gói macro (0x01F0..0x03EF). Chưa hoàn thiện / cần kiểm tra trên chuột: Gán phím, đồng bộ LED, tần số USB Polling Rate, Fire Key và tốc độ trỏ trên Linux.",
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
        match lang {
            Language::English => "- Orientation Guard: 180° PCB axis (0x0006 = 0x7F) is enforced on flash; use Repair Sensor Orientation below if cursor axes swap.",
            Language::Vietnamese => "- Bảo vệ hướng cảm biến: Luôn khóa góc 180° PCB (0x0006 = 0x7F) khi nạp; dùng nút Sửa hướng cảm biến bên dưới nếu bị đảo trục.",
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
}
