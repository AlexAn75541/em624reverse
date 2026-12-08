use crate::debug_log;
use crate::protocol::{
    build_mcu_ram_write, build_register_write_3b, COMMIT_0E_CMD, LED_COMMIT_CMD,
    MCU_RAM_LED_BRIGHTNESS, MCU_RAM_LED_COMMIT, MCU_RAM_LED_SPEED,
    PROFILE_SIZE as PROTO_PROFILE_SIZE,
};
use anyhow::{bail, Context, Result};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::thread::sleep;
use std::time::Duration;

pub const DEFAULT_VID: u16 = 0x1BCF; // Sunplus Innovation Technology
pub const DEFAULT_PID: u16 = 0x08B8; // EM624 Gaming Mouse

pub const REPORT_ID_CMD: u8 = 0x40;
pub const REPORT_ID_DATA: u8 = 0x41;

pub const CMD_START_WRITE: u8 = 0x07;
pub const CMD_READ: u8 = 0x09;
pub const CMD_APPLY_SETTINGS: u8 = 0x0D;
pub const CMD_COMMIT_WRITE: u8 = 0x0E;

pub const PROFILE_SIZE: usize = PROTO_PROFILE_SIZE;
pub const CHUNK_SIZE: usize = 7;
pub const TOTAL_CHUNKS: usize = 293;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidDeviceSummary {
    pub vid: u16,
    pub pid: u16,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub manufacturer: String,
    pub product: String,
    pub path: String,
    pub is_em624: bool,
}

pub fn list_hid_devices(api: &HidApi) -> Vec<HidDeviceSummary> {
    api.device_list()
        .map(|dev| {
            let vid = dev.vendor_id();
            let pid = dev.product_id();
            HidDeviceSummary {
                vid,
                pid,
                interface_number: dev.interface_number(),
                usage_page: dev.usage_page(),
                usage: dev.usage(),
                manufacturer: dev.manufacturer_string().unwrap_or("Unknown").to_string(),
                product: dev.product_string().unwrap_or("Unknown").to_string(),
                path: dev.path().to_string_lossy().to_string(),
                is_em624: vid == DEFAULT_VID && pid == DEFAULT_PID,
            }
        })
        .collect()
}

pub struct InputDevice {
    pub device: HidDevice,
    pub interface_name: String,
}

pub struct Em624Device {
    device: HidDevice,
    pub vid: u16,
    pub pid: u16,
}

impl Em624Device {
    pub fn open_auto(api: &HidApi) -> Result<Self> {
        let matching = Self::find_candidate(api)?;
        debug_log::log(
            "HID_OPEN",
            &format!(
                "open_auto vid=0x{:04x} pid=0x{:04x} if={} usage={:04x}:{:04x} path={}",
                matching.vendor_id(),
                matching.product_id(),
                matching.interface_number(),
                matching.usage_page(),
                matching.usage(),
                matching.path().to_string_lossy()
            ),
        );
        let device = matching
            .open_device(api)
            .map_err(|e| {
                debug_log::log("HID_ERR", &format!("open_auto open_device failed: {e}"));
                e
            })
            .context("Failed to open HID device handle (check permissions / udev rules)")?;

        Ok(Self {
            device,
            vid: matching.vendor_id(),
            pid: matching.product_id(),
        })
    }

    pub fn open_vid_pid(api: &HidApi, vid: u16, pid: u16) -> Result<Self> {
        let mut target_info: Option<&DeviceInfo> = None;
        for dev in api.device_list() {
            if dev.vendor_id() == vid && dev.product_id() == pid {
                let path = dev.path().to_string_lossy().to_lowercase();
                if dev.usage_page() == 0xff00 || path.contains("&col04") {
                    target_info = Some(dev);
                    break;
                }
                if dev.interface_number() == 1 || path.contains("hidraw1") || target_info.is_none()
                {
                    target_info = Some(dev);
                }
            }
        }

        let info = target_info.context(format!(
            "Device 0x{:04x}:0x{:04x} not found in connected HID devices",
            vid, pid
        ))?;

        debug_log::log(
            "HID_OPEN",
            &format!(
                "open_vid_pid vid=0x{:04x} pid=0x{:04x} if={} usage={:04x}:{:04x} path={}",
                vid,
                pid,
                info.interface_number(),
                info.usage_page(),
                info.usage(),
                info.path().to_string_lossy()
            ),
        );
        let device = info
            .open_device(api)
            .map_err(|e| {
                debug_log::log("HID_ERR", &format!("open_vid_pid open_device failed: {e}"));
                e
            })
            .context("Failed to open HID device")?;
        Ok(Self { device, vid, pid })
    }

    pub fn find_candidate(api: &HidApi) -> Result<&DeviceInfo> {
        let mut fallback: Option<&DeviceInfo> = None;

        for dev in api.device_list() {
            if dev.vendor_id() == DEFAULT_VID && dev.product_id() == DEFAULT_PID {
                let path = dev.path().to_string_lossy().to_lowercase();
                if dev.usage_page() == 0xff00 || path.contains("&col04") {
                    return Ok(dev);
                }
                if dev.interface_number() == 1 || path.contains("hidraw1") || fallback.is_none() {
                    fallback = Some(dev);
                }
            }
        }

        if let Some(dev) = fallback {
            return Ok(dev);
        }

        bail!("No compatible EM624 mouse found with VID 0x1BCF and PID 0x08B8.");
    }

    pub fn send_feature_report(&self, report: &[u8]) -> Result<()> {
        debug_log::trace(
            "HID_TX",
            &format!("len={} [{}]", report.len(), debug_log::hex(report)),
        );
        self.device
            .send_feature_report(report)
            .map_err(|e| {
                debug_log::log(
                    "HID_ERR",
                    &format!(
                        "send_feature_report [{}] failed: {e}",
                        debug_log::hex(report)
                    ),
                );
                e
            })
            .context("Failed to send HID feature report to mouse")?;
        Ok(())
    }

    pub fn get_feature_report(&self, buf: &mut [u8]) -> Result<usize> {
        let req_id = buf.first().copied().unwrap_or(0);
        let len = self
            .device
            .get_feature_report(buf)
            .map_err(|e| {
                debug_log::log(
                    "HID_ERR",
                    &format!("get_feature_report(id=0x{req_id:02X}) failed: {e}"),
                );
                e
            })
            .context("Failed to read HID feature report from mouse")?;
        debug_log::trace(
            "HID_RX",
            &format!(
                "len={} [{}]",
                len,
                debug_log::hex(&buf[..len.min(buf.len())])
            ),
        );
        Ok(len)
    }

    /// Open available input endpoints (MI_00 mouse, MI_01 hotkeys/consumer) for live hardware listening.
    pub fn open_input_endpoints(api: &HidApi) -> Result<Vec<InputDevice>> {
        let mut endpoints = Vec::new();
        for dev in api.device_list() {
            if dev.vendor_id() == DEFAULT_VID && dev.product_id() == DEFAULT_PID {
                let path = dev.path().to_string_lossy().to_string();
                let iface_desc = if dev.interface_number() == 0 {
                    "MI_00 (Mouse Movement & Physical Buttons)".to_string()
                } else if path.contains("&col01") {
                    "MI_01:Col01 (Keyboard Hotkeys & Macros)".to_string()
                } else if path.contains("&col02") {
                    "MI_01:Col02 (Multimedia / Consumer Keys)".to_string()
                } else if path.contains("&col03") {
                    "MI_01:Col03 (System Power / Sleep Keys)".to_string()
                } else if path.contains("&col04") || dev.usage_page() == 0xff00 {
                    "MI_01:Col04 (Vendor Config / Feature Reports)".to_string()
                } else {
                    format!(
                        "Interface {} (Usage Page 0x{:04x})",
                        dev.interface_number(),
                        dev.usage_page()
                    )
                };

                if let Ok(device) = dev.open_device(api) {
                    endpoints.push(InputDevice {
                        device,
                        interface_name: iface_desc,
                    });
                }
            }
        }

        if endpoints.is_empty() {
            bail!("No connected EM624 mouse interfaces could be opened for live input listening.");
        }

        Ok(endpoints)
    }

    /// Write a block of registers (3 bytes per packet) using Opcode 0x40 0x05 (`FUN_005b8304`).
    pub fn write_registers_3b(&self, start_addr: u16, slice: &[u8]) -> Result<()> {
        debug_log::log(
            "HID_REG_W",
            &format!(
                "write_registers_3b start=0x{start_addr:04X} len={} data=[{}]",
                slice.len(),
                debug_log::hex(slice)
            ),
        );
        for (idx, chunk) in slice.chunks(3).enumerate() {
            let addr = start_addr + (idx as u16) * 3;
            let cmd = build_register_write_3b(addr, chunk)?;
            self.send_feature_report(&cmd).with_context(|| {
                format!("Failed to write 3-byte register block at 0x{:04x}", addr)
            })?;
            sleep(Duration::from_millis(12));
        }
        Ok(())
    }

    /// Write a single register byte using Opcode 0x40 0x05 (`FUN_005b7f8c`).
    pub fn write_register_1b(&self, addr: u16, val: u8) -> Result<()> {
        let cmd = build_register_write_3b(addr, &[val])?;
        self.send_feature_report(&cmd)
            .with_context(|| format!("Failed to write single register 0x{:04x}", addr))?;
        sleep(Duration::from_millis(12));
        Ok(())
    }

    /// Trigger MCU scan-matrix reload toggle observed in `em624-stock-apply.pcapng` frames 47..50
    /// and `0x0055b955..0x0055b982`: `0x00A4 <- 0x0F -> <active_mode>`.
    pub fn trigger_mode_reload(&self, mode_byte: u8) -> Result<()> {
        debug_log::log(
            "HID_MODE_RELOAD",
            &format!(
                "trigger_mode_reload 0x00A4 <- 0x0F -> 0x{:02X}",
                mode_byte & 0x0f
            ),
        );
        self.write_register_1b(0x00a4, 0x0f)
            .context("Failed to send 0x00A4=0x0F reload pulse")?;
        sleep(Duration::from_millis(40));
        self.write_register_1b(0x00a4, mode_byte & 0x0f)
            .context("Failed to latch active mode in 0x00A4")?;
        Ok(())
    }

    /// Live mode switch: writes Sector 1 (`0x00A4..0x00BF`) then executes the `0x00A4 <- 0x0F -> <mode>` reload toggle.
    pub fn switch_mode_live(&self, sector1: &[u8]) -> Result<()> {
        if sector1.is_empty() {
            bail!("Sector 1 slice cannot be empty");
        }
        self.write_registers_3b(0x00a4, sector1)
            .context("Failed to write Sector 1 registers")?;
        self.trigger_mode_reload(sector1[0])?;
        Ok(())
    }

    /// Send one `0x40 0x01` MCU RAM command (`FUN_005b7e18`).
    pub fn send_mcu_ram_write(&self, addr: u16, val: u8) -> Result<()> {
        let cmd = build_mcu_ram_write(addr, val);
        self.send_feature_report(&cmd)
            .with_context(|| format!("Failed to send MCU RAM command 0x{addr:04X}=0x{val:02X}"))?;
        sleep(Duration::from_millis(12));
        Ok(())
    }

    /// Send exact live LED MCU RAM commit sequence (`cb_MCULEDNumChange` `0x571718..0x57178c`):
    /// `0x07C4 <- speed`, `0x07C5 <- brightness`, `0x07B4 <- 0x30`.
    pub fn send_led_live_commit(&self, speed_byte: u8, brightness_byte: u8) -> Result<()> {
        debug_log::log(
            "HID_LED_COMMIT",
            &format!(
                "sending 0x07C4=0x{speed_byte:02X}, 0x07C5=0x{brightness_byte:02X}, 0x07B4=0x30"
            ),
        );
        self.send_mcu_ram_write(MCU_RAM_LED_SPEED, speed_byte)?;
        self.send_mcu_ram_write(MCU_RAM_LED_BRIGHTNESS, brightness_byte)?;
        self.send_mcu_ram_write(MCU_RAM_LED_COMMIT, 0x30)?;
        Ok(())
    }

    /// Pulse active DPI stage `0x00A6` away and back (`slider_DPI1MouseUp` `0x5b14f8..0x5b1557`)
    /// so the SPCP6662 optical sensor reloads the updated DPI value immediately.
    pub fn pulse_dpi_reload(&self, num_stages: u8, active_stage: u8) -> Result<()> {
        let count = num_stages.clamp(1, 6);
        let cur = active_stage.min(count - 1);
        if count <= 1 {
            return self.write_register_1b(0x00a6, cur);
        }
        let alt = if cur > 0 { cur - 1 } else { 1 };
        debug_log::log(
            "HID_DPI_RELOAD",
            &format!("pulse_dpi_reload 0x00A6: 0x{cur:02X} -> 0x{alt:02X} -> 0x{cur:02X}"),
        );
        self.write_register_1b(0x00a6, alt)?;
        sleep(Duration::from_millis(25));
        self.write_register_1b(0x00a6, cur)?;
        Ok(())
    }

    /// Send exact LED footer commit command (`0x00572490` via `0x005b7e18`):
    /// `[0x40, 0x01, 0x07, 0xB4, 0x30, 0x00, 0x00, 0x00]`.
    pub fn send_led_commit(&self) -> Result<()> {
        debug_log::log("HID_LED_COMMIT", "sending 40 01 07 B4 30 00 00 00");
        self.send_feature_report(&LED_COMMIT_CMD)
            .context("Failed to send LED commit command (0x40 0x01 0x07 0xB4 0x30)")?;
        sleep(Duration::from_millis(12));
        Ok(())
    }

    /// Send stock post-stream commit report (`0x0055c784`): `[0x40, 0x0E, 0, 0, 0, 0, 0, 0]`.
    pub fn send_commit_0e(&self) -> Result<()> {
        debug_log::log("HID_COMMIT_0E", "sending 40 0E 00 00 00 00 00 00");
        self.send_feature_report(&COMMIT_0E_CMD)
            .context("Failed to send 0x40 0x0E commit report")?;
        sleep(Duration::from_millis(12));
        Ok(())
    }

    /// Write a variable-length memory region using Opcode 0x40 0x07 + 7-byte 0x41 chunks (`FUN_005b888c`).
    pub fn write_chunked_region(&self, start_addr: u16, slice: &[u8]) -> Result<()> {
        let len = slice.len() as u16;
        debug_log::log(
            "HID_CHUNK_W",
            &format!("write_chunked_region addr=0x{start_addr:04X} len={len}"),
        );
        let start_cmd = [
            REPORT_ID_CMD,
            CMD_START_WRITE, // 0x07
            ((start_addr >> 8) & 0xff) as u8,
            (start_addr & 0xff) as u8,
            ((len >> 8) & 0xff) as u8,
            (len & 0xff) as u8,
            0x00,
            0x00,
        ];
        self.send_feature_report(&start_cmd).with_context(|| {
            format!(
                "Failed to start chunked write at 0x{:04x} (len {})",
                start_addr, len
            )
        })?;
        sleep(Duration::from_millis(12));

        for (chunk_idx, chunk) in slice.chunks(CHUNK_SIZE).enumerate() {
            let mut report = [0xffu8; 8];
            report[0] = REPORT_ID_DATA; // 0x41
            report[1..1 + chunk.len()].copy_from_slice(chunk);
            self.send_feature_report(&report).with_context(|| {
                format!(
                    "Failed on chunk {} of region 0x{:04x}",
                    chunk_idx + 1,
                    start_addr
                )
            })?;
            sleep(Duration::from_millis(8));
        }
        Ok(())
    }

    /// Flash an entire 2048-byte configuration profile to mouse memory with progress callback.
    pub fn write_profile_with_progress<F>(&self, data: &[u8], mut on_progress: F) -> Result<()>
    where
        F: FnMut(f32, &str),
    {
        if data.len() != PROFILE_SIZE {
            bail!(
                "Invalid profile size: expected {} bytes, got {}",
                PROFILE_SIZE,
                data.len()
            );
        }
        debug_log::log(
            "HID_FLASH",
            &format!(
                "write_profile_with_progress start: 0x0004=0x{:02X} 0x0006=0x{:02X} 0x00A4=0x{:02X} 0x00A5=0x{:02X} 0x00A6=0x{:02X} 0x00A7=0x{:02X} chks=[{:02X},{:02X},{:02X},{:02X},{:02X}]",
                data[0x0004],
                data[0x0006],
                data[0x00a4],
                data[0x00a5],
                data[0x00a6],
                data[0x00a7],
                data[0x00a3],
                data[0x00bf],
                data[0x00f0],
                data[0x0121],
                data[0x03ff],
            ),
        );

        // 1. Write Sector 0 (0x0000..0x00A3, 164 bytes) via 0x40 0x05
        let s0_chunks: Vec<&[u8]> = data[0x0000..0x00a4].chunks(3).collect();
        for (idx, chunk) in s0_chunks.iter().enumerate() {
            let addr = (idx as u16) * 3;
            let cmd = build_register_write_3b(addr, chunk)?;
            self.send_feature_report(&cmd).with_context(|| {
                format!("Failed to write Sector 0 register block at 0x{:04x}", addr)
            })?;
            sleep(Duration::from_millis(12));
            if idx % 5 == 0 {
                let frac = (idx as f32 / s0_chunks.len() as f32) * 0.35;
                on_progress(frac, "Flashing Sector 0 (DPI, Polling, RGB)...");
            }
        }

        // 2. Write Sector 1 (0x00A4..0x00BF, 28 bytes) via 0x40 0x05
        on_progress(0.36, "Flashing Sector 1 (Mode & LED Control)...");
        self.write_registers_3b(0x00a4, &data[0x00a4..0x00c0])
            .context("Failed to write Sector 1 (0x00A4..0x00BF) via 0x40 0x05")?;

        // 3. Write Office + Gaming 12-button tables (0x00C0..0x0121, 98 bytes, matching pcap frame 7)
        on_progress(0.48, "Flashing Office & Gaming Button Tables...");
        self.write_chunked_region(0x00c0, &data[0x00c0..0x0122])
            .context("Failed to write Button Tables (0x00C0..0x0121)")?;

        // 4. Write Fire Key parameters (0x0122..0x012D, 12 bytes) & Fire Key bytecode (0x0130..0x01D7, 168 bytes)
        on_progress(0.60, "Flashing Fire Key & Auxiliary Tables...");
        self.write_chunked_region(0x0122, &data[0x0122..0x012e])
            .context("Failed to write Fire Key params (0x0122..0x012D)")?;
        self.write_chunked_region(0x0130, &data[0x0130..0x01d8])
            .context("Failed to write Fire Key bytecode (0x0130..0x01D7)")?;

        // 5. Write Macro region (0x01D8..0x03EF) & LED Footer (0x03F0..0x03FF, 16 bytes)
        on_progress(0.72, "Flashing Hardware Macro Slots & LED Footer...");
        self.write_chunked_region(0x01d8, &data[0x01d8..0x03f0])
            .context("Failed to write region 0x01D8..0x03EF")?;
        self.write_chunked_region(0x03f0, &data[0x03f0..0x0400])
            .context("Failed to write LED Footer (0x03F0..0x03FF)")?;

        // 6. Write Extended Macro Bank (0x0400..0x07FF)
        on_progress(0.84, "Flashing Extended Macro Bank...");
        self.write_chunked_region(0x0400, &data[0x0400..0x0800])
            .context("Failed to write macro region 0x0400..0x07FF")?;

        // 7. Commit live LED speed/brightness/mode, reload DPI stage, and reload scan matrix
        on_progress(0.95, "Committing LED, DPI, & Reloading Scan Matrix...");
        self.send_led_live_commit(data[0x03f8], data[0x03f9])?;
        self.pulse_dpi_reload(data[0x002b].min(5) + 1, data[0x00a6] & 0x07)?;
        self.trigger_mode_reload(data[0x00a4])?;

        sleep(Duration::from_millis(50));
        on_progress(1.0, "Flash Complete.");
        debug_log::log("HID_FLASH", "write_profile_with_progress completed");
        Ok(())
    }

    pub fn write_profile(&self, data: &[u8]) -> Result<()> {
        self.write_profile_with_progress(data, |_, _| {})
    }

    /// Fast live LED lighting sync (`cb_MCULEDNumChange` `0x571424..0x57178c`).
    pub fn sync_led_lighting(&self, data: &[u8]) -> Result<()> {
        if data.len() != PROFILE_SIZE {
            bail!(
                "Invalid profile size: expected {} bytes, got {}",
                PROFILE_SIZE,
                data.len()
            );
        }
        debug_log::log(
            "HID_LED_SYNC",
            &format!(
                "sync_led_lighting 0x00A5=0x{:02X} 0x03F8=0x{:02X} 0x03F9=0x{:02X} footer=[{}]",
                data[0x00a5],
                data[0x03f8],
                data[0x03f9],
                debug_log::hex(&data[0x03f8..0x0400]),
            ),
        );

        // 1. Write DPI stage 1..6 RGB colors (0x0057..0x0068, 18 bytes)
        self.write_registers_3b(0x0057, &data[0x0057..0x0069])
            .context("Failed to write DPI stage RGB colors (0x0057..0x0068)")?;

        // 2. Write Sector 0 Checksum at 0x00A3
        self.write_registers_3b(0x00a3, &data[0x00a3..0x00a4])
            .context("Failed to write Sector 0 checksum (0x00A3)")?;

        // 3. Write Sector 1 (0x00A4..0x00BF)
        self.write_registers_3b(0x00a4, &data[0x00a4..0x00c0])
            .context("Failed to write Sector 1 LED registers (0x00A4..0x00BF)")?;

        // 4. Write 16-byte LED Footer (0x03F0..0x03FF) & exact live MCU RAM commits
        self.write_chunked_region(0x03f0, &data[0x03f0..0x0400])
            .context("Failed to write LED footer 0x03F0..0x03FF")?;
        self.send_led_live_commit(data[0x03f8], data[0x03f9])?;

        Ok(())
    }

    /// Live keybind (+ optional macro bank) write matching `FUN_0055b9a0`.
    pub fn sync_keybinds_live(&self, data: &[u8], include_macros: bool) -> Result<()> {
        if data.len() != PROFILE_SIZE {
            bail!(
                "Invalid profile size: expected {} bytes, got {}",
                PROFILE_SIZE,
                data.len()
            );
        }
        debug_log::log(
            "HID_KEYBIND_SYNC",
            &format!(
                "sync_keybinds_live include_macros={include_macros} mode=0x{:02X} off_chk=0x{:02X} gam_chk=0x{:02X}",
                data[0x00a4], data[0x00f0], data[0x0121]
            ),
        );
        if include_macros {
            self.write_chunked_region(0x01f0, &data[0x01f0..0x03f0])
                .context("Failed to write macro region (0x01F0..0x03EF)")?;
        }
        self.write_chunked_region(0x00c0, &data[0x00c0..0x0122])
            .context("Failed to write button tables (0x00C0..0x0121)")?;
        self.write_registers_3b(0x00a4, &data[0x00a4..0x00c0])
            .context("Failed to write Sector 1 mode/checksum registers (0x00A4..0x00BF)")?;
        self.trigger_mode_reload(data[0x00a4])?;
        Ok(())
    }

    /// Live DPI stage config, levels, colors, and sensor reload (`slider_DPI1MouseUp` `0x5b14f8`).
    pub fn sync_dpi_live(&self, data: &[u8]) -> Result<()> {
        if data.len() != PROFILE_SIZE {
            bail!(
                "Invalid profile size: expected {} bytes, got {}",
                PROFILE_SIZE,
                data.len()
            );
        }
        debug_log::log(
            "HID_DPI_SYNC",
            &format!(
                "sync_dpi_live 0x002B=0x{:02X} 0x00A6=0x{:02X}",
                data[0x002b], data[0x00a6]
            ),
        );
        self.write_registers_3b(0x002b, &data[0x002b..0x002f])
            .context("Failed to write DPI stage count and nibbles (0x002B..0x002E)")?;
        self.write_registers_3b(0x0057, &data[0x0057..0x0069])
            .context("Failed to write DPI stage RGB colors (0x0057..0x0068)")?;
        self.write_registers_3b(0x00a3, &data[0x00a3..0x00a4])
            .context("Failed to write Sector 0 checksum (0x00A3)")?;
        self.write_registers_3b(0x00a4, &data[0x00a4..0x00c0])
            .context("Failed to write Sector 1 registers (0x00A4..0x00BF)")?;
        self.pulse_dpi_reload(data[0x002b].min(5) + 1, data[0x00a6] & 0x07)?;
        Ok(())
    }

    /// Read active 2048-byte configuration profile with progress callback.
    pub fn read_profile_with_progress<F>(&self, mut on_progress: F) -> Result<Vec<u8>>
    where
        F: FnMut(f32, &str),
    {
        debug_log::log(
            "HID_READ",
            "read_profile_with_progress start (0x40 0x09 2048B)",
        );
        on_progress(0.02, "Requesting EEPROM read (0x40 0x09)...");
        let read_cmd = [REPORT_ID_CMD, CMD_READ, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00];
        self.send_feature_report(&read_cmd)
            .context("Failed to send Read command (0x40, 0x09)")?;
        sleep(Duration::from_millis(15));

        let mut profile_data = Vec::with_capacity(PROFILE_SIZE);
        for chunk_idx in 0..TOTAL_CHUNKS {
            let mut buf = [0u8; 8];
            buf[0] = REPORT_ID_DATA;
            let len = self.get_feature_report(&mut buf).with_context(|| {
                format!("Failed on reading chunk {}/{}", chunk_idx + 1, TOTAL_CHUNKS)
            })?;
            if len > 1 {
                profile_data.extend_from_slice(&buf[1..len.min(8)]);
            }
            sleep(Duration::from_millis(4));
            if chunk_idx % 15 == 0 || chunk_idx + 1 == TOTAL_CHUNKS {
                let frac = (chunk_idx + 1) as f32 / TOTAL_CHUNKS as f32;
                on_progress(frac, "Reading mouse EEPROM profile...");
            }
        }

        profile_data.truncate(PROFILE_SIZE);
        if profile_data.len() != PROFILE_SIZE {
            bail!(
                "Incomplete profile read: got {} bytes, expected {}",
                profile_data.len(),
                PROFILE_SIZE
            );
        }

        on_progress(1.0, "Read Complete.");
        debug_log::log(
            "HID_READ",
            &format!(
                "read_profile_with_progress done len={} magic=[{}]",
                profile_data.len(),
                debug_log::hex(&profile_data[..4])
            ),
        );
        Ok(profile_data)
    }

    /// Read an arbitrary slice of registers/EEPROM using Opcode 0x40 0x09 (`FUN_005b8b04`).
    pub fn read_registers(&self, offset: u16, len: u16) -> Result<Vec<u8>> {
        if len == 0 {
            return Ok(Vec::new());
        }
        debug_log::log(
            "HID_REG_R",
            &format!("read_registers offset=0x{offset:04X} len={len}"),
        );
        let read_cmd = [
            REPORT_ID_CMD,
            CMD_READ,
            ((offset >> 8) & 0xff) as u8,
            (offset & 0xff) as u8,
            ((len >> 8) & 0xff) as u8,
            (len & 0xff) as u8,
            0x00,
            0x00,
        ];
        self.send_feature_report(&read_cmd).with_context(|| {
            format!(
                "Failed to send Read command (0x40 0x09) for offset 0x{:04X} len {}",
                offset, len
            )
        })?;
        sleep(Duration::from_millis(15));

        let num_chunks = (len as usize).div_ceil(CHUNK_SIZE);
        let mut result = Vec::with_capacity(num_chunks * CHUNK_SIZE);
        for chunk_idx in 0..num_chunks {
            let mut buf = [0u8; 8];
            buf[0] = REPORT_ID_DATA;
            let read_len = self.get_feature_report(&mut buf).with_context(|| {
                format!(
                    "Failed reading chunk {}/{} at offset 0x{:04X}",
                    chunk_idx + 1,
                    num_chunks,
                    offset
                )
            })?;
            if read_len > 1 {
                result.extend_from_slice(&buf[1..read_len.min(8)]);
            }
            sleep(Duration::from_millis(4));
        }

        result.truncate(len as usize);
        Ok(result)
    }

    /// Read active 2048-byte configuration profile directly from mouse flash memory.
    pub fn read_profile(&self) -> Result<Vec<u8>> {
        self.read_profile_with_progress(|_, _| {})
    }

    /// Query the 3-byte hardware chip ID via `0x40 0x0D` followed immediately by `GetFeature(0x41)`.
    pub fn read_chip_id(&self) -> Result<[u8; 8]> {
        debug_log::log("HID_CHIP_ID", "querying chip ID (0x40 0x0D)");
        let mut cmd = [0u8; 8];
        cmd[0] = REPORT_ID_CMD;
        cmd[1] = CMD_APPLY_SETTINGS; // 0x0D
        self.send_feature_report(&cmd)
            .context("Failed to send Chip ID query (0x40, 0x0D)")?;
        sleep(Duration::from_millis(15));
        let mut resp = [0u8; 8];
        resp[0] = REPORT_ID_DATA;
        self.get_feature_report(&mut resp)
            .context("Failed to drain Chip ID response (0x41)")?;
        sleep(Duration::from_millis(15));
        debug_log::log(
            "HID_CHIP_ID",
            &format!("response=[{}]", debug_log::hex(&resp)),
        );
        Ok(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::decode_mouse_hid_report;

    #[test]
    fn decodes_em624_reports_and_led_commit() {
        assert_eq!(
            decode_mouse_hid_report(&[0x09, 0x00, 0x80, 0xff, 0x7f, 0xff]),
            Some((0x09, -32768, 32767, -1))
        );
        assert_eq!(
            LED_COMMIT_CMD,
            [0x40, 0x01, 0x07, 0xb4, 0x30, 0x00, 0x00, 0x00]
        );
    }
}
