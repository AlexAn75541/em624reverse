use crate::debug_log;
use crate::profile::MouseProfile;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const MACRO_SLOT_COUNT: usize = 100;
pub const MACRO_NAME_LEN: usize = 16;
pub const MACRO_BYTECODE_LEN: usize = 256;
pub const MACRO_SLOT_LEN: usize = MACRO_NAME_LEN + MACRO_BYTECODE_LEN; // 272 bytes
pub const MACRO_FILE_LEN: usize = MACRO_SLOT_COUNT * MACRO_SLOT_LEN; // 27,200 bytes

// Opcodes reversed from EM624 Mouse.exe (VA 0x00595820..0x00595dfe)
pub const OP_MOUSE_LEFT_DOWN: u8 = 0xa1;
pub const OP_MOUSE_LEFT_UP: u8 = 0x21;
pub const OP_MOUSE_RIGHT_DOWN: u8 = 0xa2;
pub const OP_MOUSE_RIGHT_UP: u8 = 0x22;
pub const OP_MOUSE_MIDDLE_DOWN: u8 = 0xa4;
pub const OP_MOUSE_MIDDLE_UP: u8 = 0x24;
pub const OP_MOUSE_BACKWARD_DOWN: u8 = 0xa8;
pub const OP_MOUSE_BACKWARD_UP: u8 = 0x28;
pub const OP_MOUSE_FORWARD_DOWN: u8 = 0xb0;
pub const OP_MOUSE_FORWARD_UP: u8 = 0x30;

pub const OP_KEY_DOWN: u8 = 0x82;
pub const OP_KEY_UP: u8 = 0x02;

pub const OP_MODIFIER_DOWN: u8 = 0x81;
pub const OP_MODIFIER_UP: u8 = 0x01;

pub const OP_DELAY: u8 = 0xfe;
pub const OP_LOOP_COUNT: u8 = 0xfd;
pub const OP_TERMINATE: u8 = 0xfc;
pub const OP_LOOP_HOLD: u8 = 0xfb;

pub const HW_MACRO_REGION_START: usize = 0x01f0;
pub const HW_MACRO_REGION_LEN: usize = 0x0200; // 512 bytes (0x01F0..0x03EF)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroCycleMode {
    /// 0xFC: Cycle until any key is pressed / released
    ReleaseStop,
    /// 0xFB: Cycle while the assigned mouse button is held down
    HoldToRepeat,
    /// 0xFD <count> 0xFE: Repeat exactly N times (1..=250)
    RepeatCount(u8),
}

impl Default for MacroCycleMode {
    fn default() -> Self {
        Self::RepeatCount(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroAction {
    MouseDown(MouseButton),
    MouseUp(MouseButton),
    KeyDown(u8),
    KeyUp(u8),
    ModifierDown(ModifierKey),
    ModifierUp(ModifierKey),
    Delay(u16),
    Loop(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModifierKey {
    Ctrl,
    Shift,
    Alt,
    Win,
    Other(u8),
}

impl ModifierKey {
    pub fn to_byte(self) -> u8 {
        match self {
            ModifierKey::Ctrl => 0x01,
            ModifierKey::Shift => 0x02,
            ModifierKey::Alt => 0x04,
            ModifierKey::Win => 0x08,
            ModifierKey::Other(b) => b,
        }
    }

    pub fn from_byte(b: u8) -> Self {
        match b {
            0x01 => ModifierKey::Ctrl,
            0x02 => ModifierKey::Shift,
            0x04 => ModifierKey::Alt,
            0x08 => ModifierKey::Win,
            _ => ModifierKey::Other(b),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroEntry {
    pub name: String,
    pub actions: Vec<MacroAction>,
    #[serde(default)]
    pub cycle_mode: MacroCycleMode,
}

impl MacroEntry {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            actions: Vec::new(),
            cycle_mode: MacroCycleMode::RepeatCount(1),
        }
    }

    /// Encode into exact Sunplus SPCP6651B MCU hardware macro bytecode (`0x0058eccc` / `0x005af134`):
    /// - Delays are encoded as `0xFE <ticks>` where `ticks = (ms / 10).clamp(1, 255)` (10ms per tick).
    /// - Ends with cycle footer: `0xFC` (ReleaseStop), `0xFB` (HoldToRepeat), or `0xFD <count> 0xFE` (RepeatCount).
    pub fn to_hardware_bytes(&self) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(64);
        for action in &self.actions {
            match action {
                MacroAction::MouseDown(btn) => {
                    out.push(match btn {
                        MouseButton::Left => OP_MOUSE_LEFT_DOWN,
                        MouseButton::Right => OP_MOUSE_RIGHT_DOWN,
                        MouseButton::Middle => OP_MOUSE_MIDDLE_DOWN,
                        MouseButton::Forward => OP_MOUSE_FORWARD_DOWN,
                        MouseButton::Backward => OP_MOUSE_BACKWARD_DOWN,
                    });
                }
                MacroAction::MouseUp(btn) => {
                    out.push(match btn {
                        MouseButton::Left => OP_MOUSE_LEFT_UP,
                        MouseButton::Right => OP_MOUSE_RIGHT_UP,
                        MouseButton::Middle => OP_MOUSE_MIDDLE_UP,
                        MouseButton::Forward => OP_MOUSE_FORWARD_UP,
                        MouseButton::Backward => OP_MOUSE_BACKWARD_UP,
                    });
                }
                MacroAction::KeyDown(k) => {
                    out.push(OP_KEY_DOWN);
                    out.push(*k);
                }
                MacroAction::KeyUp(k) => {
                    out.push(OP_KEY_UP);
                    out.push(*k);
                }
                MacroAction::ModifierDown(m) => {
                    out.push(OP_MODIFIER_DOWN);
                    out.push(m.to_byte());
                }
                MacroAction::ModifierUp(m) => {
                    out.push(OP_MODIFIER_UP);
                    out.push(m.to_byte());
                }
                MacroAction::Delay(ms) => {
                    let ticks = (*ms / 10).clamp(1, 255) as u8;
                    out.push(OP_DELAY);
                    out.push(ticks);
                }
                MacroAction::Loop(_) => {}
            }
        }
        match self.cycle_mode {
            MacroCycleMode::ReleaseStop => out.push(OP_TERMINATE),
            MacroCycleMode::HoldToRepeat => out.push(OP_LOOP_HOLD),
            MacroCycleMode::RepeatCount(n) => {
                out.push(OP_LOOP_COUNT);
                out.push(n.clamp(1, 250));
                out.push(OP_DELAY);
            }
        }
        if out.len() > MACRO_BYTECODE_LEN {
            bail!("Hardware macro exceeded 256 bytes");
        }
        Ok(out)
    }

    /// Decode a hardware macro slice from `0x01F0..0x03EF`.
    pub fn from_hardware_slice(name: String, raw: &[u8]) -> Self {
        let mut actions = Vec::new();
        let mut cycle_mode = MacroCycleMode::RepeatCount(1);
        let mut idx = 0;

        while idx < raw.len() {
            let op = raw[idx];
            if op == 0x00 || op == 0xff {
                break;
            }
            match op {
                OP_TERMINATE => {
                    cycle_mode = MacroCycleMode::ReleaseStop;
                    break;
                }
                OP_LOOP_HOLD => {
                    cycle_mode = MacroCycleMode::HoldToRepeat;
                    break;
                }
                OP_LOOP_COUNT => {
                    if idx + 1 < raw.len() {
                        cycle_mode = MacroCycleMode::RepeatCount(raw[idx + 1].max(1));
                    }
                    break;
                }
                OP_MOUSE_LEFT_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Left));
                    idx += 1;
                }
                OP_MOUSE_LEFT_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Left));
                    idx += 1;
                }
                OP_MOUSE_RIGHT_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Right));
                    idx += 1;
                }
                OP_MOUSE_RIGHT_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Right));
                    idx += 1;
                }
                OP_MOUSE_MIDDLE_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Middle));
                    idx += 1;
                }
                OP_MOUSE_MIDDLE_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Middle));
                    idx += 1;
                }
                OP_MOUSE_FORWARD_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Forward));
                    idx += 1;
                }
                OP_MOUSE_FORWARD_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Forward));
                    idx += 1;
                }
                OP_MOUSE_BACKWARD_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Backward));
                    idx += 1;
                }
                OP_MOUSE_BACKWARD_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Backward));
                    idx += 1;
                }
                OP_KEY_DOWN => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::KeyDown(raw[idx + 1]));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_KEY_UP => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::KeyUp(raw[idx + 1]));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_MODIFIER_DOWN => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::ModifierDown(ModifierKey::from_byte(
                            raw[idx + 1],
                        )));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_MODIFIER_UP => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::ModifierUp(ModifierKey::from_byte(
                            raw[idx + 1],
                        )));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_DELAY => {
                    if idx + 1 < raw.len() {
                        let ticks = raw[idx + 1] as u16;
                        actions.push(MacroAction::Delay(ticks * 10));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                _ => {
                    idx += 1;
                }
            }
        }

        Self {
            name,
            actions,
            cycle_mode,
        }
    }

    /// Compile actions into 256-byte MacroData.dat disk bytecode buffer.
    pub fn compile_bytecode(&self) -> Result<[u8; MACRO_BYTECODE_LEN]> {
        let mut buf = [0u8; MACRO_BYTECODE_LEN];
        let mut pos = 0;

        for action in &self.actions {
            match action {
                MacroAction::MouseDown(btn) => {
                    if pos >= MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = match btn {
                        MouseButton::Left => OP_MOUSE_LEFT_DOWN,
                        MouseButton::Right => OP_MOUSE_RIGHT_DOWN,
                        MouseButton::Middle => OP_MOUSE_MIDDLE_DOWN,
                        MouseButton::Forward => OP_MOUSE_FORWARD_DOWN,
                        MouseButton::Backward => OP_MOUSE_BACKWARD_DOWN,
                    };
                    pos += 1;
                }
                MacroAction::MouseUp(btn) => {
                    if pos >= MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = match btn {
                        MouseButton::Left => OP_MOUSE_LEFT_UP,
                        MouseButton::Right => OP_MOUSE_RIGHT_UP,
                        MouseButton::Middle => OP_MOUSE_MIDDLE_UP,
                        MouseButton::Forward => OP_MOUSE_FORWARD_UP,
                        MouseButton::Backward => OP_MOUSE_BACKWARD_UP,
                    };
                    pos += 1;
                }
                MacroAction::KeyDown(key) => {
                    if pos + 2 > MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = OP_KEY_DOWN;
                    buf[pos + 1] = *key;
                    pos += 2;
                }
                MacroAction::KeyUp(key) => {
                    if pos + 2 > MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = OP_KEY_UP;
                    buf[pos + 1] = *key;
                    pos += 2;
                }
                MacroAction::ModifierDown(m) => {
                    if pos + 2 > MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = OP_MODIFIER_DOWN;
                    buf[pos + 1] = m.to_byte();
                    pos += 2;
                }
                MacroAction::ModifierUp(m) => {
                    if pos + 2 > MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = OP_MODIFIER_UP;
                    buf[pos + 1] = m.to_byte();
                    pos += 2;
                }
                MacroAction::Delay(ms) => {
                    if pos + 3 > MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = OP_DELAY;
                    buf[pos + 1] = ((*ms >> 8) & 0xff) as u8;
                    buf[pos + 2] = (*ms & 0xff) as u8;
                    pos += 3;
                }
                MacroAction::Loop(count) => {
                    if pos + 2 > MACRO_BYTECODE_LEN {
                        bail!("Macro bytecode exceeded 256 bytes limit");
                    }
                    buf[pos] = OP_LOOP_COUNT;
                    buf[pos + 1] = *count;
                    pos += 2;
                }
            }
        }

        if pos < MACRO_BYTECODE_LEN {
            buf[pos] = OP_TERMINATE;
        }

        Ok(buf)
    }

    /// Disassemble a 256-byte MacroData.dat bytecode buffer into high-level actions.
    pub fn disassemble_bytecode(name: String, raw: &[u8]) -> Self {
        let mut actions = Vec::new();
        let mut idx = 0;

        while idx < raw.len().min(MACRO_BYTECODE_LEN) {
            let op = raw[idx];
            if op == 0x00 || op == OP_TERMINATE {
                break;
            }

            match op {
                OP_MOUSE_LEFT_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Left));
                    idx += 1;
                }
                OP_MOUSE_LEFT_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Left));
                    idx += 1;
                }
                OP_MOUSE_RIGHT_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Right));
                    idx += 1;
                }
                OP_MOUSE_RIGHT_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Right));
                    idx += 1;
                }
                OP_MOUSE_MIDDLE_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Middle));
                    idx += 1;
                }
                OP_MOUSE_MIDDLE_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Middle));
                    idx += 1;
                }
                OP_MOUSE_FORWARD_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Forward));
                    idx += 1;
                }
                OP_MOUSE_FORWARD_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Forward));
                    idx += 1;
                }
                OP_MOUSE_BACKWARD_DOWN => {
                    actions.push(MacroAction::MouseDown(MouseButton::Backward));
                    idx += 1;
                }
                OP_MOUSE_BACKWARD_UP => {
                    actions.push(MacroAction::MouseUp(MouseButton::Backward));
                    idx += 1;
                }
                OP_KEY_DOWN => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::KeyDown(raw[idx + 1]));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_KEY_UP => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::KeyUp(raw[idx + 1]));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_MODIFIER_DOWN => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::ModifierDown(ModifierKey::from_byte(
                            raw[idx + 1],
                        )));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_MODIFIER_UP => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::ModifierUp(ModifierKey::from_byte(
                            raw[idx + 1],
                        )));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                OP_DELAY => {
                    if idx + 2 < raw.len() {
                        let ms = ((raw[idx + 1] as u16) << 8) | (raw[idx + 2] as u16);
                        actions.push(MacroAction::Delay(ms));
                        idx += 3;
                    } else {
                        break;
                    }
                }
                OP_LOOP_COUNT => {
                    if idx + 1 < raw.len() {
                        actions.push(MacroAction::Loop(raw[idx + 1]));
                        idx += 2;
                    } else {
                        break;
                    }
                }
                _ => {
                    idx += 1;
                }
            }
        }

        Self {
            name,
            actions,
            cycle_mode: MacroCycleMode::RepeatCount(1),
        }
    }
}

/// Pack macros into the 2048-byte profile buffer at `0x01F0..0x03EF` (512 bytes)
/// matching Delphi `PackMacrosIntoProfileBuffer` (`0x0058eccc`).
/// Returns `(macro_index, start_offset, byte_len)` for each packed macro.
pub fn pack_macros_to_profile(
    bank: &MacroBank,
    profile_raw: &mut [u8],
) -> Result<Vec<(usize, u16, u8)>> {
    if profile_raw.len() < HW_MACRO_REGION_START + HW_MACRO_REGION_LEN {
        bail!("Profile buffer too small for macro region");
    }
    profile_raw[HW_MACRO_REGION_START..HW_MACRO_REGION_START + HW_MACRO_REGION_LEN].fill(0xff);

    let mut placements = Vec::new();
    let mut cursor = HW_MACRO_REGION_START;

    for (idx, entry) in bank.macros.iter().enumerate() {
        if entry.actions.is_empty() {
            continue;
        }
        let hw_bytes = entry.to_hardware_bytes()?;
        let len = hw_bytes.len();
        if cursor + len > HW_MACRO_REGION_START + HW_MACRO_REGION_LEN {
            bail!(
                "Macro bank exceeds 512-byte EEPROM macro budget (0x01F0..0x03EF) at macro #{}",
                idx + 1
            );
        }
        profile_raw[cursor..cursor + len].copy_from_slice(&hw_bytes);
        debug_log::log(
            "MACRO_PACK",
            &format!(
                "packed #{} '{}' @0x{:04X} len={}B bytes=[{}]",
                idx + 1,
                entry.name,
                cursor,
                len,
                debug_log::hex(&hw_bytes)
            ),
        );
        placements.push((idx, cursor as u16, len as u8));
        cursor += len;
    }

    Ok(placements)
}

/// Bind a packed hardware macro EEPROM offset (`>= 0x01F0`) to button slot `slot_idx` (`0..11`)
/// using the exact stock Delphi record `[0x10, offset_msb, offset_lsb, 0x00]` (`0x0058f364`).
pub fn bind_macro_to_slot(profile: &mut MouseProfile, slot_idx: usize, eeprom_offset: u16) {
    let [hi, lo] = eeprom_offset.to_be_bytes();
    profile.set_button_binding(slot_idx, [0x10, hi, lo, 0x00]);
}

/// Unpack hardware macros embedded in a 2048-byte profile buffer (`0x0058ea38`:
/// scans Office `0x00C0..0x00EF` and Gaming `0x00F1..0x0120` button tables for `Type == 0x10`).
/// Supports both stock `p3 == 0x00` (scan until terminator) and explicit `p3 > 0` length bytes.
pub fn unpack_macros_from_profile(profile_raw: &[u8]) -> Vec<(u8, u16, MacroEntry)> {
    let mut found = Vec::new();
    let region_end = HW_MACRO_REGION_START + HW_MACRO_REGION_LEN;
    if profile_raw.len() < region_end {
        return found;
    }

    for &(table_base, is_gaming) in &[(0x00c0usize, false), (0x00f1usize, true)] {
        for slot in 0..12usize {
            let off = table_base + slot * 4;
            if profile_raw[off] == 0x10 {
                let start =
                    ((profile_raw[off + 1] as usize) << 8) | (profile_raw[off + 2] as usize);
                let len = profile_raw[off + 3] as usize;
                let end = if len == 0 {
                    region_end
                } else {
                    start.saturating_add(len)
                };
                if start >= HW_MACRO_REGION_START && end <= region_end && start < end {
                    let label = format!(
                        "{} Slot {} Macro",
                        if is_gaming { "Game" } else { "Office" },
                        slot + 1
                    );
                    let entry = MacroEntry::from_hardware_slice(label, &profile_raw[start..end]);
                    if !entry.actions.is_empty() {
                        found.push((slot as u8, start as u16, entry));
                    }
                }
            }
        }
    }

    found
}

/// Total hardware EEPROM bytes required if all non-empty macros are packed into `0x01F0..0x03EF`.
pub fn estimate_packed_bytes(bank: &MacroBank) -> usize {
    bank.macros
        .iter()
        .filter(|m| !m.actions.is_empty())
        .filter_map(|m| m.to_hardware_bytes().ok())
        .map(|b| b.len())
        .sum()
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct MacroBank {
    pub macros: Vec<MacroEntry>,
}

impl MacroBank {
    pub fn load_file(path: &Path) -> Result<Self> {
        use std::io::Read as _;
        let file = fs::File::open(path)
            .with_context(|| format!("Failed to read macro bank: {}", path.display()))?;
        let mut bytes = Vec::with_capacity(MACRO_FILE_LEN);
        file.take((MACRO_FILE_LEN + 1) as u64)
            .read_to_end(&mut bytes)
            .with_context(|| format!("Failed to read macro bank: {}", path.display()))?;
        if bytes.len() > MACRO_FILE_LEN {
            debug_log::log(
                "SEC_IO",
                &format!(
                    "rejected oversized macro bank {} (> {MACRO_FILE_LEN} bytes)",
                    path.display()
                ),
            );
            bail!("Invalid macro bank size: exceeds maximum {MACRO_FILE_LEN} bytes");
        }
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != MACRO_FILE_LEN {
            bail!(
                "Invalid macro bank size: expected {} bytes, got {}",
                MACRO_FILE_LEN,
                bytes.len()
            );
        }

        let mut macros = Vec::new();
        for i in 0..MACRO_SLOT_COUNT {
            let offset = i * MACRO_SLOT_LEN;
            let name_bytes = &bytes[offset..offset + MACRO_NAME_LEN];
            let name_end = name_bytes
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(MACRO_NAME_LEN);
            let name = String::from_utf8_lossy(&name_bytes[..name_end])
                .trim()
                .to_string();

            if !name.is_empty() {
                let code_bytes = &bytes[offset + MACRO_NAME_LEN..offset + MACRO_SLOT_LEN];
                let entry = MacroEntry::disassemble_bytecode(name, code_bytes);
                macros.push(entry);
            }
        }

        Ok(Self { macros })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; MACRO_FILE_LEN];

        for (i, entry) in self.macros.iter().take(MACRO_SLOT_COUNT).enumerate() {
            let offset = i * MACRO_SLOT_LEN;
            let name_bytes = entry.name.as_bytes();
            let copy_len = name_bytes.len().min(MACRO_NAME_LEN - 1);
            buf[offset..offset + copy_len].copy_from_slice(&name_bytes[..copy_len]);

            let code = entry.compile_bytecode()?;
            buf[offset + MACRO_NAME_LEN..offset + MACRO_SLOT_LEN].copy_from_slice(&code);
        }

        Ok(buf)
    }

    pub fn save_file(&self, path: &Path) -> Result<()> {
        let bytes = self.to_bytes()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let parent_dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("macros");
        let tmp_path = parent_dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
        if let Err(e) = fs::write(&tmp_path, bytes) {
            let _ = fs::remove_file(&tmp_path);
            return Err(e)
                .with_context(|| format!("Failed to save macro bank: {}", path.display()));
        }
        if let Err(e) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(e)
                .with_context(|| format!("Failed to save macro bank: {}", path.display()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_macro_compile_disassemble_roundtrip() {
        let mut entry = MacroEntry::new("Test Burst");
        entry
            .actions
            .push(MacroAction::MouseDown(MouseButton::Left));
        entry.actions.push(MacroAction::Delay(45));
        entry.actions.push(MacroAction::MouseUp(MouseButton::Left));
        entry.actions.push(MacroAction::Delay(150));
        entry.actions.push(MacroAction::KeyDown(0x11));
        entry.actions.push(MacroAction::Delay(30));
        entry.actions.push(MacroAction::KeyUp(0x11));

        let bytecode = entry.compile_bytecode().unwrap();
        assert_eq!(bytecode[0], OP_MOUSE_LEFT_DOWN);
        assert_eq!(bytecode[1], OP_DELAY);
        assert_eq!(bytecode[2], 0x00);
        assert_eq!(bytecode[3], 45);
        assert_eq!(bytecode[4], OP_MOUSE_LEFT_UP);

        let roundtrip = MacroEntry::disassemble_bytecode("Test Burst".to_string(), &bytecode);
        assert_eq!(roundtrip.actions, entry.actions);

        let mut side_macro = MacroEntry::new("Side Buttons");
        side_macro
            .actions
            .push(MacroAction::MouseDown(MouseButton::Backward));
        side_macro
            .actions
            .push(MacroAction::MouseUp(MouseButton::Backward));
        side_macro
            .actions
            .push(MacroAction::MouseDown(MouseButton::Forward));
        side_macro
            .actions
            .push(MacroAction::MouseUp(MouseButton::Forward));
        let side_bytecode = side_macro.compile_bytecode().unwrap();
        assert_eq!(side_bytecode[0], OP_MOUSE_BACKWARD_DOWN);
        assert_eq!(side_bytecode[1], OP_MOUSE_BACKWARD_UP);
        assert_eq!(side_bytecode[2], OP_MOUSE_FORWARD_DOWN);
        assert_eq!(side_bytecode[3], OP_MOUSE_FORWARD_UP);
    }

    #[test]
    fn test_hardware_pack_bind_and_unpack_roundtrip() {
        let baseline = include_bytes!("../../../exampleProfiles/DailyUse.bin");
        let mut profile = MouseProfile::from_bytes(baseline).unwrap();

        let mut bank = MacroBank::default();
        for (mode, key) in [
            (MacroCycleMode::ReleaseStop, 0x04),
            (MacroCycleMode::HoldToRepeat, 0x05),
            (MacroCycleMode::RepeatCount(5), 0x06),
        ] {
            let mut m = MacroEntry::new("M");
            m.cycle_mode = mode;
            m.actions.push(MacroAction::KeyDown(key));
            m.actions.push(MacroAction::Delay(30));
            m.actions.push(MacroAction::KeyUp(key));
            bank.macros.push(m);
        }

        let placements = pack_macros_to_profile(&bank, &mut profile.raw).unwrap();
        assert_eq!(placements.len(), 3);
        assert_eq!(placements[0].1, 0x01f0);

        bind_macro_to_slot(&mut profile, 1, placements[0].1);
        bind_macro_to_slot(&mut profile, 4, placements[2].1);

        assert_eq!(&profile.raw[0x00f5..0x00f9], &[0x10, 0x01, 0xf0, 0x00]);

        let unpacked = unpack_macros_from_profile(&profile.raw);
        assert!(!unpacked.is_empty());
        let first = unpacked.iter().find(|(slot, _, _)| *slot == 1).unwrap();
        assert_eq!(first.1, 0x01f0);
        assert_eq!(first.2.cycle_mode, MacroCycleMode::ReleaseStop);
        assert_eq!(first.2.actions, bank.macros[0].actions);

        let third = unpacked.iter().find(|(slot, _, _)| *slot == 4).unwrap();
        assert_eq!(third.2.cycle_mode, MacroCycleMode::RepeatCount(5));
    }

    #[test]
    fn test_empty_macro_bank_roundtrip() {
        let bank = MacroBank::default();
        let bytes = bank.to_bytes().unwrap();
        assert_eq!(bytes.len(), MACRO_FILE_LEN);

        let loaded = MacroBank::from_bytes(&bytes).unwrap();
        assert_eq!(loaded.macros.len(), 0);
    }

    #[test]
    fn test_oversized_macro_bank_rejected() {
        let tmp = std::env::temp_dir().join("em624_test_oversized_macros.bin");
        fs::write(&tmp, vec![0u8; MACRO_FILE_LEN + 64]).unwrap();
        assert!(MacroBank::load_file(&tmp).is_err());
        let _ = fs::remove_file(&tmp);
    }
}
