use anyhow::{bail, Result};
use std::{collections::BTreeMap, fmt::Write};

pub const VID: u16 = 0x1bcf;
pub const PID: u16 = 0x08b8;
pub const PROFILE_SIZE: usize = 2048;
pub const MAGIC: [u8; 4] = [0x1b, 0xcf, 0x08, 0xb8];
pub const READ_PROFILE: [u8; 8] = [0x40, 0x09, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00];
pub const CHIP_ID_CMD: [u8; 8] = [0x40, 0x0d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
pub const LED_COMMIT_CMD: [u8; 8] = [0x40, 0x01, 0x07, 0xb4, 0x30, 0x00, 0x00, 0x00];
pub const COMMIT_0E_CMD: [u8; 8] = [0x40, 0x0e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
pub const MCU_RAM_LED_SPEED: u16 = 0x07c4;
pub const MCU_RAM_LED_BRIGHTNESS: u16 = 0x07c5;
pub const MCU_RAM_LED_COMMIT: u16 = 0x07b4;
pub const DPI_STEPS: [u32; 15] = [
    200, 400, 600, 800, 1000, 1200, 1600, 2000, 2400, 3200, 4800, 6400, 8000, 10000, 12000,
];

#[cfg(any(windows, test))]
pub fn windows_mouse_path(path: &str) -> bool {
    let path = path.to_ascii_uppercase();
    let mut parts = path.split('#');
    parts.next() == Some(r"\\?\HID")
        && parts.next().is_some_and(|id| {
            let has = |field| id.split('&').any(|part| part == field);
            has("VID_1BCF") && has("PID_08B8") && has("MI_00")
        })
}

/// Decode EM624 MI_00 mouse HID input reports.
/// Matches the live device report descriptor (`1BCF:08B8` interface 0):
/// 6 bytes `[buttons, dX_lo, dX_hi, dY_lo, dY_hi, wheel_i8]`, with 3/4-byte boot fallback.
pub fn decode_mouse_hid_report(report: &[u8]) -> Option<(u8, i16, i16, i8)> {
    match report {
        [buttons, xl, xh, yl, yh, wheel, ..] => Some((
            *buttons,
            i16::from_le_bytes([*xl, *xh]),
            i16::from_le_bytes([*yl, *yh]),
            *wheel as i8,
        )),
        [buttons, dx, dy, wheel] => {
            Some((*buttons, *dx as i8 as i16, *dy as i8 as i16, *wheel as i8))
        }
        [buttons, dx, dy] => Some((*buttons, *dx as i8 as i16, *dy as i8 as i16, 0)),
        _ => None,
    }
}

/// Strict 6-byte native motion report decoder used by `diag`.
pub fn motion(report: &[u8]) -> Option<(u8, i16, i16, i8)> {
    let &[buttons, xl, xh, yl, yh, wheel] = report else {
        return None;
    };
    Some((
        buttons,
        i16::from_le_bytes([xl, xh]),
        i16::from_le_bytes([yl, yh]),
        wheel as i8,
    ))
}

/// Build one `0x40 0x05` direct register write packet for 1 to 3 bytes.
/// Byte 7 holds the byte count (`1..=3`), so 4 bytes would overwrite the length field.
pub fn build_register_write_3b(addr: u16, values: &[u8]) -> Result<[u8; 8]> {
    if values.is_empty() || values.len() > 3 {
        bail!(
            "0x40 0x05 register write accepts 1 to 3 bytes, got {}",
            values.len()
        );
    }
    let mut cmd = [0u8; 8];
    cmd[0] = 0x40;
    cmd[1] = 0x05;
    cmd[2] = ((addr >> 8) & 0xff) as u8;
    cmd[3] = (addr & 0xff) as u8;
    cmd[4..4 + values.len()].copy_from_slice(values);
    cmd[7] = values.len() as u8;
    Ok(cmd)
}

/// Build one `0x40 0x01` MCU RAM command (`FUN_005b7e18` / `cb_MCULEDNumChange`).
pub fn build_mcu_ram_write(addr: u16, value: u8) -> [u8; 8] {
    [
        0x40,
        0x01,
        ((addr >> 8) & 0xff) as u8,
        (addr & 0xff) as u8,
        value,
        0x00,
        0x00,
        0x00,
    ]
}

pub fn append_chunk(profile: &mut Vec<u8>, report: &[u8]) -> std::result::Result<(), &'static str> {
    if report.len() != 8 || report[0] != 0x41 || profile.len() >= PROFILE_SIZE {
        return Err("unexpected EM624 profile report");
    }
    let take = (PROFILE_SIZE - profile.len()).min(7);
    profile.extend_from_slice(&report[1..=take]);
    Ok(())
}

pub fn checksum(slice: &[u8]) -> u8 {
    let sum: u32 = slice.iter().map(|&b| u32::from(b)).sum();
    ((sum ^ 0x5a) & 0xff) as u8
}

pub struct SectorCheck {
    pub name: &'static str,
    pub offset: usize,
    pub expected: u8,
    pub actual: u8,
}

impl SectorCheck {
    pub fn ok(&self) -> bool {
        self.expected == self.actual
    }
}

pub fn verify_checksums(profile: &[u8]) -> std::result::Result<Vec<SectorCheck>, &'static str> {
    if profile.len() != PROFILE_SIZE {
        return Err("profile must be 2048 bytes");
    }
    let sectors = [
        ("sector0", 0x0000, 0x00a3),
        ("sector1", 0x00a4, 0x00bf),
        ("office", 0x00c0, 0x00f0),
        ("gaming", 0x00f1, 0x0121),
        ("footer", 0x03f8, 0x03ff),
    ];
    Ok(sectors
        .into_iter()
        .map(|(name, start, off)| SectorCheck {
            name,
            offset: off,
            expected: checksum(&profile[start..off]),
            actual: profile[off],
        })
        .collect())
}

pub fn simulate_side_buttons(profile: &[u8]) -> std::result::Result<String, &'static str> {
    if profile.len() != PROFILE_SIZE || profile[..4] != MAGIC {
        return Err("invalid EM624 2048-byte profile");
    }
    if verify_checksums(profile)?.iter().any(|sector| !sector.ok()) {
        return Err("invalid EM624 profile checksums");
    }
    let (mode, base) = match profile[0xa4] & 0x0f {
        0 => ("Office", 0xc0),
        1 => ("Gaming", 0xf1),
        _ => return Err("unsupported EM624 profile mode"),
    };
    let mut output = format!("Offline simulation: {mode} table; isolated presses, no hardware I/O");
    for slot in [2, 5] {
        let offset = base + (slot - 1) * 4;
        let binding = &profile[offset..offset + 4];
        let action = match binding {
            [0x01, mask @ (0x01 | 0x02 | 0x04 | 0x08 | 0x10), ..] => format!(
                "mouse press {:02x?}; release {:02x?}",
                [*mask, 0, 0, 0, 0, 0],
                [0u8; 6]
            ),
            [0x02, modifier, usage, _] => format!(
                "keyboard press modifier=0x{modifier:02x} usage=0x{usage:02x}; release modifier=0x00 usage=0x00"
            ),
            [0x10, hi, lo, _] => {
                let addr = u16::from_be_bytes([*hi, *lo]);
                format!("macro trigger @0x{addr:04x}")
            }
            _ => format!("unsupported action 0x{:02x}", binding[0]),
        };
        let _ = write!(
            output,
            "\nslot {slot} @0x{offset:04x} {binding:02x?}: {action}"
        );
    }
    Ok(output)
}

pub fn polling_rate_hz(profile: &[u8]) -> u16 {
    match (profile[0x0004] >> 4) & 0x03 {
        0 => 125,
        1 => 250,
        2 => 500,
        _ => 1000,
    }
}

pub fn dpi_stages(profile: &[u8]) -> [Option<u32>; 6] {
    let nibbles = [
        profile[0x2c] & 0x0f,
        profile[0x2c] >> 4,
        profile[0x2d] & 0x0f,
        profile[0x2d] >> 4,
        profile[0x2e] & 0x0f,
        profile[0x2e] >> 4,
    ];
    nibbles.map(|idx| DPI_STEPS.get(usize::from(idx)).copied())
}

pub fn inspect_summary(profile: &[u8]) -> std::result::Result<String, &'static str> {
    if profile.len() != PROFILE_SIZE || profile[..4] != MAGIC {
        return Err("invalid EM624 2048-byte profile");
    }
    let checks = verify_checksums(profile)?;
    let bad: Vec<_> = checks
        .iter()
        .filter(|c| !c.ok())
        .map(|c| format!("{}@0x{:04x}", c.name, c.offset))
        .collect();
    let mode = if (profile[0x00a4] & 0x0f) == 0 {
        "Office(0x00)"
    } else {
        "Gaming(0x01)"
    };
    let stage_count = profile[0x002b].min(5) + 1;
    let active_stage = (profile[0x00a6] & 0x07).min(stage_count - 1) + 1;
    let fire_hex: String = profile[0x0122..0x012e]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let footer_hex: String = profile[0x03f8..0x0400]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(format!(
        "hz={} ori=0x{:02x} mode={} stages={}/{} dpis={:?} led(a5=0x{:02x},spd3f8=0x{:02x},bri3f9=0x{:02x}) fire[122..12d]={} footer[3f8..3ff]={} bad_chk={:?}",
        polling_rate_hz(profile),
        profile[0x0006],
        mode,
        active_stage,
        stage_count,
        dpi_stages(profile),
        profile[0x00a5],
        profile[0x03f8],
        profile[0x03f9],
        fire_hex,
        footer_hex,
        bad
    ))
}

pub fn diff_profiles(
    left: &[u8],
    right: &[u8],
) -> std::result::Result<Vec<(usize, u8, u8, &'static str)>, &'static str> {
    if left.len() != PROFILE_SIZE || right.len() != PROFILE_SIZE {
        return Err("both profiles must be 2048 bytes");
    }
    Ok((0..PROFILE_SIZE)
        .filter(|&i| left[i] != right[i])
        .map(|i| (i, left[i], right[i], region_label(i)))
        .collect())
}

pub fn region_label(offset: usize) -> &'static str {
    match offset {
        0x0000..=0x0003 => "magic",
        0x0004 => "polling/sensor_04",
        0x0005..=0x0008 => "sensor_fuses",
        0x002b => "dpi_stage_count",
        0x002c..=0x002e => "dpi_nibbles",
        0x0039..=0x0056 => "breathing_palette_rgb",
        0x0057..=0x0068 => "dpi_stage_rgb",
        0x00a3 => "chk_sector0",
        0x00a4..=0x00ae => "mode_led_dpi_ctrl",
        0x00bf => "chk_sector1",
        0x00c0..=0x00ef => "office_buttons",
        0x00f0 => "chk_office",
        0x00f1..=0x0120 => "gaming_buttons",
        0x0121 => "chk_gaming",
        0x0122..=0x012f => "fire_key_params",
        0x0130..=0x01d7 => "fire_key_bytecode",
        0x01f0..=0x03ef => "macro_slot_area",
        0x03f0..=0x03fe => "footer_led",
        0x03ff => "chk_footer",
        0x0400..=0x07ff => "macro_bank_ext",
        _ => "other",
    }
}

pub fn hz_stats(intervals_us: &[u64]) -> Option<(f64, f64, f64, f64)> {
    let mut valid: Vec<u64> = intervals_us.iter().copied().filter(|&dt| dt > 0).collect();
    if valid.is_empty() {
        return None;
    }
    valid.sort_unstable();
    let mean_dt = valid.iter().map(|&dt| dt as f64).sum::<f64>() / valid.len() as f64;
    let p50_dt = valid[valid.len() / 2] as f64;
    let p95_dt = valid[(valid.len() * 95) / 100] as f64;
    let min_dt = valid[0] as f64;
    Some((
        1_000_000.0 / mean_dt,
        1_000_000.0 / p50_dt,
        1_000_000.0 / p95_dt,
        1_000_000.0 / min_dt,
    ))
}

pub fn summarize_regions(diffs: &[(usize, u8, u8, &'static str)]) -> BTreeMap<&'static str, usize> {
    let mut map = BTreeMap::new();
    for &(_, _, _, label) in diffs {
        *map.entry(label).or_insert(0) += 1;
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_exact_windows_hid_identity() {
        assert!(windows_mouse_path(
            r"\\?\HID#VID_1BCF&PID_08B8&MI_00#7&abc#{guid}"
        ));
        assert!(!windows_mouse_path(
            r"\\?\HID#VID_1BCF&PID_08B8&MI_01#7&abc#{guid}"
        ));
        assert!(!windows_mouse_path(
            r"\\?\HID#VID_1BCF&PID_08B80&MI_00#7&abc#{guid}"
        ));
        assert!(!windows_mouse_path(
            r"\\?\HID#VID_1234&PID_1111#VID_1BCF&PID_08B8&MI_00#{guid}"
        ));
    }

    #[test]
    fn decodes_native_signed_motion_without_guessing_layout() {
        assert_eq!(
            motion(&[0x15, 0, 0x80, 0xff, 0x7f, 0xff]),
            Some((0x15, -32768, 32767, -1))
        );
        assert_eq!(motion(&[0, 0, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn decodes_em624_16bit_and_boot_mouse_reports() {
        assert_eq!(
            decode_mouse_hid_report(&[0x09, 0x00, 0x80, 0xff, 0x7f, 0xff]),
            Some((0x09, -32768, 32767, -1))
        );
        assert_eq!(
            decode_mouse_hid_report(&[0x01, 0xfe, 0x03, 0x01]),
            Some((0x01, -2, 3, 1))
        );
        assert_eq!(decode_mouse_hid_report(&[0x01, 0x02]), None);
    }

    #[test]
    fn builds_valid_3b_register_writes_and_rejects_overflow() {
        assert_eq!(
            build_register_write_3b(0x00a4, &[0x01, 0x87, 0x01]).unwrap(),
            [0x40, 0x05, 0x00, 0xa4, 0x01, 0x87, 0x01, 0x03]
        );
        assert!(build_register_write_3b(0x00a4, &[]).is_err());
        assert!(build_register_write_3b(0x00a4, &[1, 2, 3, 4]).is_err());
        assert_eq!(
            build_mcu_ram_write(MCU_RAM_LED_SPEED, 0x02),
            [0x40, 0x01, 0x07, 0xc4, 0x02, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            build_mcu_ram_write(MCU_RAM_LED_COMMIT, 0x30),
            LED_COMMIT_CMD
        );
    }

    #[test]
    fn profile_read_has_exact_header_and_chunk_bounds() {
        assert_eq!(READ_PROFILE, [0x40, 9, 0, 0, 8, 0, 0, 0]);
        let mut result = Vec::new();
        for _ in 0..293 {
            append_chunk(&mut result, &[0x41, 9, 8, 7, 6, 5, 4, 3]).unwrap();
        }
        assert_eq!(result.len(), 2048);
        assert_eq!(&result[2044..], &[9, 8, 7, 6]);
        assert!(append_chunk(&mut result, &[0x41, 9, 8, 7, 6, 5, 4, 3]).is_err());
        assert!(append_chunk(&mut Vec::new(), &[0x42; 8]).is_err());
        assert!(append_chunk(&mut Vec::new(), &[0x41; 7]).is_err());
    }

    #[test]
    fn simulates_both_side_slots_from_the_active_table() {
        let osu = include_bytes!("../../../exampleProfiles/OSU.bin");
        let simulated = simulate_side_buttons(osu).unwrap();
        assert!(simulated.contains("Office"));
        assert!(simulated.contains("slot 2 @0x00c4 [01, 08, 00, 02]: mouse press [08, 00, 00, 00, 00, 00]; release [00, 00, 00, 00, 00, 00]"));
        assert!(simulated
            .contains("slot 5 @0x00d0 [01, 10, 00, 00]: mouse press [10, 00, 00, 00, 00, 00]"));

        let valorant = include_bytes!("../../../exampleProfiles/Valorant+CS2.bin");
        let simulated = simulate_side_buttons(valorant).unwrap();
        assert!(simulated.contains("Gaming"));
        assert!(simulated.contains("slot 2 @0x00f5 [02, 00, 20, 00]: keyboard press modifier=0x00 usage=0x20; release modifier=0x00 usage=0x00"));
        assert!(simulated
            .contains("slot 5 @0x0101 [02, 00, 14, 00]: keyboard press modifier=0x00 usage=0x14"));

        let ln = include_bytes!("../../../exampleProfiles/LN.bin");
        assert!(simulate_side_buttons(ln)
            .unwrap()
            .contains("unsupported action 0x03"));
        let mut invalid = *valorant;
        invalid[0xf5] ^= 1;
        assert!(simulate_side_buttons(&invalid).is_err());
    }

    #[test]
    fn checksums_and_hz_stats_verify_real_ranges() {
        let mut raw = vec![0u8; PROFILE_SIZE];
        raw[..4].copy_from_slice(&MAGIC);
        raw[0x0004] = 0xef;
        raw[0x00a3] = checksum(&raw[0x0000..0x00a3]);
        raw[0x00bf] = checksum(&raw[0x00a4..0x00bf]);
        raw[0x00f0] = checksum(&raw[0x00c0..0x00f0]);
        raw[0x0121] = checksum(&raw[0x00f1..0x0121]);
        raw[0x03ff] = checksum(&raw[0x03f8..0x03ff]);
        assert!(verify_checksums(&raw).unwrap().iter().all(SectorCheck::ok));
        assert_eq!(polling_rate_hz(&raw), 500);
        let (mean, p50, _, max) = hz_stats(&[1000, 1000, 2000]).unwrap();
        assert!((mean - 750.0).abs() < 0.1);
        assert!((p50 - 1000.0).abs() < 0.1);
        assert!((max - 1000.0).abs() < 0.1);
    }
}
