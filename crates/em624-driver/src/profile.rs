use crate::debug_log;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

pub const PROFILE_SIZE: usize = 2048;
pub const PROFILE_MAGIC: [u8; 4] = [0x1b, 0xcf, 0x08, 0xb8];

/// Official DPI lookup table for the SunplusIT SPCP6662 (6662IC) sensor
/// extracted from the official application binary DFM (TForm1 gbCPI strings).
pub const OFFICIAL_DPI_STEPS: [u32; 15] = [
    200, 400, 600, 800, 1000, 1200, 1600, 2000, 2400, 3200, 4800, 6400, 8000, 10000, 12000,
];

/// Standard 12-key button mapping (4 bytes per key, 48 bytes total) from factory firmware.
pub const STANDARD_BUTTON_TABLE: [u8; 48] = [
    0x01, 0x01, 0x00, 0x00, // Key 1 (Slot 0): Button 1 - Left Click
    0x01, 0x08, 0x00, 0x02, // Key 2 (Slot 1): Button 5 - Backward (Side 2 / Rear)
    0x06, 0x92, 0x00, 0x1e, // Key 3 (Slot 2): Aux Slot 3 - Fire Key / Burst
    0x01, 0x02, 0x00, 0x00, // Key 4 (Slot 3): Button 2 - Right Click
    0x01, 0x10, 0x00, 0x00, // Key 5 (Slot 4): Button 4 - Forward (Side 1 / Front)
    0x09, 0x01, 0x00, 0x00, // Key 6 (Slot 5): Button 6 - DPI + (Top Front)
    0x01, 0x04, 0x00, 0x00, // Key 7 (Slot 6): Button 3 - Middle Click
    0x09, 0x00, 0x00, 0x00, // Key 8 (Slot 7): Aux Slot 8 - DPI Loop (Unused on EM624)
    0x09, 0x02, 0x00, 0x00, // Key 9 (Slot 8): Button 7 - DPI - (Top Back)
    0x00, 0x00, 0x00, 0x00, // Key 10
    0x00, 0x00, 0x00, 0x00, // Key 11
    0x00, 0x00, 0x00, 0x00, // Key 12
];

/// Verified 136-byte button table and mode flags (offsets 0x00A0..0x0128)
/// from DailyUse.bin that ensures working Left/Right/Middle clicks.
pub const VERIFIED_BUTTON_BLOCK: [u8; 136] = [
    0x00, 0x00, 0x00, 0x42, 0x01, 0x87, 0x01, 0x00, 0x0f, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xea,
    0x01, 0x01, 0x00, 0x00, 0x02, 0x00, 0x4e, 0x00, 0x06, 0x12, 0x00, 0x1e, 0x01, 0x02, 0x00, 0x00,
    0x02, 0x00, 0x4b, 0x00, 0x07, 0x81, 0x00, 0x00, 0x01, 0x04, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00,
    0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x2c, 0x01, 0x01, 0x00, 0x00, 0x02, 0x0a, 0x16, 0x00, 0x06, 0x12, 0x00, 0x1e, 0x01, 0x02, 0x00,
    0x00, 0x02, 0x08, 0x07, 0x00, 0x07, 0x80, 0x00, 0x00, 0x01, 0x04, 0x00, 0x00, 0x09, 0x00, 0x00,
    0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x51, 0x00, 0x00, 0x02, 0x00, 0x1e, 0x04,
];

/// Verified 8-byte sector footer (offsets 0x03F8..0x0400)
pub const VERIFIED_FOOTER: [u8; 8] = [0x07, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x51];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiStage {
    pub level_index: u8,
    pub approx_dpi: u32,
    pub color: RgbColor,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FireKeyConfig {
    pub mode: u8,
    pub repeat_count: u8,
    pub interval_ms: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ButtonBinding {
    pub key_number: u8,
    pub physical_button: String,
    pub key_type: u8,
    pub param1: u8,
    pub param2: u8,
    pub param3: u8,
    pub description: String,
}

/// Translate USB HID Keyboard Usage (Usage Page 0x07) code to human-readable string.
pub fn format_hid_key_name(code: u8) -> &'static str {
    match code {
        0x04 => "A",
        0x05 => "B",
        0x06 => "C",
        0x07 => "D",
        0x08 => "E",
        0x09 => "F",
        0x0A => "G",
        0x0B => "H",
        0x0C => "I",
        0x0D => "J",
        0x0E => "K",
        0x0F => "L",
        0x10 => "M",
        0x11 => "N",
        0x12 => "O",
        0x13 => "P",
        0x14 => "Q",
        0x15 => "R",
        0x16 => "S",
        0x17 => "T",
        0x18 => "U",
        0x19 => "V",
        0x1A => "W",
        0x1B => "X",
        0x1C => "Y",
        0x1D => "Z",
        0x1E => "1",
        0x1F => "2",
        0x20 => "3",
        0x21 => "4",
        0x22 => "5",
        0x23 => "6",
        0x24 => "7",
        0x25 => "8",
        0x26 => "9",
        0x27 => "0",
        0x28 => "Enter",
        0x29 => "Esc",
        0x2A => "Backspace",
        0x2B => "Tab",
        0x2C => "Space",
        0x2D => "- (Minus)",
        0x2E => "= (Equals)",
        0x2F => "[ (Left Bracket)",
        0x30 => "] (Right Bracket)",
        0x31 => "\\ (Backslash)",
        0x32 => "# (Non-US)",
        0x33 => "; (Semicolon)",
        0x34 => "' (Quote)",
        0x35 => "` (Grave Accent)",
        0x36 => ", (Comma)",
        0x37 => ". (Period)",
        0x38 => "/ (Slash)",
        0x39 => "Caps Lock",
        0x3A => "F1",
        0x3B => "F2",
        0x3C => "F3",
        0x3D => "F4",
        0x3E => "F5",
        0x3F => "F6",
        0x40 => "F7",
        0x41 => "F8",
        0x42 => "F9",
        0x43 => "F10",
        0x44 => "F11",
        0x45 => "F12",
        0x46 => "Print Screen",
        0x47 => "Scroll Lock",
        0x48 => "Pause / Break",
        0x49 => "Insert",
        0x4A => "Home",
        0x4B => "Page Up",
        0x4C => "Delete",
        0x4D => "End",
        0x4E => "Page Down",
        0x4F => "Right Arrow",
        0x50 => "Left Arrow",
        0x51 => "Down Arrow",
        0x52 => "Up Arrow",
        0x53 => "Num Lock",
        0x54 => "Numpad /",
        0x55 => "Numpad *",
        0x56 => "Numpad -",
        0x57 => "Numpad +",
        0x58 => "Numpad Enter",
        0x59 => "Numpad 1",
        0x5A => "Numpad 2",
        0x5B => "Numpad 3",
        0x5C => "Numpad 4",
        0x5D => "Numpad 5",
        0x5E => "Numpad 6",
        0x5F => "Numpad 7",
        0x60 => "Numpad 8",
        0x61 => "Numpad 9",
        0x62 => "Numpad 0",
        0x63 => "Numpad .",
        0x64 => "\\ (Non-US)",
        0x65 => "App / Menu",
        0x68 => "F13",
        0x69 => "F14",
        0x6A => "F15",
        0x6B => "F16",
        0x6C => "F17",
        0x6D => "F18",
        0x6E => "F19",
        0x6F => "F20",
        0x70 => "F21",
        0x71 => "F22",
        0x72 => "F23",
        0x73 => "F24",
        0xE0 => "Left Ctrl",
        0xE1 => "Left Shift",
        0xE2 => "Left Alt",
        0xE3 => "Left Win",
        0xE4 => "Right Ctrl",
        0xE5 => "Right Shift",
        0xE6 => "Right Alt",
        0xE7 => "Right Win",
        _ => "Unknown Key",
    }
}

/// Format modifier byte (bits: 0x01=Ctrl, 0x02=Shift, 0x04=Alt, 0x08=Win)
pub fn format_modifiers(mod_byte: u8) -> String {
    let mut parts = Vec::new();
    if (mod_byte & 0x01) != 0 {
        parts.push("Ctrl");
    }
    if (mod_byte & 0x02) != 0 {
        parts.push("Shift");
    }
    if (mod_byte & 0x04) != 0 {
        parts.push("Alt");
    }
    if (mod_byte & 0x08) != 0 {
        parts.push("Win");
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("{}+", parts.join("+"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseProfile {
    pub raw: Vec<u8>,
    pub device_name: String,
    pub active_stages_mask: u8,
    pub dpi_stages: Vec<DpiStage>,
    pub is_gaming_mode: bool,
    pub office_buttons: Vec<ButtonBinding>,
    pub gaming_buttons: Vec<ButtonBinding>,
}

impl MouseProfile {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::from_bytes(bytes)
    }

    /// Refresh parsed DPI stages, RGB colors, and button mapping tables from raw bytes.
    pub fn refresh_stages(&mut self) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        // Stock firmware stores (stage_count - 1) in 0x002B (0..=5).
        let num_active = (self.raw[0x002b].min(5) as usize) + 1;
        self.active_stages_mask = ((1u16 << num_active) - 1) as u8;
        self.is_gaming_mode = (self.raw[0x00a4] & 0x0f) != 0;

        let levels = [
            self.raw[44] & 0x0f,
            (self.raw[44] >> 4) & 0x0f,
            self.raw[45] & 0x0f,
            (self.raw[45] >> 4) & 0x0f,
            self.raw[46] & 0x0f,
            (self.raw[46] >> 4) & 0x0f,
        ];
        self.dpi_stages.clear();
        for (i, &lvl) in levels.iter().enumerate() {
            // Stage 1..6 DPI RGB colors live at 0x0057..0x0068 (3 bytes per stage).
            let color_offset = 0x0057 + (i * 3);
            let color = RgbColor {
                r: self.raw[color_offset],
                g: self.raw[color_offset + 1],
                b: self.raw[color_offset + 2],
            };
            let enabled = i < num_active;
            let approx_dpi = if (lvl as usize) < OFFICIAL_DPI_STEPS.len() {
                OFFICIAL_DPI_STEPS[lvl as usize]
            } else {
                8000
            };
            self.dpi_stages.push(DpiStage {
                level_index: lvl,
                approx_dpi,
                color,
                enabled,
            });
        }

        self.office_buttons.clear();
        for k in 0..12 {
            let start = 0x00c0 + k * 4;
            self.office_buttons.push(Self::decode_button(
                k as u8 + 1,
                &self.raw[start..start + 4],
            ));
        }

        self.gaming_buttons.clear();
        for k in 0..12 {
            let start = 0x00f1 + k * 4;
            self.gaming_buttons.push(Self::decode_button(
                k as u8 + 1,
                &self.raw[start..start + 4],
            ));
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != PROFILE_SIZE {
            bail!(
                "Invalid profile length: {} bytes (expected {})",
                bytes.len(),
                PROFILE_SIZE
            );
        }
        if bytes[0..4] != PROFILE_MAGIC {
            bail!(
                "Invalid profile magic: {:02x?} (expected {:02x?})",
                &bytes[0..4],
                PROFILE_MAGIC
            );
        }

        let raw = bytes.to_vec();
        let name_bytes = &raw[111..130];
        let null_pos = name_bytes
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(name_bytes.len());
        let device_name = String::from_utf8_lossy(&name_bytes[..null_pos])
            .trim()
            .to_string();

        let mut profile = Self {
            raw,
            device_name,
            active_stages_mask: 0x3f,
            dpi_stages: Vec::with_capacity(6),
            is_gaming_mode: true,
            office_buttons: Vec::with_capacity(12),
            gaming_buttons: Vec::with_capacity(12),
        };
        profile.refresh_stages();
        Ok(profile)
    }

    fn decode_button(key_num: u8, slice: &[u8]) -> ButtonBinding {
        let key_type = slice[0];
        let p1 = slice[1];
        let p2 = slice[2];
        let p3 = slice[3];

        let physical_button = match key_num {
            1 => "Button 1: Left Key",
            2 => "Button 5: Backward (Side 2)",
            3 => "Aux Slot 3: Fire / Virtual",
            4 => "Button 2: Right Key",
            5 => "Button 4: Forward (Side 1)",
            6 => "Button 6: DPI + (Top Front)",
            7 => "Button 3: Middle Key (Wheel)",
            8 => "Aux Slot 8: Unused",
            9 => "Button 7: DPI - (Top Back)",
            _ => "Unused Slot",
        }
        .to_string();
        let desc = match key_type {
            0x01 => match p1 {
                0x01 => "Left Click".to_string(),
                0x02 => "Right Click".to_string(),
                0x04 => "Middle Click".to_string(),
                0x08 => "Backward (Side 2)".to_string(),
                0x10 => "Forward (Side 1)".to_string(),
                other => format!("Mouse Button 0x{:02x}", other),
            },
            0x02 => {
                let mod_str = format_modifiers(p1);
                let key_name = format_hid_key_name(p2);
                if key_name == "Unknown Key" {
                    format!("Key: {}0x{:02x}", mod_str, p2)
                } else {
                    format!("{}{}", mod_str, key_name)
                }
            }
            0x03 => match (p1, p2) {
                (0xb5, 0x00) | (0x00, 0xb5) => "Media: Next Track".to_string(),
                (0xb6, 0x00) | (0x00, 0xb6) => "Media: Prev Track".to_string(),
                (0xb7, 0x00) | (0x00, 0xb7) => "Media: Stop".to_string(),
                (0xcd, 0x00) | (0x00, 0xcd) => "Media: Play/Pause".to_string(),
                (0xe2, 0x00) | (0x00, 0xe2) => "Media: Mute".to_string(),
                (0xe9, 0x00) | (0x00, 0xe9) => "Media: Vol+".to_string(),
                (0xea, 0x00) | (0x00, 0xea) => "Media: Vol-".to_string(),
                (0x83, 0x01) | (0x01, 0x83) => "Media: Player".to_string(),
                (0x23, 0x02) | (0x02, 0x23) | (0x00, 0x81) => "Browser: Home".to_string(),
                (0x27, 0x02) | (0x02, 0x27) | (0x00, 0x82) => "Browser: Refresh".to_string(),
                (0x24, 0x02) | (0x02, 0x24) | (0x00, 0x83) => "Browser: Back".to_string(),
                (0x25, 0x02) | (0x02, 0x25) | (0x00, 0x84) => "Browser: Forward".to_string(),
                (0x26, 0x02) | (0x02, 0x26) => "Browser: Stop".to_string(),
                (0x21, 0x02) | (0x02, 0x21) => "Browser: Search".to_string(),
                (0x2a, 0x02) | (0x02, 0x2a) => "Browser: Favorites".to_string(),
                (0x8a, 0x01) | (0x01, 0x8a) | (0x00, 0x8a) => "App: Mail".to_string(),
                (0x92, 0x01) | (0x01, 0x92) | (0x00, 0x92) => "App: Calculator".to_string(),
                (0x94, 0x01) | (0x01, 0x94) | (0x00, 0x94) => "App: My Computer".to_string(),
                _ => format!("Consumer 0x{:02x}{:02x}", p1, p2),
            },
            0x04 => match p1 {
                0x01 => "ACPI: Power".to_string(),
                0x02 => "ACPI: Sleep".to_string(),
                0x03 => "ACPI: Wake".to_string(),
                other => format!("ACPI 0x{:02x}", other),
            },
            0x05 => format!("Macro #{}", p2.saturating_add(1)),
            0x06 => {
                if p1 == 0x01 && p2 == 0x02 {
                    "Double Click".to_string()
                } else {
                    "Fire Key".to_string()
                }
            }
            0x07 => match p1 {
                0x80 => "Office Mode Switch".to_string(),
                0x81 => "Gaming Mode Switch".to_string(),
                0x82 => "Third Mode Switch".to_string(),
                0x00 => "Mode Cycle".to_string(),
                other => format!("Mode 0x{:02x}", other),
            },
            0x08 => "LED ON/OFF".to_string(),
            0x09 => match p1 {
                0x00 => "DPI Loop".to_string(),
                0x01 => "DPI +".to_string(),
                0x02 => "DPI -".to_string(),
                other => format!("DPI 0x{:02x}", other),
            },
            0x0a | 0x0e => "LED Mode Switch".to_string(),
            0x10 => {
                let off = ((p1 as u16) << 8) | (p2 as u16);
                if p3 == 0 {
                    format!("Macro (@0x{:04X})", off)
                } else {
                    format!("Macro (0x{:04X}, {}B)", off, p3)
                }
            }
            0x00 => "None".to_string(),
            other => format!("Type 0x{:02x}", other),
        };

        ButtonBinding {
            key_number: key_num,
            physical_button,
            key_type,
            param1: p1,
            param2: p2,
            param3: p3,
            description: desc,
        }
    }

    /// Calculate Delphi/Sunplus firmware checksum: (sum(bytes) ^ 0x5a) & 0xff
    pub fn calculate_checksum(slice: &[u8]) -> u8 {
        let sum: u32 = slice.iter().map(|&b| b as u32).sum();
        ((sum ^ 0x5a) & 0xff) as u8
    }

    /// Recalculate and update all 5 sector checksums across profile memory.
    pub fn recalculate_checksums(&mut self) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        self.raw[0x00a3] = Self::calculate_checksum(&self.raw[0x0000..0x00a3]);
        self.raw[0x00bf] = Self::calculate_checksum(&self.raw[0x00a4..0x00bf]);
        self.raw[0x00f0] = Self::calculate_checksum(&self.raw[0x00c0..0x00f0]);
        self.raw[0x0121] = Self::calculate_checksum(&self.raw[0x00f1..0x0121]);
        self.raw[0x03ff] = Self::calculate_checksum(&self.raw[0x03f8..0x03ff]);
        debug_log::trace(
            "CHECKSUM",
            &format!(
                "s0=0x{:02X} s1=0x{:02X} off=0x{:02X} game=0x{:02X} ftr=0x{:02X}",
                self.raw[0x00a3],
                self.raw[0x00bf],
                self.raw[0x00f0],
                self.raw[0x0121],
                self.raw[0x03ff],
            ),
        );
    }

    /// Clamp all 6 DPI stage nibbles to max 14 (12000 DPI max hardware spec).
    pub fn clamp_dpi_nibbles(&mut self) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        for byte in &mut self.raw[0x2c..=0x2e] {
            let low = (*byte & 0x0f).min(14);
            let high = ((*byte >> 4) & 0x0f).min(14);
            *byte = low | (high << 4);
        }
    }

    /// Convert USB HID Keyboard Usage ID (Page 0x07) to Windows Virtual-Key code (VK_*).
    pub fn hid_usage_to_vk(hid: u8) -> u8 {
        match hid {
            0x04..=0x1d => b'A' + (hid - 0x04),
            0x1e..=0x26 => b'1' + (hid - 0x1e),
            0x27 => b'0',
            0x28 => 0x0d,
            0x29 => 0x1b,
            0x2a => 0x08,
            0x2b => 0x09,
            0x2c => 0x20,
            0x2d => 0xbd,
            0x2e => 0xbb,
            0x2f => 0xdb,
            0x30 => 0xdd,
            0x31 => 0xdc,
            0x33 => 0xba,
            0x34 => 0xde,
            0x35 => 0xc0,
            0x36 => 0xbc,
            0x37 => 0xbe,
            0x38 => 0xbf,
            0x39 => 0x14,
            0x3a..=0x45 => 0x70 + (hid - 0x3a),
            0x46 => 0x2c,
            0x47 => 0x91,
            0x48 => 0x13,
            0x49 => 0x2d,
            0x4a => 0x24,
            0x4b => 0x21,
            0x4c => 0x2e,
            0x4d => 0x23,
            0x4e => 0x22,
            0x4f => 0x27,
            0x50 => 0x25,
            0x51 => 0x28,
            0x52 => 0x26,
            0x53 => 0x90,
            0x54 => 0x6f,
            0x55 => 0x6a,
            0x56 => 0x6d,
            0x57 => 0x6b,
            0x58 => 0x0d,
            0x59..=0x61 => 0x61 + (hid - 0x59),
            0x62 => 0x60,
            0x63 => 0x6e,
            _ => 0x00,
        }
    }

    pub fn apply_standard_buttons(&mut self) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        self.raw[0x00c0..0x00f0].copy_from_slice(&STANDARD_BUTTON_TABLE);
        self.raw[0x00f1..0x0121].copy_from_slice(&STANDARD_BUTTON_TABLE);

        self.raw[0x0005] = 0x0f;
        self.raw[0x0006] = 0x7f;
        self.raw[0x0007] = 0x7f;
        self.raw[0x0008] = 0xaf;
        self.clamp_dpi_nibbles();
        self.raw[0x00a4] = 0x01;
        let max_stage = self.raw[0x002b].min(5);
        self.raw[0x002b] = max_stage;
        self.raw[0x00a6] = (self.raw[0x00a6] & 0x07).min(max_stage);
        self.raw[0x00a8] = 0x0f;
        self.raw[0x00aa] = 0x18;
        self.raw[0x03f9] = 0x04;

        self.recalculate_checksums();
        self.refresh_stages();
    }

    pub fn apply_safe_profile(&mut self) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        self.raw[0x0005] = 0x0f;
        self.raw[0x0006] = 0x7f;
        self.raw[0x0007] = 0x7f;
        self.raw[0x0008] = 0xaf;

        self.raw[0x0004] = (self.raw[0x0004] & 0x30) | 0xcf;
        self.clamp_dpi_nibbles();

        if (self.raw[0x00a4] & 0x0f) != 0 {
            self.raw[0x00a4] = 0x01;
            self.raw[0x00a8] = 0x0f;
            self.raw[0x00aa] = 0x18;
        } else {
            self.raw[0x00a4] = 0x00;
            self.raw[0x00a8] = 0x00;
            self.raw[0x00aa] = 0x00;
        }
        let max_stage = self.raw[0x002b].min(5);
        self.raw[0x002b] = max_stage;
        let cur = (self.raw[0x00a6] & 0x07).min(max_stage);
        self.raw[0x00a6] = cur;

        self.recalculate_checksums();
        self.refresh_stages();
        debug_log::log(
            "PROFILE",
            &format!(
                "apply_safe_profile: 0x0004=0x{:02X} 0x0006=0x{:02X} 0x00A4=0x{:02X} 0x00A6=0x{:02X}",
                self.raw[0x0004], self.raw[0x0006], self.raw[0x00a4], self.raw[0x00a6]
            ),
        );
    }

    pub fn get_polling_rate(&self) -> u16 {
        if self.raw.len() != PROFILE_SIZE {
            return 1000;
        }
        match (self.raw[0x0004] >> 4) & 0x03 {
            0 => 125,
            1 => 250,
            2 => 500,
            _ => 1000,
        }
    }

    pub fn set_active_mode(&mut self, is_gaming: bool) {
        let prev = self.raw[0x00a4];
        self.is_gaming_mode = is_gaming;
        if is_gaming {
            self.raw[0x00a4] = 0x01;
            self.raw[0x00a8] = 0x0f;
            self.raw[0x00aa] = 0x18;
        } else {
            self.raw[0x00a4] = 0x00;
            self.raw[0x00a8] = 0x00;
            self.raw[0x00aa] = 0x00;
        }
        self.recalculate_checksums();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_active_mode is_gaming={} (0x00A4: 0x{:02X}->0x{:02X})",
                is_gaming, prev, self.raw[0x00a4]
            ),
        );
    }

    pub fn set_polling_rate(&mut self, rate_hz: u16) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        let prev = self.raw[0x0004];
        let rate_bits: u8 = match rate_hz {
            125 => 0x00,
            250 => 0x01,
            500 => 0x02,
            _ => 0x03,
        };
        // Authentic stock profiles only store polling rate in 0x0004 bits 5..4 (0x00AC stays 0x00).
        self.raw[0x0004] = (self.raw[0x0004] & 0x0f) | 0xc0 | (rate_bits << 4);
        self.recalculate_checksums();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_polling_rate {}Hz (0x0004: 0x{:02X}->0x{:02X})",
                rate_hz, prev, self.raw[0x0004]
            ),
        );
    }

    pub fn get_active_dpi_config(&self) -> (u8, u8) {
        if self.raw.len() != PROFILE_SIZE {
            return (6, 0);
        }
        let num_stages = self.raw[0x002b].min(5) + 1;
        let current_stage = (self.raw[0x00a6] & 0x07).min(num_stages - 1);
        (num_stages, current_stage)
    }

    pub fn set_active_dpi_config(&mut self, num_stages: u8, current_stage: u8) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        let n = num_stages.clamp(1, 6);
        let cur = current_stage.min(n - 1);
        self.raw[0x002b] = n - 1;
        self.raw[0x00a6] = cur;
        self.recalculate_checksums();
        self.refresh_stages();
    }

    /// Set calibrated DPI level index (`0..=14`) for stage `stage_idx` (`0..=5`).
    pub fn set_dpi_stage_level(&mut self, stage_idx: usize, level_idx: u8) {
        if self.raw.len() != PROFILE_SIZE || stage_idx >= 6 {
            return;
        }
        let clamped = level_idx.min(14);
        let byte_off = 0x2c + (stage_idx / 2);
        if stage_idx.is_multiple_of(2) {
            self.raw[byte_off] = (self.raw[byte_off] & 0xf0) | (clamped & 0x0f);
        } else {
            self.raw[byte_off] = (self.raw[byte_off] & 0x0f) | ((clamped & 0x0f) << 4);
        }
        self.recalculate_checksums();
        self.refresh_stages();
    }

    pub fn set_stage_color(&mut self, stage_idx: usize, color: RgbColor) {
        if self.raw.len() != PROFILE_SIZE || stage_idx >= 6 {
            return;
        }
        // DPI stage 1..6 RGB colors live at 0x0057..0x0068 (3 bytes per stage).
        let off = 0x0057 + stage_idx * 3;
        self.raw[off] = color.r;
        self.raw[off + 1] = color.g;
        self.raw[off + 2] = color.b;
        self.recalculate_checksums();
        self.refresh_stages();
    }

    /// Read Fire Key mode (`0..=2` -> Mode 1..3) from `0x0124 + mode * 3`.
    /// Verified from `EM624 Mouse.exe` (`0x00566f91..0x005670e7`, `0x0058b8e7..0x0058bb90`).
    pub fn get_fire_key(&self, mode: u8) -> FireKeyConfig {
        let m = mode.min(2);
        if self.raw.len() != PROFILE_SIZE {
            return FireKeyConfig {
                mode: m,
                repeat_count: 3,
                interval_ms: 30,
            };
        }
        let off = 0x0124 + (m as usize) * 3;
        let repeat_count = self.raw[off].saturating_add(1).max(1);
        let interval_ms = u16::from_be_bytes([self.raw[off + 1], self.raw[off + 2]]);
        FireKeyConfig {
            mode: m,
            repeat_count,
            interval_ms,
        }
    }

    /// Write Fire Key mode (`0..=2` -> Mode 1..3) into `0x0124 + mode * 3`.
    pub fn set_fire_key(&mut self, mode: u8, repeat_count: u8, interval_ms: u16) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        let m = mode.min(2) as usize;
        let off = 0x0124 + m * 3;
        self.raw[0x0122] = 0x00;
        self.raw[0x0123] = 0x00;
        self.raw[off] = repeat_count.clamp(1, 255) - 1;
        let [hi, lo] = interval_ms.to_be_bytes();
        self.raw[off + 1] = hi;
        self.raw[off + 2] = lo;
        self.raw[0x012d] = 0x00;
        self.recalculate_checksums();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_fire_key mode={} repeat={} interval={}ms raw=[{}]",
                m + 1,
                repeat_count,
                interval_ms,
                debug_log::hex(&self.raw[off..off + 3])
            ),
        );
    }

    pub fn get_led_mode(&self) -> u8 {
        if self.raw.len() != PROFILE_SIZE {
            return 0;
        }
        let mode_a5 = self.raw[0x00a5];
        let low = mode_a5 & 0x0f;
        if (mode_a5 & 0x80) == 0 || low == 0 || low >= 7 {
            6
        } else {
            low - 1
        }
    }

    pub fn set_led_mode(&mut self, mode: u8) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        let clean_mode = mode.min(6);
        self.raw[0x00a5] = 0x80 | (clean_mode + 1);
        self.recalculate_checksums();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_led_mode {} (0x00A5=0x{:02X})",
                clean_mode, self.raw[0x00a5]
            ),
        );
    }

    pub fn get_led_speed(&self) -> u8 {
        if self.raw.len() != PROFILE_SIZE {
            return 4;
        }
        // Stock MCU LED speed in 0x03F8: 7 = Slowest (UI 1), 0 = Fastest (UI 8).
        8 - self.raw[0x03f8].min(7)
    }

    pub fn set_led_speed(&mut self, speed: u8) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        self.raw[0x03f8] = 8 - speed.clamp(1, 8);
        self.recalculate_checksums();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_led_speed step={} (0x03F8=0x{:02X})",
                speed, self.raw[0x03f8]
            ),
        );
    }

    pub fn get_led_brightness(&self) -> u8 {
        if self.raw.len() != PROFILE_SIZE {
            return 0;
        }
        // Stock MCU LED brightness in 0x03F9 bit 7: 1 = Half (0x84), 0 = Full (0x04).
        if (self.raw[0x03f9] & 0x80) != 0 {
            1
        } else {
            0
        }
    }

    pub fn set_led_brightness(&mut self, dim: bool) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }
        let low = match self.raw[0x03f9] & 0x7f {
            0 => 0x04,
            v => v,
        };
        self.raw[0x03f9] = if dim { low | 0x80 } else { low };
        self.recalculate_checksums();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_led_brightness dim={} (0x03F9=0x{:02X})",
                dim, self.raw[0x03f9]
            ),
        );
    }

    /// Update a button binding slot (`0..12`) in ONLY Gaming (`0x00F1`) or Office (`0x00C0`) table.
    /// Type 0x02 records keep `byte[3] == 0x00` matching all authentic stock EM624 .bin files.
    pub fn set_mode_button_binding(&mut self, is_gaming: bool, slot_idx: usize, binding: [u8; 4]) {
        if self.raw.len() != PROFILE_SIZE || slot_idx >= 12 {
            return;
        }
        let table_base = if is_gaming { 0x00f1 } else { 0x00c0 };
        let offset = table_base + slot_idx * 4;
        let prev: [u8; 4] = self.raw[offset..offset + 4].try_into().unwrap_or([0; 4]);
        self.raw[offset..offset + 4].copy_from_slice(&binding);

        self.recalculate_checksums();
        self.refresh_stages();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_mode_button_binding mode={} slot={} @0x{:04X}: [{}] -> [{}]",
                if is_gaming { "Gaming" } else { "Office" },
                slot_idx + 1,
                offset,
                debug_log::hex(&prev),
                debug_log::hex(&binding),
            ),
        );
    }

    pub fn set_button_binding(&mut self, slot_idx: usize, binding: [u8; 4]) {
        if self.raw.len() != PROFILE_SIZE || slot_idx >= 12 {
            return;
        }
        let off_prev: [u8; 4] = self.raw[0x00c0 + slot_idx * 4..0x00c0 + slot_idx * 4 + 4]
            .try_into()
            .unwrap_or([0; 4]);
        let gam_prev: [u8; 4] = self.raw[0x00f1 + slot_idx * 4..0x00f1 + slot_idx * 4 + 4]
            .try_into()
            .unwrap_or([0; 4]);

        self.raw[0x00c0 + slot_idx * 4..0x00c0 + slot_idx * 4 + 4].copy_from_slice(&binding);
        self.raw[0x00f1 + slot_idx * 4..0x00f1 + slot_idx * 4 + 4].copy_from_slice(&binding);

        self.recalculate_checksums();
        self.refresh_stages();
        debug_log::log(
            "PROFILE",
            &format!(
                "set_button_binding(BOTH) slot={}: office [{}]->[{}], gaming [{}]->[{}]",
                slot_idx + 1,
                debug_log::hex(&off_prev),
                debug_log::hex(&binding),
                debug_log::hex(&gam_prev),
                debug_log::hex(&binding),
            ),
        );
    }

    pub fn write_macro_bytecode(&mut self, slot: usize, bytecode: &[u8]) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }

        let len = bytecode.len().min(256);
        let target_offset = match slot {
            0 => 0x01f0,
            _ => 0x0338,
        };

        if target_offset + len <= PROFILE_SIZE {
            self.raw[target_offset..target_offset + len].copy_from_slice(&bytecode[..len]);
        }

        let ext_offset = 0x0400 + (slot * 256);
        if ext_offset + len <= PROFILE_SIZE {
            self.raw[ext_offset..ext_offset + len].copy_from_slice(&bytecode[..len]);
        }

        self.recalculate_checksums();
    }

    pub fn is_button_table_valid(&self) -> bool {
        if self.raw.len() != PROFILE_SIZE {
            return false;
        }
        self.raw[0xa0..0x128] == VERIFIED_BUTTON_BLOCK[..]
            && self.raw[0x3f8..0x400] == VERIFIED_FOOTER[..]
    }

    pub fn apply_og_compat(&mut self) {
        if self.raw.len() != PROFILE_SIZE {
            return;
        }

        let user_stage_count = self.raw[0x002b].min(5);
        let mut dpi_nibbles = [0u8; 3];
        dpi_nibbles.copy_from_slice(&self.raw[0x2c..0x2f]);

        let mut dpi_rgb_colors = [0u8; 18];
        dpi_rgb_colors.copy_from_slice(&self.raw[0x57..0x69]);

        let user_rate_byte = self.raw[0x0004];
        let user_dpi_cfg = self.raw[0x00a6];
        let user_led_mode = self.raw[0x00a5];
        let user_led_footer = [self.raw[0x03f8], self.raw[0x03f9]];

        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        self.raw.copy_from_slice(baseline);

        self.raw[0x0004] = (user_rate_byte & 0x30) | 0xcf;
        self.raw[0x002b] = user_stage_count;
        self.raw[0x00a5] = user_led_mode;
        self.raw[0x00a6] = (user_dpi_cfg & 0x07).min(user_stage_count);

        self.raw[0x0005] = 0x0f;
        self.raw[0x0006] = 0x7f;
        self.raw[0x0007] = 0x7f;
        self.raw[0x0008] = 0xaf;

        self.raw[0x2c..0x2f].copy_from_slice(&dpi_nibbles);
        self.raw[0x57..0x69].copy_from_slice(&dpi_rgb_colors);
        self.raw[0x03f8..0x03fa].copy_from_slice(&user_led_footer);

        self.recalculate_checksums();
        self.refresh_stages();
    }

    pub fn sanitize_buttons(&mut self) -> bool {
        if self.raw.len() != PROFILE_SIZE {
            return false;
        }
        let was_valid = self.is_button_table_valid();
        self.raw[0xa0..0x128].copy_from_slice(&VERIFIED_BUTTON_BLOCK);
        self.raw[0x3f8..0x400].copy_from_slice(&VERIFIED_FOOTER);
        !was_valid
    }

    pub fn load_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path)?;
        let mut buf = Vec::with_capacity(PROFILE_SIZE);
        file.take((PROFILE_SIZE + 1) as u64).read_to_end(&mut buf)?;
        if buf.len() > PROFILE_SIZE {
            debug_log::log(
                "SEC_IO",
                &format!("rejected oversized profile file (> {PROFILE_SIZE} bytes)"),
            );
            bail!("Profile file exceeds expected {PROFILE_SIZE} bytes");
        }
        Self::from_bytes(&buf)
    }

    pub fn save_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let path_ref = path.as_ref();
        let is_protected_bin = |candidate: &str| {
            let lower = candidate.replace('\\', "/").to_ascii_lowercase();
            lower.contains("exampleprofiles/") && lower.ends_with(".bin")
        };
        if is_protected_bin(&path_ref.to_string_lossy()) {
            debug_log::log(
                "SEC_IO",
                &format!(
                    "blocked write to immutable example profile {}",
                    path_ref.display()
                ),
            );
            bail!(
                "Immutability Violation: Authentic reference files in exampleProfiles/*.bin are strictly read-only"
            );
        }
        if let Ok(canon) = path_ref.canonicalize() {
            if is_protected_bin(&canon.to_string_lossy()) {
                bail!(
                    "Immutability Violation: Authentic reference files in exampleProfiles/*.bin are strictly read-only"
                );
            }
        } else if let (Some(parent), Some(name)) = (path_ref.parent(), path_ref.file_name()) {
            let parent_dir = if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            };
            if let Ok(canon_parent) = parent_dir.canonicalize() {
                if is_protected_bin(&canon_parent.join(name).to_string_lossy()) {
                    bail!(
                        "Immutability Violation: Authentic reference files in exampleProfiles/*.bin are strictly read-only"
                    );
                }
            }
        }

        let parent_dir = path_ref
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let file_name = path_ref
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("profile");
        let tmp_path = parent_dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
        {
            let mut file = File::create(&tmp_path)?;
            if let Err(e) = file.write_all(&self.raw).and_then(|()| file.flush()) {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(e.into());
            }
        }
        if let Err(e) = std::fs::rename(&tmp_path, path_ref) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(e.into());
        }
        Ok(())
    }

    pub fn export_bin<P: AsRef<Path>>(&mut self, path: P) -> Result<()> {
        self.apply_safe_profile();
        self.recalculate_checksums();
        self.save_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_hid_key_name_full_keyboard() {
        assert_eq!(format_hid_key_name(0x4e), "Page Down");
        assert_eq!(format_hid_key_name(0x4b), "Page Up");
        assert_eq!(format_hid_key_name(0x2c), "Space");
        assert_eq!(format_hid_key_name(0x28), "Enter");
        assert_eq!(format_hid_key_name(0x58), "Numpad Enter");
        assert_eq!(format_hid_key_name(0x59), "Numpad 1");
        assert_eq!(format_hid_key_name(0x3a), "F1");
        assert_eq!(format_hid_key_name(0x45), "F12");
        assert_eq!(format_modifiers(0x01), "Ctrl+");
        assert_eq!(format_modifiers(0x08), "Win+");
        assert_eq!(format_modifiers(0x0a), "Shift+Win+");
    }

    #[test]
    fn test_daily_use_checksums_and_fire_key() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile =
            MouseProfile::from_bytes(baseline).expect("Failed to load DailyUse baseline");

        let c0 = MouseProfile::calculate_checksum(&profile.raw[0x0000..0x00a3]);
        let c1 = MouseProfile::calculate_checksum(&profile.raw[0x00a4..0x00bf]);
        let c2 = MouseProfile::calculate_checksum(&profile.raw[0x00c0..0x00f0]);
        let c3 = MouseProfile::calculate_checksum(&profile.raw[0x00f1..0x0121]);
        let c4 = MouseProfile::calculate_checksum(&profile.raw[0x03f8..0x03ff]);

        assert_eq!(c0, profile.raw[0x00a3]);
        assert_eq!(c1, profile.raw[0x00bf]);
        assert_eq!(c2, profile.raw[0x00f0]);
        assert_eq!(c3, profile.raw[0x0121]);
        assert_eq!(c4, profile.raw[0x03ff]);

        assert_eq!(
            profile.get_fire_key(0),
            FireKeyConfig {
                mode: 0,
                repeat_count: 3,
                interval_ms: 30
            }
        );
        assert_eq!(
            profile.get_fire_key(1),
            FireKeyConfig {
                mode: 1,
                repeat_count: 5,
                interval_ms: 30
            }
        );
        assert_eq!(
            profile.get_fire_key(2),
            FireKeyConfig {
                mode: 2,
                repeat_count: 8,
                interval_ms: 30
            }
        );

        profile.set_fire_key(1, 12, 45);
        assert_eq!(
            profile.get_fire_key(1),
            FireKeyConfig {
                mode: 1,
                repeat_count: 12,
                interval_ms: 45
            }
        );
    }

    #[test]
    fn test_safe_profile_clamping() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();

        profile.raw[0x2e] = 0xec;
        profile.apply_safe_profile();

        let high_nibble = (profile.raw[0x2e] >> 4) & 0x0f;
        assert!(high_nibble <= 14);
        assert_eq!(profile.raw[0x0004], 0xdf);
        assert_eq!(profile.raw[0x0007], 0x7f);
        assert_eq!(profile.raw[0x0008], 0xaf);
    }

    #[test]
    fn test_button_rebind_refresh_and_macro_decode() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();

        profile.raw[0x00f1..0x00f5].copy_from_slice(&[0x02, 0x00, 0x04, 0x00]);
        profile.refresh_stages();
        assert_eq!(profile.gaming_buttons[0].description, "A");

        profile.raw[0x00f5..0x00f9].copy_from_slice(&[0x10, 0x01, 0xf0, 0x00]);
        profile.apply_safe_profile();
        assert_eq!(profile.gaming_buttons[1].description, "Macro (@0x01F0)");
    }

    #[test]
    fn test_sensor_orientation_safeguard() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();

        assert_eq!(profile.raw[0x0006], 0x7f);
        profile.raw[0x0006] = 0x00;
        profile.apply_safe_profile();
        assert_eq!(profile.raw[0x0006], 0x7f);

        profile.raw[0x0006] = 0x01;
        profile.apply_standard_buttons();
        assert_eq!(profile.raw[0x0006], 0x7f);
    }

    #[test]
    fn test_hardware_register_setters() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();

        assert_eq!(profile.get_polling_rate(), 250);
        assert_eq!(profile.get_led_mode(), 6);
        assert_eq!(profile.get_led_speed(), 1);
        assert_eq!(profile.get_led_brightness(), 0);
        assert_eq!(profile.get_active_dpi_config(), (6, 1));

        profile.set_polling_rate(1000);
        assert_eq!(profile.get_polling_rate(), 1000);
        assert_eq!(profile.raw[0x0004], 0xff);
        assert_eq!(profile.raw[0x00ac], 0x00);

        profile.set_active_dpi_config(4, 2);
        assert_eq!(profile.raw[0x002b], 3);
        assert_eq!(profile.raw[0x00a6], 2);
        assert_eq!(profile.get_active_dpi_config(), (4, 2));

        profile.set_dpi_stage_level(0, 6);
        assert_eq!(profile.dpi_stages[0].approx_dpi, 1600);

        profile.set_led_speed(4);
        profile.set_led_brightness(true);
        assert_eq!(profile.get_led_speed(), 4);
        assert_eq!(profile.get_led_brightness(), 1);
        assert_eq!(profile.raw[0x03f8], 4);
        assert_eq!(profile.raw[0x03f9], 0x84);

        // Changing LED mode must preserve 0x03F8 speed and 0x03F9 brightness.
        profile.set_led_mode(3);
        assert_eq!(profile.get_led_mode(), 3);
        assert_eq!(profile.raw[0x00a5], 0x84);
        assert_eq!(profile.raw[0x03f8], 4);
        assert_eq!(profile.raw[0x03f9], 0x84);

        profile.set_led_brightness(false);
        assert_eq!(profile.get_led_brightness(), 0);
        assert_eq!(profile.raw[0x03f9], 0x04);
        assert_eq!(
            profile.raw[0x03ff],
            MouseProfile::calculate_checksum(&profile.raw[0x03f8..0x03ff])
        );

        profile.set_led_mode(6);
        assert_eq!(profile.get_led_mode(), 6);
        assert_eq!(profile.raw[0x00a5], 0x87);

        profile.set_stage_color(
            0,
            RgbColor {
                r: 12,
                g: 34,
                b: 56,
            },
        );
        assert_eq!(&profile.raw[0x0057..0x005a], &[12, 34, 56]);
    }

    #[test]
    fn test_physical_slots_and_stock_opcodes_decode() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();

        assert_eq!(
            profile.gaming_buttons[1].physical_button,
            "Button 5: Backward (Side 2)"
        );
        assert_eq!(
            profile.gaming_buttons[4].physical_button,
            "Button 4: Forward (Side 1)"
        );
        assert_eq!(
            profile.gaming_buttons[5].physical_button,
            "Button 6: DPI + (Top Front)"
        );
        assert_eq!(
            profile.gaming_buttons[8].physical_button,
            "Button 7: DPI - (Top Back)"
        );

        profile.set_mode_button_binding(true, 5, [0x09, 0x01, 0x00, 0x00]);
        profile.set_mode_button_binding(true, 8, [0x09, 0x02, 0x00, 0x00]);
        profile.set_mode_button_binding(true, 1, [0x09, 0x00, 0x00, 0x00]);
        profile.set_mode_button_binding(true, 4, [0x07, 0x80, 0x00, 0x00]);
        profile.set_mode_button_binding(true, 6, [0x08, 0x00, 0x00, 0x00]);
        profile.set_mode_button_binding(true, 3, [0x0e, 0x00, 0x00, 0x00]);

        assert_eq!(profile.gaming_buttons[5].description, "DPI +");
        assert_eq!(profile.gaming_buttons[8].description, "DPI -");
        assert_eq!(profile.gaming_buttons[1].description, "DPI Loop");
        assert_eq!(profile.gaming_buttons[4].description, "Office Mode Switch");
        assert_eq!(profile.gaming_buttons[6].description, "LED ON/OFF");
        assert_eq!(profile.gaming_buttons[3].description, "LED Mode Switch");
    }

    #[test]
    fn test_export_bin_compatibility_and_immutability() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile =
            MouseProfile::from_bytes(baseline).expect("Failed to load DailyUse baseline");

        let immutability_err = profile.export_bin("exampleProfiles/DailyUse.bin");
        assert!(immutability_err.is_err());
        let mixed_case_err = profile.export_bin("EXAMPLEPROFILES/test_readonly.BIN");
        assert!(mixed_case_err.is_err());

        let temp_dir = std::env::temp_dir();
        let export_path = temp_dir.join("em624_test_compat_export.bin");
        profile.export_bin(&export_path).unwrap();

        let exported_data = std::fs::read(&export_path).unwrap();
        assert_eq!(exported_data.len(), PROFILE_SIZE);
        assert_eq!(&exported_data[0..4], &[0x1b, 0xcf, 0x08, 0xb8]);
        assert_eq!(exported_data[0x0006], 0x7f);
        let _ = std::fs::remove_file(&export_path);

        let huge_path = temp_dir.join("em624_test_oversized_profile.em624");
        std::fs::write(&huge_path, vec![0u8; PROFILE_SIZE + 32]).unwrap();
        assert!(MouseProfile::load_file(&huge_path).is_err());
        let _ = std::fs::remove_file(&huge_path);
    }

    #[test]
    fn test_set_button_binding_refreshes_cached_tables_and_checksums() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();
        profile.set_active_mode(false);
        assert!(!profile.is_gaming_mode);

        let sides = [(1, [0x02, 0x00, 0x14, 0x00]), (4, [0x02, 0x00, 0x2c, 0x00])];
        for (slot, binding) in sides {
            profile.set_button_binding(slot, binding);
        }
        assert_eq!(profile.office_buttons[4].param3, 0x00);
        assert_eq!(profile.gaming_buttons[4].param3, 0x00);
        assert_eq!(profile.office_buttons[4].description, "Space");

        profile.set_mode_button_binding(true, 1, [0x01, 0x08, 0x00, 0x02]);
        assert_eq!(profile.gaming_buttons[1].description, "Backward (Side 2)");
        assert_eq!(profile.office_buttons[1].description, "Q");
        profile.set_mode_button_binding(true, 4, [0x01, 0x10, 0x00, 0x00]);
        assert_eq!(profile.gaming_buttons[4].description, "Forward (Side 1)");
        assert_eq!(
            profile.raw[0x00f0],
            MouseProfile::calculate_checksum(&profile.raw[0x00c0..0x00f0])
        );
        assert_eq!(
            profile.raw[0x0121],
            MouseProfile::calculate_checksum(&profile.raw[0x00f1..0x0121])
        );
    }
}
