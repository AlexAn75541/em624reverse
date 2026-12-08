mod diag;
#[cfg(windows)]
mod raw_windows;
mod telemetry;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use diag::DiagCommands;
use em624_driver::client::DriverClient;
use em624_driver::debug_log;
use em624_driver::macro_engine::{
    bind_macro_to_slot, pack_macros_to_profile, unpack_macros_from_profile, MacroAction, MacroBank,
    MacroCycleMode, MacroEntry, MouseButton,
};
use em624_driver::platform;
use em624_driver::profile::{MouseProfile, RgbColor, OFFICIAL_DPI_STEPS};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "em624-cli")]
#[command(about = "Full CLI configurator, hardware probe, and embedded diagnostics suite for E-DRA EM624", long_about = None)]
struct Cli {
    /// Bypass em624-driver local IPC and talk directly to USB HID
    #[arg(long, global = true)]
    direct: bool,
    /// Custom em624-driver IPC socket (Unix) or Named Pipe (Windows)
    #[arg(long, global = true)]
    socket: Option<PathBuf>,
    /// Override target USB Vendor ID (hex or decimal, e.g. 0x1bcf)
    #[arg(long, global = true, value_parser = parse_u16_any)]
    vid: Option<u16>,
    /// Override target USB Product ID (hex or decimal, e.g. 0x08b8)
    #[arg(long, global = true, value_parser = parse_u16_any)]
    pid: Option<u16>,
    /// Enable verbose debug logging to em624/.logs/debug.log and stderr
    #[arg(short, long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Query em624-driver daemon and attached mouse status
    DriverStatus,
    /// List all connected USB HID devices (highlights 1BCF:08B8)
    List,
    /// Inspect and decode a 2048-byte .bin or .em624 profile file
    InspectProfile {
        /// Path to the profile file
        path: PathBuf,
    },
    /// Flash a 2048-byte configuration profile (.em624 or .bin) to the mouse
    ApplyProfile {
        /// Path to the .em624 or .bin profile file
        path: PathBuf,
        /// Button mapping mode: 'keep' (default), 'standard', or 'daily'
        #[arg(long, default_value = "keep")]
        buttons: String,
    },
    /// Read the active 2048-byte configuration profile directly from mouse flash memory
    ReadProfile {
        /// Destination file to save the dumped profile
        dest: PathBuf,
    },
    /// Live probe of the connected mouse hardware state over USB
    Probe,
    /// Convert and fix a profile .bin file for full compatibility (never overwrites exampleProfiles/*.bin)
    #[command(alias = "fix-profile")]
    ConvertProfile {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short, long, default_value = "standard")]
        buttons: String,
    },
    /// Convert and fix all .bin profiles in a directory to .em624
    #[command(alias = "repair-profiles")]
    ConvertAll {
        #[arg(default_value = "exampleProfiles")]
        dir: PathBuf,
        #[arg(short, long, default_value = "standard")]
        buttons: String,
    },
    /// Emergency hardware sensor orientation repair (enforces 0x0006 = 0x7F / 180 deg)
    #[command(alias = "fix-axes")]
    FixOrientation,
    /// Export a profile (.em624 or .bin) to a 2048-byte stock-compatible .bin file
    #[command(alias = "export-bin")]
    Export {
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Switch active hardware mode (gaming | office) on a profile file and/or live mouse
    SetMode {
        /// Target mode: 'gaming' or 'office'
        mode: String,
        #[arg(long)]
        profile: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        live: bool,
    },
    /// Set USB polling rate (125 | 250 | 500 | 1000 Hz) on a profile and/or live mouse
    SetPolling {
        /// Report rate in Hz: 125, 250, 500, or 1000
        rate_hz: u16,
        #[arg(long)]
        profile: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        live: bool,
    },
    /// Configure DPI stage level (0..=14), RGB color (#RRGGBB or R,G,B), and active stage count
    SetDpi {
        /// Stage index (1..=6)
        #[arg(long)]
        stage: Option<u8>,
        /// Calibrated step index (0..=14 -> 200..12000 DPI)
        #[arg(long)]
        level: Option<u8>,
        /// Stage RGB color ('#RRGGBB' or 'R,G,B')
        #[arg(long)]
        color: Option<String>,
        /// Total active DPI stages (1..=6)
        #[arg(long)]
        active_stages: Option<u8>,
        /// Currently selected active DPI stage (1..=6)
        #[arg(long)]
        current_stage: Option<u8>,
        #[arg(long)]
        profile: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        live: bool,
    },
    /// Configure RGB LED illumination mode, speed (1..=8), and brightness (full | half)
    SetLed {
        /// Mode: 0..=6 or breathing|multicolor|rainbow|flow|waltz|seasons|off
        #[arg(long)]
        mode: Option<String>,
        /// Speed step 1..=8
        #[arg(long)]
        speed: Option<u8>,
        /// Brightness: 'full' or 'half'
        #[arg(long)]
        brightness: Option<String>,
        #[arg(long)]
        profile: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        live: bool,
    },
    /// Configure hardware Fire Key parameters (Modes 1..=3 at EEPROM 0x0124..0x012C)
    SetFire {
        /// Fire Key mode slot (1..=3)
        #[arg(long, default_value_t = 1)]
        mode: u8,
        /// Repeat shot count (1..=255)
        #[arg(long)]
        repeat: u8,
        /// Interval between shots in ms (1..=65535)
        #[arg(long)]
        interval: u16,
        #[arg(long)]
        profile: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        live: bool,
    },
    /// Rebind physical button slot (1..=12) on Gaming, Office, or both tables
    Rebind {
        /// Button slot (1..=12; physical switches: 1=Left[1], 4=Right[2], 7=Mid[3], 5=Fwd[4], 2=Back[5], 6=DPI+[6], 9=DPI-[7])
        #[arg(long)]
        slot: u8,
        /// Action spec (e.g. 'left', 'right', 'middle', 'forward', 'back', 'fire', 'dpi-loop', 'key:ctrl+shift+s', 'media:vol+', 'macro:0x01f0', 'raw:01,01,00,00', 'none')
        #[arg(long)]
        action: String,
        /// Target button table: both | gaming | office
        #[arg(long, default_value = "both")]
        mode: String,
        #[arg(long)]
        profile: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        live: bool,
    },
    /// Manage macro banks (.bin 27,200B) and pack/unpack hardware macros in profiles
    Macro {
        #[command(subcommand)]
        action: MacroCommands,
    },
    /// Read or update OS-level pointer speed, acceleration, double-click, and wheel scroll lines
    OsMouse {
        #[command(subcommand)]
        action: OsMouseCommands,
    },
    /// Soft-unplug & replug EM624 USB device (Linux usbfs / Windows PnP)
    #[command(alias = "replug-usb")]
    ResetUsb,
    /// Deep system check + raw HID & converted hardware telemetry report (Hz, jitter, chatter, clicks)
    Telemetry {
        /// Capture window in seconds (1..=600)
        #[arg(short, long, default_value_t = 10)]
        seconds: u64,
        /// Run deep system & EEPROM check only (no live packet capture)
        #[arg(long)]
        no_capture: bool,
        /// Max raw packet lines to print to stdout
        #[arg(long, default_value_t = 30)]
        raw_limit: usize,
        /// Export full raw + converted telemetry report (.json or .csv)
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Emit final report JSON to stdout
        #[arg(long)]
        json: bool,
    },
    /// Listen in real time to mouse hardware events and probed packets
    #[command(alias = "sniff")]
    Listen {
        #[arg(short, long)]
        timeout: Option<u64>,
    },
    /// Stream live debug logs from the configurator/driver log file
    LogViewer {
        #[arg(short, long)]
        log_file: Option<PathBuf>,
    },
    /// Embedded EM624 diagnostics & verification suite (replaces standalone em624-diag)
    Diag {
        #[command(subcommand)]
        command: DiagCommands,
    },
}

#[derive(Subcommand)]
enum MacroCommands {
    /// List macros stored in a 27,200-byte macro bank file
    List { bank: PathBuf },
    /// Create or append a simple macro entry (steps like 'kd:space,d:30,ku:space' or 'md:left,d:25,mu:left')
    Add {
        bank: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long)]
        steps: String,
        #[arg(long, default_value = "once")]
        cycle: String,
    },
    /// Remove a macro by 0-based index from a macro bank file
    Remove { bank: PathBuf, index: usize },
    /// Pack macros from a macro bank into a profile's 0x01F0..0x03EF EEPROM region (and optionally bind a macro to a button slot)
    Pack {
        bank: PathBuf,
        profile: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Optional macro index (0-based) to bind to --slot
        #[arg(long)]
        bind_macro: Option<usize>,
        /// Optional button slot (1..=12) to bind --bind-macro to
        #[arg(long)]
        slot: Option<u8>,
    },
    /// Unpack embedded hardware macros from a 2048-byte profile
    Unpack { profile: PathBuf },
}

#[derive(Subcommand)]
enum OsMouseCommands {
    /// Print current OS mouse settings
    Get,
    /// Apply OS mouse settings
    Set {
        #[arg(long)]
        speed: Option<u32>,
        #[arg(long)]
        precision: Option<bool>,
        #[arg(long)]
        double_click_ms: Option<u32>,
        #[arg(long)]
        scroll_lines: Option<u32>,
        #[arg(long)]
        scroll_one_screen: Option<bool>,
    },
}

fn parse_u16_any(s: &str) -> std::result::Result<u16, String> {
    let trimmed = s.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16).map_err(|e| e.to_string())
    } else {
        trimmed.parse::<u16>().map_err(|e| e.to_string())
    }
}

fn load_or_read_profile(
    profile_path: Option<&Path>,
    client: &DriverClient,
    vid: Option<u16>,
    pid: Option<u16>,
) -> Result<(MouseProfile, bool)> {
    if let Some(p) = profile_path {
        Ok((MouseProfile::load_file(p)?, false))
    } else {
        let (_, bytes) = client.read_profile(vid, pid)?;
        Ok((MouseProfile::from_bytes(&bytes)?, true))
    }
}

fn persist_or_flash(
    profile: &MouseProfile,
    profile_path: Option<&Path>,
    output_path: Option<&Path>,
    live: bool,
    read_from_device: bool,
    client: &DriverClient,
    vid_pid: (Option<u16>, Option<u16>),
) -> Result<()> {
    if let Some(out) = output_path.or(profile_path) {
        profile.save_file(out)?;
        println!("Saved updated profile to: {}", out.display());
    }
    if live || (read_from_device && output_path.is_none() && profile_path.is_none()) {
        let transport = client.write_profile(profile.raw.clone(), vid_pid.0, vid_pid.1)?;
        println!("Flashed updated profile to mouse via {transport}.");
    }
    Ok(())
}

pub fn parse_rgb_color(spec: &str) -> Result<RgbColor> {
    let trimmed = spec.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() != 6 {
            bail!("Hex color must be #RRGGBB");
        }
        let r = u8::from_str_radix(&hex[0..2], 16)?;
        let g = u8::from_str_radix(&hex[2..4], 16)?;
        let b = u8::from_str_radix(&hex[4..6], 16)?;
        return Ok(RgbColor { r, g, b });
    }
    let parts: Vec<&str> = trimmed.split(',').collect();
    if parts.len() != 3 {
        bail!("Color must be '#RRGGBB' or 'R,G,B'");
    }
    Ok(RgbColor {
        r: parts[0].trim().parse()?,
        g: parts[1].trim().parse()?,
        b: parts[2].trim().parse()?,
    })
}

pub fn parse_led_mode(spec: &str) -> Result<u8> {
    let s = spec.trim().to_ascii_lowercase();
    match s.as_str() {
        "0" | "breathing" | "cpi" | "cpi-breathing" => Ok(0),
        "1" | "multicolor" | "colorful" => Ok(1),
        "2" | "rainbow" | "steady" => Ok(2),
        "3" | "flow" | "floe" => Ok(3),
        "4" | "waltz" => Ok(4),
        "5" | "seasons" | "4-seasons" | "four-seasons" => Ok(5),
        "6" | "off" => Ok(6),
        _ => bail!("Unknown LED mode '{spec}'. Expected 0..=6 or breathing|multicolor|rainbow|flow|waltz|seasons|off"),
    }
}

pub fn parse_hid_key_spec(name: &str) -> Result<u8> {
    let upper = name.trim().to_ascii_uppercase();
    if let Some(hex) = upper.strip_prefix("0X") {
        return Ok(u8::from_str_radix(hex, 16)?);
    }
    if upper.len() == 1 {
        let b = upper.as_bytes()[0];
        if b.is_ascii_uppercase() {
            return Ok(0x04 + (b - b'A'));
        }
        if b.is_ascii_digit() {
            return Ok(if b == b'0' { 0x27 } else { 0x1e + (b - b'1') });
        }
    }
    let code = match upper.as_str() {
        "ENTER" | "RETURN" => 0x28,
        "ESC" | "ESCAPE" => 0x29,
        "BACKSPACE" | "BKSP" => 0x2a,
        "TAB" => 0x2b,
        "SPACE" | "SPACEBAR" => 0x2c,
        "MINUS" | "-" => 0x2d,
        "EQUALS" | "=" => 0x2e,
        "CAPSLOCK" => 0x39,
        "F1" => 0x3a,
        "F2" => 0x3b,
        "F3" => 0x3c,
        "F4" => 0x3d,
        "F5" => 0x3e,
        "F6" => 0x3f,
        "F7" => 0x40,
        "F8" => 0x41,
        "F9" => 0x42,
        "F10" => 0x43,
        "F11" => 0x44,
        "F12" => 0x45,
        "PRINTSCREEN" => 0x46,
        "INSERT" => 0x49,
        "HOME" => 0x4a,
        "PAGEUP" | "PGUP" => 0x4b,
        "DELETE" | "DEL" => 0x4c,
        "END" => 0x4d,
        "PAGEDOWN" | "PGDN" => 0x4e,
        "RIGHT" => 0x4f,
        "LEFT" => 0x50,
        "DOWN" => 0x51,
        "UP" => 0x52,
        "NUMPAD1" | "NUM1" => 0x59,
        "NUMPAD2" | "NUM2" => 0x5a,
        "NUMPAD3" | "NUM3" => 0x5b,
        "NUMPAD4" | "NUM4" => 0x5c,
        "NUMPAD5" | "NUM5" => 0x5d,
        "NUMPAD6" | "NUM6" => 0x5e,
        "NUMPAD7" | "NUM7" => 0x5f,
        "NUMPAD8" | "NUM8" => 0x60,
        "NUMPAD9" | "NUM9" => 0x61,
        "NUMPAD0" | "NUM0" => 0x62,
        _ => bail!("Unknown key '{name}'"),
    };
    Ok(code)
}

pub fn parse_rebind_action(spec: &str) -> Result<[u8; 4]> {
    let trimmed = spec.trim();
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "left" => return Ok([0x01, 0x01, 0x00, 0x00]),
        "right" => return Ok([0x01, 0x02, 0x00, 0x00]),
        "middle" => return Ok([0x01, 0x04, 0x00, 0x00]),
        "forward" => return Ok([0x01, 0x10, 0x00, 0x00]),
        "back" | "backward" => return Ok([0x01, 0x08, 0x00, 0x00]),
        "scroll-up" => return Ok([0x01, 0x00, 0x01, 0x00]),
        "scroll-down" => return Ok([0x01, 0x00, 0xff, 0x00]),
        "double-click" => return Ok([0x06, 0x01, 0x02, 0x1e]),
        "fire" => return Ok([0x06, 0x92, 0x00, 0x1e]),
        "dpi-loop" => return Ok([0x09, 0x00, 0x00, 0x00]),
        "dpi-plus" => return Ok([0x09, 0x01, 0x00, 0x00]),
        "dpi-minus" => return Ok([0x09, 0x02, 0x00, 0x00]),
        "office-mode" => return Ok([0x07, 0x80, 0x00, 0x00]),
        "gaming-mode" => return Ok([0x07, 0x81, 0x00, 0x00]),
        "mode-cycle" => return Ok([0x07, 0x00, 0x00, 0x00]),
        "led-toggle" | "led-off" => return Ok([0x08, 0x00, 0x00, 0x00]),
        "led-mode" => return Ok([0x0e, 0x00, 0x00, 0x00]),
        "none" | "disable" => return Ok([0x00, 0x00, 0x00, 0x00]),
        _ => {}
    }
    if let Some(rest) = lower.strip_prefix("key:") {
        let mut mods = 0u8;
        let parts: Vec<&str> = rest.split('+').collect();
        if parts.is_empty() {
            bail!("Empty key specification");
        }
        for m in &parts[..parts.len() - 1] {
            match *m {
                "ctrl" | "control" => mods |= 0x01,
                "shift" => mods |= 0x02,
                "alt" => mods |= 0x04,
                "win" | "super" | "meta" => mods |= 0x08,
                other => bail!("Unknown modifier '{other}'"),
            }
        }
        let hid = parse_hid_key_spec(parts[parts.len() - 1])?;
        return Ok([0x02, mods, hid, 0x00]);
    }
    if let Some(rest) = lower.strip_prefix("media:") {
        return match rest {
            "play" | "pause" | "play-pause" => Ok([0x03, 0x00, 0xcd, 0x00]),
            "next" => Ok([0x03, 0x00, 0xb5, 0x00]),
            "prev" => Ok([0x03, 0x00, 0xb6, 0x00]),
            "stop" => Ok([0x03, 0x00, 0xb7, 0x00]),
            "vol+" => Ok([0x03, 0x00, 0xe9, 0x00]),
            "vol-" => Ok([0x03, 0x00, 0xea, 0x00]),
            "mute" => Ok([0x03, 0x00, 0xe2, 0x00]),
            "player" => Ok([0x03, 0x01, 0x83, 0x00]),
            "mail" => Ok([0x03, 0x01, 0x8a, 0x00]),
            "calc" | "calculator" => Ok([0x03, 0x01, 0x92, 0x00]),
            "computer" => Ok([0x03, 0x01, 0x94, 0x00]),
            "home" => Ok([0x03, 0x02, 0x23, 0x00]),
            "back" => Ok([0x03, 0x02, 0x24, 0x00]),
            "forward" => Ok([0x03, 0x02, 0x25, 0x00]),
            "refresh" => Ok([0x03, 0x02, 0x27, 0x00]),
            _ => bail!("Unknown media action '{rest}'"),
        };
    }
    if let Some(rest) = lower.strip_prefix("macro:") {
        let addr = parse_u16_any(rest).map_err(|e| anyhow::anyhow!("Invalid macro offset: {e}"))?;
        if addr < 0x01f0 {
            bail!("Macro EEPROM offset must be >= 0x01f0, got 0x{addr:04x}");
        }
        let [hi, lo] = addr.to_be_bytes();
        return Ok([0x10, hi, lo, 0x00]);
    }
    if let Some(rest) = lower.strip_prefix("raw:") {
        let bytes: Vec<&str> = rest.split(',').collect();
        if bytes.len() != 4 {
            bail!("raw: must have 4 hex bytes, e.g. raw:01,01,00,00");
        }
        return Ok([
            u8::from_str_radix(bytes[0].trim().trim_start_matches("0x"), 16)?,
            u8::from_str_radix(bytes[1].trim().trim_start_matches("0x"), 16)?,
            u8::from_str_radix(bytes[2].trim().trim_start_matches("0x"), 16)?,
            u8::from_str_radix(bytes[3].trim().trim_start_matches("0x"), 16)?,
        ]);
    }
    bail!("Unsupported action '{spec}'");
}

fn parse_macro_steps(steps: &str) -> Result<Vec<MacroAction>> {
    let mut actions = Vec::new();
    for raw_tok in steps.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let lower = raw_tok.to_ascii_lowercase();
        if let Some(k) = lower.strip_prefix("kd:") {
            actions.push(MacroAction::KeyDown(parse_hid_key_spec(k)?));
        } else if let Some(k) = lower.strip_prefix("ku:") {
            actions.push(MacroAction::KeyUp(parse_hid_key_spec(k)?));
        } else if let Some(ms) = lower.strip_prefix("d:") {
            actions.push(MacroAction::Delay(ms.trim().parse()?));
        } else if let Some(btn) = lower.strip_prefix("md:") {
            actions.push(MacroAction::MouseDown(parse_mouse_btn(btn)?));
        } else if let Some(btn) = lower.strip_prefix("mu:") {
            actions.push(MacroAction::MouseUp(parse_mouse_btn(btn)?));
        } else {
            bail!("Unknown macro step '{raw_tok}' (expected kd:<key>, ku:<key>, d:<ms>, md:<btn>, mu:<btn>)");
        }
    }
    Ok(actions)
}

fn parse_mouse_btn(s: &str) -> Result<MouseButton> {
    match s.trim() {
        "left" => Ok(MouseButton::Left),
        "right" => Ok(MouseButton::Right),
        "middle" => Ok(MouseButton::Middle),
        "forward" => Ok(MouseButton::Forward),
        "back" | "backward" => Ok(MouseButton::Backward),
        _ => bail!("Unknown mouse button '{s}'"),
    }
}

fn parse_cycle_mode(s: &str) -> Result<MacroCycleMode> {
    let lower = s.trim().to_ascii_lowercase();
    if lower == "once" {
        Ok(MacroCycleMode::RepeatCount(1))
    } else if lower == "hold" {
        Ok(MacroCycleMode::HoldToRepeat)
    } else if lower == "release" {
        Ok(MacroCycleMode::ReleaseStop)
    } else if let Some(n) = lower.strip_prefix("repeat:") {
        Ok(MacroCycleMode::RepeatCount(n.parse::<u8>()?.clamp(1, 250)))
    } else {
        bail!("Unknown cycle mode '{s}' (use once | hold | release | repeat:<N>)")
    }
}

fn print_profile_summary(profile: &MouseProfile) {
    println!("Device Name: {}", profile.device_name);
    println!(
        "Active Stages Mask: 0x{:02x} ({:06b})",
        profile.active_stages_mask,
        profile.active_stages_mask & 0x3f
    );
    println!(
        "Active Profile Mode: {}",
        if profile.is_gaming_mode {
            "Gaming Mode"
        } else {
            "Office Mode"
        }
    );
    println!(
        "USB Polling Rate (0x0004): {} Hz (raw=0x{:02x})",
        profile.get_polling_rate(),
        profile.raw[0x0004]
    );
    let (num_stages, cur_stage) = profile.get_active_dpi_config();
    println!(
        "Active DPI Config (0x00A6): {} active stages, Current = Stage {} (raw=0x{:02x})",
        num_stages,
        cur_stage + 1,
        profile.raw[0x00a6]
    );
    println!(
        "LED Mode (0x00A5): {} (raw=0x{:02x}) | Speed (0x0038): {}/8 (raw=0x{:02x}) | Brightness (0x00A7): {} (raw=0x{:02x})",
        profile.get_led_mode(),
        profile.raw[0x00a5],
        profile.get_led_speed(),
        profile.raw[0x0038],
        if profile.get_led_brightness() == 0 {
            "Full (100%)"
        } else {
            "Half (50%)"
        },
        profile.raw[0x00a7]
    );
    for m in 0..3 {
        let fk = profile.get_fire_key(m);
        println!(
            "Fire Key Mode {}: repeat={}, interval={}ms",
            m + 1,
            fk.repeat_count,
            fk.interval_ms
        );
    }

    println!("\nOffice Mode Buttons (0x00C0):");
    for btn in &profile.office_buttons {
        if btn.description != "None" && !btn.physical_button.contains("Unused") {
            println!("  {:28} -> {}", btn.physical_button, btn.description);
        }
    }

    println!("\nGaming Mode Buttons (0x00F1):");
    for btn in &profile.gaming_buttons {
        if btn.description != "None" && !btn.physical_button.contains("Unused") {
            println!("  {:28} -> {}", btn.physical_button, btn.description);
        }
    }

    println!("\nDPI Stages & Color Mapping:");
    for (idx, stage) in profile.dpi_stages.iter().enumerate() {
        let status = if stage.enabled { "ENABLED" } else { "DISABLED" };
        println!(
            "  Stage {}: Level={:2} (~{:5} DPI) | RGB=({:3}, {:3}, {:3}) | [{}]",
            idx + 1,
            stage.level_index,
            stage.approx_dpi,
            stage.color.r,
            stage.color.g,
            stage.color.b,
            status
        );
    }
}

fn main() -> Result<()> {
    platform::ensure_console_allocated();
    let cli = Cli::parse();
    debug_log::init(
        Some(PathBuf::from("em624/.logs/debug.log")),
        cli.verbose,
        cli.verbose,
    );
    let client = DriverClient::new(cli.socket, cli.direct);

    match cli.command {
        Commands::DriverStatus => {
            let (transport, status) = client.status()?;
            println!(
                "Transport: {} (daemon endpoint: {})",
                transport,
                client.socket_path.display()
            );
            println!("Connected: {}", status.device_connected);
            if let (Some(v), Some(p)) = (status.vid, status.pid) {
                println!("Device   : VID=0x{v:04x}, PID=0x{p:04x}");
            }
        }
        Commands::List => {
            println!("Enumerating connected USB HID devices...\n");
            let (transport, devs) = client.list_devices()?;
            for dev in &devs {
                let tag = if dev.is_em624 {
                    " [** EM624 CANDIDATE **]"
                } else {
                    ""
                };
                println!(
                    "VID: 0x{:04x} | PID: 0x{:04x} | IF: {:2} | Page: 0x{:04x} | Usage: 0x{:04x} | {}: {} | Path: {}{}",
                    dev.vid,
                    dev.pid,
                    dev.interface_number,
                    dev.usage_page,
                    dev.usage,
                    dev.manufacturer,
                    dev.product,
                    dev.path,
                    tag
                );
            }
            println!("\nTotal devices scanned: {} (via {transport})", devs.len());
        }
        Commands::InspectProfile { path } => {
            println!("Decoding profile: {}", path.display());
            let profile = MouseProfile::load_file(&path)?;
            print_profile_summary(&profile);
        }
        Commands::ApplyProfile { path, buttons } => {
            println!("Reading profile file: {}", path.display());
            let mut profile = MouseProfile::load_file(&path)?;
            match buttons.to_lowercase().as_str() {
                "standard" => profile.apply_standard_buttons(),
                "keep" => profile.apply_safe_profile(),
                "daily" => profile.apply_og_compat(),
                other => {
                    eprintln!("Unknown button mode '{other}', falling back to 'standard'");
                    profile.apply_standard_buttons();
                }
            }
            let transport = client.write_profile(profile.raw, cli.vid, cli.pid)?;
            println!("Successfully applied profile to mouse via {transport}!");
        }
        Commands::ReadProfile { dest } => {
            let (transport, data) = client.read_profile(cli.vid, cli.pid)?;
            fs::write(&dest, &data)?;
            println!(
                "Dumped {} bytes to {} (via {transport})",
                data.len(),
                dest.display()
            );
            if let Ok(profile) = MouseProfile::parse(&data) {
                println!("Active Profile Header: {}", profile.device_name);
                println!("Active Stages Mask: 0x{:02x}", profile.active_stages_mask);
            }
        }
        Commands::Probe => {
            let (transport, data) = client.read_profile(cli.vid, cli.pid)?;
            let profile = MouseProfile::parse(&data)?;
            println!("=== EM624 LIVE HARDWARE PROBE REPORT (via {transport}) ===");
            print_profile_summary(&profile);
        }
        Commands::ConvertProfile {
            input,
            output,
            buttons,
        } => {
            let mut profile = MouseProfile::load_file(&input)?;
            match buttons.to_lowercase().as_str() {
                "standard" => profile.apply_standard_buttons(),
                "keep" => profile.apply_safe_profile(),
                _ => profile.apply_standard_buttons(),
            }
            let target_path = output.unwrap_or_else(|| {
                let mut em624 = input.clone();
                em624.set_extension("em624");
                em624
            });
            profile.save_file(&target_path)?;
            println!("Converted and saved profile to: {}", target_path.display());
        }
        Commands::ConvertAll { dir, buttons } => {
            let mut converted = 0usize;
            let mut scanned = 0usize;
            for entry in fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.extension().and_then(|s| s.to_str()) == Some("bin") {
                    scanned += 1;
                    if let Ok(mut profile) = MouseProfile::load_file(&path) {
                        match buttons.to_lowercase().as_str() {
                            "standard" => profile.apply_standard_buttons(),
                            _ => profile.apply_safe_profile(),
                        }
                        let mut out_path = path.clone();
                        out_path.set_extension("em624");
                        profile.save_file(&out_path)?;
                        converted += 1;
                    }
                }
            }
            println!("Conversion finished: {scanned} scanned, {converted} converted to .em624.");
        }
        Commands::FixOrientation => {
            let transport = client.fix_orientation(cli.vid, cli.pid)?;
            println!(
                "SUCCESS: Sensor orientation restored to 180° PCB normal (0x7F) via {transport}."
            );
        }
        Commands::Export { input, output } => {
            let mut profile = MouseProfile::load_file(&input)?;
            profile.export_bin(&output)?;
            println!(
                "SUCCESS: Exported 2048-byte stock-compatible profile to: {}",
                output.display()
            );
        }
        Commands::SetMode {
            mode,
            profile: p_path,
            output,
            live,
        } => {
            let is_gaming = match mode.trim().to_ascii_lowercase().as_str() {
                "gaming" | "game" | "1" => true,
                "office" | "0" => false,
                _ => bail!("Unknown mode '{mode}' (expected 'gaming' or 'office')"),
            };
            let (mut profile, from_dev) =
                load_or_read_profile(p_path.as_deref(), &client, cli.vid, cli.pid)?;
            profile.set_active_mode(is_gaming);
            if let Some(out) = output.as_deref().or(p_path.as_deref()) {
                profile.save_file(out)?;
                println!("Saved mode change to: {}", out.display());
            }
            if live || (from_dev && output.is_none() && p_path.is_none()) {
                let transport =
                    client.switch_mode(profile.raw[0x00a4..0x00c0].to_vec(), cli.vid, cli.pid)?;
                println!(
                    "Switched hardware mode live to {} via {transport}.",
                    if is_gaming { "Gaming" } else { "Office" }
                );
            }
        }
        Commands::SetPolling {
            rate_hz,
            profile: p_path,
            output,
            live,
        } => {
            if !matches!(rate_hz, 125 | 250 | 500 | 1000) {
                bail!("Invalid polling rate {rate_hz}; expected 125, 250, 500, or 1000");
            }
            let (mut profile, from_dev) =
                load_or_read_profile(p_path.as_deref(), &client, cli.vid, cli.pid)?;
            profile.set_polling_rate(rate_hz);
            persist_or_flash(
                &profile,
                p_path.as_deref(),
                output.as_deref(),
                live,
                from_dev,
                &client,
                (cli.vid, cli.pid),
            )?;
        }
        Commands::SetDpi {
            stage,
            level,
            color,
            active_stages,
            current_stage,
            profile: p_path,
            output,
            live,
        } => {
            let (mut profile, from_dev) =
                load_or_read_profile(p_path.as_deref(), &client, cli.vid, cli.pid)?;
            let (cur_num, cur_idx) = profile.get_active_dpi_config();
            if active_stages.is_some() || current_stage.is_some() {
                let n = active_stages.unwrap_or(cur_num).clamp(1, 6);
                let c = current_stage
                    .map(|v| v.saturating_sub(1))
                    .unwrap_or(cur_idx);
                profile.set_active_dpi_config(n, c);
            }
            if let Some(s) = stage {
                if !(1..=6).contains(&s) {
                    bail!("--stage must be in 1..=6");
                }
                let idx = (s - 1) as usize;
                if let Some(lvl) = level {
                    if lvl as usize >= OFFICIAL_DPI_STEPS.len() {
                        bail!("--level must be in 0..=14");
                    }
                    profile.set_dpi_stage_level(idx, lvl);
                }
                if let Some(col) = color {
                    let rgb = parse_rgb_color(&col)?;
                    profile.set_stage_color(idx, rgb);
                }
            }
            persist_or_flash(
                &profile,
                p_path.as_deref(),
                output.as_deref(),
                live,
                from_dev,
                &client,
                (cli.vid, cli.pid),
            )?;
        }
        Commands::SetLed {
            mode,
            speed,
            brightness,
            profile: p_path,
            output,
            live,
        } => {
            let (mut profile, from_dev) =
                load_or_read_profile(p_path.as_deref(), &client, cli.vid, cli.pid)?;
            if let Some(m) = mode {
                profile.set_led_mode(parse_led_mode(&m)?);
            }
            if let Some(s) = speed {
                profile.set_led_speed(s);
            }
            if let Some(b) = brightness {
                let dim = match b.trim().to_ascii_lowercase().as_str() {
                    "full" | "100" | "100%" => false,
                    "half" | "50" | "50%" | "dim" => true,
                    _ => bail!("Invalid brightness '{b}'; expected 'full' or 'half'"),
                };
                profile.set_led_brightness(dim);
            }
            if let Some(out) = output.as_deref().or(p_path.as_deref()) {
                profile.save_file(out)?;
                println!("Saved LED configuration to: {}", out.display());
            }
            if live || (from_dev && output.is_none() && p_path.is_none()) {
                let transport = client.sync_led(profile.raw, cli.vid, cli.pid)?;
                println!("Synced LED configuration live via {transport}.");
            }
        }
        Commands::SetFire {
            mode,
            repeat,
            interval,
            profile: p_path,
            output,
            live,
        } => {
            if !(1..=3).contains(&mode) {
                bail!("--mode must be 1, 2, or 3");
            }
            let (mut profile, from_dev) =
                load_or_read_profile(p_path.as_deref(), &client, cli.vid, cli.pid)?;
            profile.set_fire_key(mode - 1, repeat, interval);
            persist_or_flash(
                &profile,
                p_path.as_deref(),
                output.as_deref(),
                live,
                from_dev,
                &client,
                (cli.vid, cli.pid),
            )?;
        }
        Commands::Rebind {
            slot,
            action,
            mode,
            profile: p_path,
            output,
            live,
        } => {
            if !(1..=12).contains(&slot) {
                bail!("--slot must be in 1..=12");
            }
            let binding = parse_rebind_action(&action)?;
            let (mut profile, from_dev) =
                load_or_read_profile(p_path.as_deref(), &client, cli.vid, cli.pid)?;
            match mode.trim().to_ascii_lowercase().as_str() {
                "both" | "all" => profile.set_button_binding((slot - 1) as usize, binding),
                "gaming" | "game" => {
                    profile.set_mode_button_binding(true, (slot - 1) as usize, binding)
                }
                "office" => profile.set_mode_button_binding(false, (slot - 1) as usize, binding),
                other => bail!("Invalid --mode '{other}' (expected both, gaming, or office)"),
            }
            persist_or_flash(
                &profile,
                p_path.as_deref(),
                output.as_deref(),
                live,
                from_dev,
                &client,
                (cli.vid, cli.pid),
            )?;
        }
        Commands::Macro { action } => match action {
            MacroCommands::List { bank } => {
                let loaded = MacroBank::load_file(&bank)?;
                println!(
                    "Macro bank {} ({} macros):",
                    bank.display(),
                    loaded.macros.len()
                );
                for (i, m) in loaded.macros.iter().enumerate() {
                    println!(
                        "  [{}] {} ({} steps, cycle={:?})",
                        i,
                        m.name,
                        m.actions.len(),
                        m.cycle_mode
                    );
                }
            }
            MacroCommands::Add {
                bank,
                name,
                steps,
                cycle,
            } => {
                let mut loaded = if bank.exists() {
                    MacroBank::load_file(&bank)?
                } else {
                    MacroBank::default()
                };
                let mut entry = MacroEntry::new(&name);
                entry.actions = parse_macro_steps(&steps)?;
                entry.cycle_mode = parse_cycle_mode(&cycle)?;
                loaded.macros.push(entry);
                loaded.save_file(&bank)?;
                println!(
                    "Saved macro '{}' ({} macros total) to {}",
                    name,
                    loaded.macros.len(),
                    bank.display()
                );
            }
            MacroCommands::Remove { bank, index } => {
                let mut loaded = MacroBank::load_file(&bank)?;
                if index >= loaded.macros.len() {
                    bail!("Macro index {index} out of range");
                }
                let removed = loaded.macros.remove(index);
                loaded.save_file(&bank)?;
                println!("Removed macro '{}' from {}", removed.name, bank.display());
            }
            MacroCommands::Pack {
                bank,
                profile: p_path,
                output,
                bind_macro,
                slot,
            } => {
                let loaded = MacroBank::load_file(&bank)?;
                let mut profile = MouseProfile::load_file(&p_path)?;
                let placements = pack_macros_to_profile(&loaded, &mut profile.raw)?;
                if let (Some(m_idx), Some(s)) = (bind_macro, slot) {
                    if !(1..=12).contains(&s) {
                        bail!("--slot must be in 1..=12");
                    }
                    let (_, off, _) = placements
                        .iter()
                        .find(|(idx, _, _)| *idx == m_idx)
                        .with_context(|| format!("Macro index {m_idx} was empty or not packed"))?;
                    bind_macro_to_slot(&mut profile, (s - 1) as usize, *off);
                }
                profile.recalculate_checksums();
                let out_path = output.unwrap_or(p_path);
                profile.save_file(&out_path)?;
                println!(
                    "Packed {} macro(s) into {} ({} placements)",
                    loaded.macros.len(),
                    out_path.display(),
                    placements.len()
                );
            }
            MacroCommands::Unpack { profile: p_path } => {
                let profile = MouseProfile::load_file(&p_path)?;
                let found = unpack_macros_from_profile(&profile.raw);
                println!("Embedded hardware macros in {}:", p_path.display());
                for (slot, addr, entry) in found {
                    println!(
                        "  Slot {} @0x{addr:04x}: {} ({} steps, {:?})",
                        slot + 1,
                        entry.name,
                        entry.actions.len(),
                        entry.cycle_mode
                    );
                }
            }
        },
        Commands::OsMouse { action } => match action {
            OsMouseCommands::Get => {
                let s = platform::get_os_mouse_settings();
                println!("{s:?}");
            }
            OsMouseCommands::Set {
                speed,
                precision,
                double_click_ms,
                scroll_lines,
                scroll_one_screen,
            } => {
                let mut s = platform::get_os_mouse_settings();
                if let Some(v) = speed {
                    s.pointer_speed = v.clamp(1, 20);
                }
                if let Some(v) = precision {
                    s.enhance_precision = v;
                }
                if let Some(v) = double_click_ms {
                    s.double_click_speed = v;
                }
                if let Some(v) = scroll_lines {
                    s.rolling_speed = v;
                }
                if let Some(v) = scroll_one_screen {
                    s.scroll_one_screen = v;
                }
                platform::apply_os_mouse_settings(&s)?;
                println!("Applied OS mouse settings: {s:?}");
            }
        },
        Commands::ResetUsb => {
            let transport = client.reset_usb()?;
            println!("EM624 USB soft-replug completed via {transport}.");
        }
        Commands::Telemetry {
            seconds,
            no_capture,
            raw_limit,
            out,
            json,
        } => {
            telemetry::run_telemetry(
                &client,
                telemetry::TelemetryOptions {
                    vid: cli.vid,
                    pid: cli.pid,
                    seconds,
                    no_capture,
                    raw_limit,
                    out: out.as_deref(),
                    json_stdout: json,
                },
            )?;
        }
        Commands::Listen { timeout } => platform::listen_raw_input(timeout)?,
        Commands::LogViewer { log_file } => run_log_viewer(log_file)?,
        Commands::Diag { command } => diag::run_diag(command)?,
    }

    Ok(())
}

fn run_log_viewer(custom_path: Option<PathBuf>) -> Result<()> {
    platform::set_console_title("E-DRA EM624 Live Debug Terminal (Read-Only)");

    println!("========================================================================");
    println!("  E-DRA EM624 LIVE DEBUG OUTPUT TERMINAL (READ-ONLY)");
    println!("  Monitoring USB HID Feature Reports, Hardware Registers & EEPROM Events");
    println!("========================================================================\n");

    let target_path = if let Some(p) = custom_path {
        p
    } else {
        let em624_path = PathBuf::from("em624/.logs/debug.log");
        let logs_path = PathBuf::from(".logs/debug.log");
        let cache_path = PathBuf::from(".cache/debug.log");
        if em624_path.exists() {
            em624_path
        } else if logs_path.exists() {
            logs_path
        } else {
            cache_path
        }
    };

    println!("[STREAM] Active log target: {}", target_path.display());
    if let Some(parent) = target_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if !target_path.exists() {
        let _ = fs::write(
            &target_path,
            format!(
                "[INIT] Live debug log stream initialized for {}\n",
                target_path.display()
            ),
        );
    }

    use std::io::{self, BufRead, BufReader, Write};
    use std::time::Duration;
    let file = fs::File::open(&target_path)?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut last_size = target_path.metadata().map(|m| m.len()).unwrap_or(0);

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => {
                if let Ok(meta) = target_path.metadata() {
                    let cur_size = meta.len();
                    if cur_size < last_size {
                        if let Ok(new_file) = fs::File::open(&target_path) {
                            reader = BufReader::new(new_file);
                            last_size = cur_size;
                            println!("\n[ROTATION] Reopened rotated log file.\n");
                        }
                    } else {
                        last_size = cur_size;
                    }
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Ok(_) => {
                print!("{line}");
                let _ = io::stdout().flush();
                if let Ok(meta) = target_path.metadata() {
                    last_size = meta.len();
                }
            }
            Err(e) => {
                eprintln!("[LOG ERROR] {e}");
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colors_led_modes_and_rebind_specs() {
        assert_eq!(
            parse_rgb_color("#12abef").unwrap(),
            RgbColor {
                r: 0x12,
                g: 0xab,
                b: 0xef
            }
        );
        assert_eq!(
            parse_rgb_color("10, 20, 30").unwrap(),
            RgbColor {
                r: 10,
                g: 20,
                b: 30
            }
        );
        assert_eq!(parse_led_mode("flow").unwrap(), 3);
        assert_eq!(parse_led_mode("off").unwrap(), 6);
        assert_eq!(
            parse_rebind_action("key:shift+win+s").unwrap(),
            [0x02, 0x0a, 0x16, 0x00]
        );
        assert_eq!(
            parse_rebind_action("media:vol+").unwrap(),
            [0x03, 0x00, 0xe9, 0x00]
        );
        assert_eq!(
            parse_rebind_action("macro:0x01f0").unwrap(),
            [0x10, 0x01, 0xf0, 0x00]
        );
        assert_eq!(
            parse_rebind_action("dpi-loop").unwrap(),
            [0x09, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("dpi-plus").unwrap(),
            [0x09, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("dpi-minus").unwrap(),
            [0x09, 0x02, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("office-mode").unwrap(),
            [0x07, 0x80, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("gaming-mode").unwrap(),
            [0x07, 0x81, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("led-toggle").unwrap(),
            [0x08, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("forward").unwrap(),
            [0x01, 0x10, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("backward").unwrap(),
            [0x01, 0x08, 0x00, 0x00]
        );
        assert_eq!(
            parse_rebind_action("led-mode").unwrap(),
            [0x0e, 0x00, 0x00, 0x00]
        );
        assert!(parse_rebind_action("macro:0x0010").is_err());
    }

    #[test]
    fn parses_macro_steps_and_cycle_modes() {
        let actions = parse_macro_steps("kd:space,d:30,ku:space,md:left,d:20,mu:left").unwrap();
        assert_eq!(actions.len(), 6);
        assert_eq!(
            parse_cycle_mode("hold").unwrap(),
            MacroCycleMode::HoldToRepeat
        );
        assert_eq!(
            parse_cycle_mode("repeat:5").unwrap(),
            MacroCycleMode::RepeatCount(5)
        );
    }
}
