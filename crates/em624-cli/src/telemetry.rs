use anyhow::{bail, Result};
use em624_driver::client::DriverClient;
use em624_driver::debug_log;
use em624_driver::device::{list_hid_devices, DEFAULT_PID, DEFAULT_VID};
use em624_driver::platform;
use em624_driver::profile::MouseProfile;
#[cfg(any(not(windows), test))]
use em624_driver::protocol::decode_mouse_hid_report;
use em624_driver::protocol::{verify_checksums, PROFILE_SIZE};
use hidapi::HidApi;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct TelemetryPacket {
    pub elapsed_us: u64,
    pub dt_us: u64,
    pub source: String,
    pub raw: Vec<u8>,
    pub buttons_mask: u8,
    pub dx: i32,
    pub dy: i32,
    pub wheel: i32,
    pub inst_hz: Option<f64>,
    pub decoded: String,
}

#[derive(Debug, Default)]
pub struct TelemetryAnalyzer {
    pub total_packets: u64,
    pub motion_packets: u64,
    pub vendor42_packets: u64,
    pub aux_kbd_packets: u64,
    pub intervals_us: Vec<u64>,
    pub total_dx: i64,
    pub total_dy: i64,
    pub total_distance: f64,
    pub max_abs_dx: i32,
    pub max_abs_dy: i32,
    pub total_wheel: i64,
    pub prev_buttons: u8,
    pub button_presses: [u64; 5],
    pub button_releases: [u64; 5],
    pub press_started_us: [Option<u64>; 5],
    pub last_release_us: [Option<u64>; 5],
    pub hold_durations_us: Vec<u64>,
    pub chatter_events: u64,
    pub recent_click_us: Vec<u64>,
    pub peak_cps: u32,
    pub records: Vec<TelemetryPacket>,
}

impl TelemetryAnalyzer {
    pub fn record_packet(
        &mut self,
        elapsed_us: u64,
        source: &str,
        raw: &[u8],
        motion_data: Option<(u8, i32, i32, i32)>,
        last_motion_us: &mut Option<u64>,
    ) -> TelemetryPacket {
        self.total_packets += 1;
        let mut dt_us = 0u64;
        let mut inst_hz = None;

        let (mask, dx, dy, wheel, decoded) = if let Some((b, x, y, w)) = motion_data {
            if let Some(prev) = *last_motion_us {
                dt_us = elapsed_us.saturating_sub(prev);
                if dt_us > 0 {
                    inst_hz = Some(1_000_000.0 / dt_us as f64);
                    if self.intervals_us.len() < 200_000 {
                        self.intervals_us.push(dt_us);
                    }
                }
            }
            *last_motion_us = Some(elapsed_us);
            self.motion_packets += 1;
            self.total_dx = self.total_dx.saturating_add(i64::from(x));
            self.total_dy = self.total_dy.saturating_add(i64::from(y));
            self.total_distance += f64::from(x).hypot(f64::from(y));
            self.max_abs_dx = self.max_abs_dx.max(x.saturating_abs());
            self.max_abs_dy = self.max_abs_dy.max(y.saturating_abs());
            self.total_wheel = self.total_wheel.saturating_add(i64::from(w));

            self.update_buttons(elapsed_us, b);

            let btn_str = format_button_mask(b);
            let hz_str = inst_hz
                .map(|hz| format!("{hz:.0}Hz"))
                .unwrap_or_else(|| "init".to_string());
            let note = format!("btns=[{btn_str}] dX={x:+} dY={y:+} wheel={w:+} rate={hz_str}");
            (b, x, y, w, note)
        } else if source == "vendor-42" || (raw.len() >= 4 && raw[0] == 0x42) {
            self.vendor42_packets += 1;
            let note = if raw.len() >= 4 {
                format!(
                    "Vendor 0x42 payload={:02X} {:02X} {:02X}",
                    raw[1], raw[2], raw[3]
                )
            } else {
                format!("Vendor packet [{}]", debug_log::hex(raw))
            };
            (self.prev_buttons, 0, 0, 0, note)
        } else {
            self.aux_kbd_packets += 1;
            let note = if raw.len() >= 2 {
                format!("HID hotkey/consumer [{}]", debug_log::hex(raw))
            } else {
                format!("Raw packet [{}]", debug_log::hex(raw))
            };
            (self.prev_buttons, 0, 0, 0, note)
        };

        let pkt = TelemetryPacket {
            elapsed_us,
            dt_us,
            source: source.to_string(),
            raw: raw.to_vec(),
            buttons_mask: mask,
            dx,
            dy,
            wheel,
            inst_hz,
            decoded,
        };
        if self.records.len() < 100_000 {
            self.records.push(pkt.clone());
        }
        pkt
    }

    fn update_buttons(&mut self, elapsed_us: u64, new_mask: u8) {
        let changed = self.prev_buttons ^ new_mask;
        for bit in 0..5usize {
            let bit_mask = 1u8 << bit;
            if (changed & bit_mask) == 0 {
                continue;
            }
            if (new_mask & bit_mask) != 0 {
                // Button pressed
                self.button_presses[bit] += 1;
                if let Some(prev_rel) = self.last_release_us[bit] {
                    if elapsed_us.saturating_sub(prev_rel) < 4_000 {
                        self.chatter_events += 1;
                    }
                }
                self.press_started_us[bit] = Some(elapsed_us);
                self.recent_click_us.push(elapsed_us);
                let window_start = elapsed_us.saturating_sub(1_000_000);
                self.recent_click_us.retain(|&t| t >= window_start);
                self.peak_cps = self.peak_cps.max(self.recent_click_us.len() as u32);
            } else {
                // Button released
                self.button_releases[bit] += 1;
                if let Some(down_at) = self.press_started_us[bit].take() {
                    let hold = elapsed_us.saturating_sub(down_at);
                    self.hold_durations_us.push(hold);
                    if hold < 4_000 {
                        self.chatter_events += 1;
                    }
                }
                self.last_release_us[bit] = Some(elapsed_us);
            }
        }
        self.prev_buttons = new_mask;
    }

    pub fn interval_report(&self) -> Option<IntervalStats> {
        compute_interval_stats(&self.intervals_us)
    }

    pub fn hold_report(&self) -> Option<(f64, f64, f64)> {
        if self.hold_durations_us.is_empty() {
            return None;
        }
        let min = *self.hold_durations_us.iter().min()? as f64 / 1000.0;
        let max = *self.hold_durations_us.iter().max()? as f64 / 1000.0;
        let avg = (self.hold_durations_us.iter().sum::<u64>() as f64
            / self.hold_durations_us.len() as f64)
            / 1000.0;
        Some((min, avg, max))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntervalStats {
    pub samples: usize,
    pub min_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub mean_ms: f64,
    pub max_ms: f64,
    pub jitter_std_ms: f64,
    pub mean_hz: f64,
    pub p50_hz: f64,
    pub p95_hz: f64,
    pub max_hz: f64,
    pub inferred_tier_hz: u16,
}

pub fn compute_interval_stats(intervals_us: &[u64]) -> Option<IntervalStats> {
    let mut valid: Vec<u64> = intervals_us.iter().copied().filter(|&d| d > 0).collect();
    if valid.is_empty() {
        return None;
    }
    valid.sort_unstable();
    let n = valid.len();
    let sum: f64 = valid.iter().map(|&d| d as f64).sum();
    let mean_us = sum / n as f64;
    let var_us = valid
        .iter()
        .map(|&d| {
            let diff = d as f64 - mean_us;
            diff * diff
        })
        .sum::<f64>()
        / n as f64;

    let min_us = valid[0] as f64;
    let p50_us = valid[n / 2] as f64;
    let p95_us = valid[(n * 95) / 100] as f64;
    let p99_us = valid[(n * 99) / 100] as f64;
    let max_us = valid[n - 1] as f64;

    let p50_hz = 1_000_000.0 / p50_us;
    let inferred_tier_hz = if p50_hz >= 750.0 {
        1000
    } else if p50_hz >= 375.0 {
        500
    } else if p50_hz >= 187.5 {
        250
    } else {
        125
    };

    Some(IntervalStats {
        samples: n,
        min_ms: min_us / 1000.0,
        p50_ms: p50_us / 1000.0,
        p95_ms: p95_us / 1000.0,
        p99_ms: p99_us / 1000.0,
        mean_ms: mean_us / 1000.0,
        max_ms: max_us / 1000.0,
        jitter_std_ms: var_us.sqrt() / 1000.0,
        mean_hz: 1_000_000.0 / mean_us,
        p50_hz,
        p95_hz: 1_000_000.0 / p95_us,
        max_hz: 1_000_000.0 / min_us,
        inferred_tier_hz,
    })
}

pub fn format_button_mask(mask: u8) -> String {
    let mut parts = Vec::new();
    for (bit, label) in [
        (0, "Left"),
        (1, "Right"),
        (2, "Middle"),
        (3, "Side1(Fwd)"),
        (4, "Side2(Back)"),
    ] {
        if (mask & (1 << bit)) != 0 {
            parts.push(label);
        }
    }
    if parts.is_empty() {
        "None".to_string()
    } else {
        parts.join("+")
    }
}

pub struct TelemetryOptions<'a> {
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub seconds: u64,
    pub no_capture: bool,
    pub raw_limit: usize,
    pub out: Option<&'a Path>,
    pub json_stdout: bool,
}

pub fn run_telemetry(client: &DriverClient, opts: TelemetryOptions<'_>) -> Result<()> {
    let TelemetryOptions {
        vid,
        pid,
        seconds,
        no_capture,
        raw_limit,
        out,
        json_stdout,
    } = opts;
    if !no_capture && !(1..=600).contains(&seconds) {
        bail!("--seconds must be in 1..=600");
    }

    debug_log::log(
        "TELEMETRY",
        &format!("start seconds={seconds} no_capture={no_capture} out={out:?}"),
    );

    // 1. Deep System & Hardware Check
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let kernel_info = read_kernel_banner();
    let ipc_status = match client.ping_ipc() {
        Ok(ver) => format!("ONLINE (daemon v{ver} @ {})", client.socket_path.display()),
        Err(e) => format!("OFFLINE ({e})"),
    };

    let api = HidApi::new()?;
    let devs = list_hid_devices(&api);
    let em624_devs: Vec<_> = devs.iter().filter(|d| d.is_em624).collect();
    let target_vid = vid.unwrap_or(DEFAULT_VID);
    let target_pid = pid.unwrap_or(DEFAULT_PID);

    let mut iface_checks = Vec::new();
    for info in api
        .device_list()
        .filter(|d| d.vendor_id() == target_vid && d.product_id() == target_pid)
    {
        let path_str = info.path().to_string_lossy().to_string();
        let access = match info.open_device(&api) {
            Ok(_) => "OPEN OK".to_string(),
            Err(e) => format!("OPEN ERR: {e}"),
        };
        iface_checks.push(json!({
            "interface": info.interface_number(),
            "usage_page": format!("0x{:04X}", info.usage_page()),
            "usage": format!("0x{:04X}", info.usage()),
            "path": path_str,
            "access": access,
        }));
    }

    let os_mouse = platform::get_os_mouse_settings();
    let os_mouse_backend = platform::os_mouse_backend_status();

    let chip_id = client.read_chip_id(vid, pid).ok();
    let eeprom_res = client.read_profile(vid, pid);
    let mut configured_polling_hz: Option<u16> = None;
    let eeprom_json = match &eeprom_res {
        Ok((transport, bytes)) if bytes.len() == PROFILE_SIZE => {
            let checks = verify_checksums(bytes).unwrap_or_default();
            let bad_chk: Vec<String> = checks
                .iter()
                .filter(|c| !c.ok())
                .map(|c| format!("{}@0x{:04X}", c.name, c.offset))
                .collect();
            let prof = MouseProfile::from_bytes(bytes).ok();
            if let Some(ref p) = prof {
                configured_polling_hz = Some(p.get_polling_rate());
            }
            let (stages, cur_stage) = prof
                .as_ref()
                .map(|p| p.get_active_dpi_config())
                .unwrap_or((0, 0));
            json!({
                "status": "OK",
                "transport": transport,
                "magic": debug_log::hex(&bytes[..4]),
                "polling_hz_reg_0004": configured_polling_hz,
                "reg_0004_hex": format!("0x{:02X}", bytes[0x0004]),
                "orientation_0006": format!("0x{:02X}", bytes[0x0006]),
                "mode_00a4": if bytes[0x00a4] == 0 { "Office (0x00)" } else { "Gaming (0x01)" },
                "dpi_stages_active": stages,
                "dpi_current_stage": cur_stage + 1,
                "led_mode_00a5": format!("0x{:02X}", bytes[0x00a5]),
                "led_brightness_00a7": format!("0x{:02X}", bytes[0x00a7]),
                "led_speed_0038": format!("0x{:02X}", bytes[0x0038]),
                "led_footer_03f8": debug_log::hex(&bytes[0x03f8..0x0400]),
                "fire_122_12d": debug_log::hex(&bytes[0x0122..0x012e]),
                "bad_checksums": bad_chk,
            })
        }
        Ok((transport, bytes)) => json!({
            "status": "SHORT",
            "transport": transport,
            "len": bytes.len(),
        }),
        Err(e) => json!({
            "status": "UNAVAILABLE",
            "error": format!("{e:#}"),
        }),
    };

    if !json_stdout {
        println!("========================================================================");
        println!("  E-DRA EM624 DEEP SYSTEM & HARDWARE TELEMETRY REPORT");
        println!("========================================================================");
        println!("System        : {os}/{arch} | {kernel_info}");
        println!("Driver IPC    : {ipc_status}");
        println!(
            "OS Mouse      : speed={} precision={} dbl={}ms wheel={} ({})",
            os_mouse.pointer_speed,
            os_mouse.enhance_precision,
            os_mouse.double_click_speed,
            if os_mouse.scroll_one_screen {
                0
            } else {
                os_mouse.rolling_speed
            },
            os_mouse_backend
        );
        println!(
            "HID Interfaces: {} total scanned, {} matching 0x{:04X}:0x{:04X}",
            devs.len(),
            em624_devs.len(),
            target_vid,
            target_pid
        );
        for item in &iface_checks {
            println!(
                "  if={} usage={}:{} path={} -> {}",
                item["interface"],
                item["usage_page"].as_str().unwrap_or(""),
                item["usage"].as_str().unwrap_or(""),
                item["path"].as_str().unwrap_or(""),
                item["access"].as_str().unwrap_or("")
            );
        }
        if let Some((t, id)) = chip_id {
            println!("Chip ID (0x0D): [{}] (via {t})", debug_log::hex(&id));
        }
        println!("EEPROM Check  : {}", eeprom_json);
    }

    // 2. Live Raw Capture + Converted Telemetry
    let mut analyzer = TelemetryAnalyzer::default();
    let capture_duration = Duration::from_secs(seconds);
    let mut capture_error: Option<String> = None;

    if !no_capture {
        if !json_stdout {
            println!("\n--- Live Raw Capture ({seconds}s) — move mouse & click buttons ---");
        }
        match run_live_capture(
            &api,
            target_vid,
            target_pid,
            capture_duration,
            &mut analyzer,
        ) {
            Ok(()) => {
                if !json_stdout {
                    let shown = analyzer.records.len().min(raw_limit);
                    for pkt in analyzer.records.iter().take(shown) {
                        println!(
                            "  [{:>8}us dt={:>5}us] {:<9} RAW [{}] => {}",
                            pkt.elapsed_us,
                            pkt.dt_us,
                            pkt.source,
                            debug_log::hex(&pkt.raw),
                            pkt.decoded
                        );
                    }
                    if analyzer.records.len() > shown {
                        println!(
                            "  ... ({} additional captured packet(s); pass --raw-limit {} or --out to view all)",
                            analyzer.records.len() - shown,
                            analyzer.records.len()
                        );
                    }
                }
            }
            Err(e) => {
                let msg = format!("{e:#}");
                capture_error = Some(msg.clone());
                if !json_stdout {
                    println!("Live Capture UNAVAILABLE: {msg}");
                }
                debug_log::log("TELEMETRY_ERR", &msg);
            }
        }
    }

    let stats = analyzer.interval_report();
    let hold = analyzer.hold_report();
    let polling_mismatch = stats
        .as_ref()
        .zip(configured_polling_hz)
        .filter(|(st, cfg)| st.inferred_tier_hz != *cfg)
        .map(|(st, cfg)| {
            format!(
                "EEPROM expects {cfg} Hz, measured p50 is {:.0} Hz (tier {} Hz)",
                st.p50_hz, st.inferred_tier_hz
            )
        });

    let report_json = json!({
        "system": {
            "os": os,
            "arch": arch,
            "kernel": kernel_info,
            "ipc_status": ipc_status,
            "os_mouse_backend": os_mouse_backend,
            "os_mouse": {
                "pointer_speed": os_mouse.pointer_speed,
                "enhance_precision": os_mouse.enhance_precision,
                "double_click_speed": os_mouse.double_click_speed,
                "rolling_speed": os_mouse.rolling_speed,
                "scroll_one_screen": os_mouse.scroll_one_screen,
            },
            "em624_interfaces": iface_checks,
            "chip_id": chip_id.map(|(t, id)| json!({ "transport": t, "hex": debug_log::hex(&id) })),
            "eeprom": eeprom_json,
        },
        "capture": {
            "enabled": !no_capture,
            "duration_s": seconds,
            "error": capture_error,
            "total_packets": analyzer.total_packets,
            "motion_packets": analyzer.motion_packets,
            "vendor42_packets": analyzer.vendor42_packets,
            "aux_kbd_packets": analyzer.aux_kbd_packets,
            "polling_mismatch_warning": polling_mismatch,
            "interval_stats": stats.as_ref().map(|s| json!({
                "samples": s.samples,
                "min_ms": s.min_ms,
                "p50_ms": s.p50_ms,
                "p95_ms": s.p95_ms,
                "p99_ms": s.p99_ms,
                "mean_ms": s.mean_ms,
                "max_ms": s.max_ms,
                "jitter_std_ms": s.jitter_std_ms,
                "mean_hz": s.mean_hz,
                "p50_hz": s.p50_hz,
                "p95_hz": s.p95_hz,
                "max_hz": s.max_hz,
                "inferred_tier_hz": s.inferred_tier_hz,
            })),
            "motion": {
                "net_dx": analyzer.total_dx,
                "net_dy": analyzer.total_dy,
                "total_distance_counts": analyzer.total_distance,
                "max_abs_dx": analyzer.max_abs_dx,
                "max_abs_dy": analyzer.max_abs_dy,
                "wheel_sum": analyzer.total_wheel,
            },
            "buttons": {
                "press_counts": {
                    "left": analyzer.button_presses[0],
                    "right": analyzer.button_presses[1],
                    "middle": analyzer.button_presses[2],
                    "side1_forward": analyzer.button_presses[3],
                    "side2_backward": analyzer.button_presses[4],
                },
                "release_counts": {
                    "left": analyzer.button_releases[0],
                    "right": analyzer.button_releases[1],
                    "middle": analyzer.button_releases[2],
                    "side1_forward": analyzer.button_releases[3],
                    "side2_backward": analyzer.button_releases[4],
                },
                "hold_ms": hold.map(|(min, avg, max)| json!({ "min": min, "avg": avg, "max": max })),
                "peak_cps": analyzer.peak_cps,
                "chatter_events_under_4ms": analyzer.chatter_events,
            },
            "packets": analyzer.records.iter().map(|p| json!({
                "elapsed_us": p.elapsed_us,
                "dt_us": p.dt_us,
                "source": p.source,
                "raw_hex": debug_log::hex(&p.raw),
                "buttons_mask": format!("0x{:02X}", p.buttons_mask),
                "dx": p.dx,
                "dy": p.dy,
                "wheel": p.wheel,
                "inst_hz": p.inst_hz,
                "decoded": p.decoded,
            })).collect::<Vec<Value>>(),
        }
    });

    if let Some(out_path) = out {
        export_telemetry_file(out_path, &report_json, &analyzer)?;
        if !json_stdout {
            println!(
                "\nExported full raw + decoded telemetry report to: {}",
                out_path.display()
            );
        }
    }

    if json_stdout {
        println!("{}", serde_json::to_string_pretty(&report_json)?);
        return Ok(());
    }

    if !no_capture {
        println!("\n--- Converted Analytics & Health Summary ---");
        println!(
            "Packets       : total={} motion={} vendor_0x42={} aux_kbd={}",
            analyzer.total_packets,
            analyzer.motion_packets,
            analyzer.vendor42_packets,
            analyzer.aux_kbd_packets
        );
        if let Some(ref st) = stats {
            println!(
                "Polling Rate  : mean={:.1}Hz p50={:.1}Hz p95={:.1}Hz max={:.1}Hz | inferred tier={}Hz | jitter_std={:.3}ms",
                st.mean_hz, st.p50_hz, st.p95_hz, st.max_hz, st.inferred_tier_hz, st.jitter_std_ms
            );
            println!(
                "Intervals (ms): min={:.3} p50={:.3} p95={:.3} p99={:.3} max={:.3}",
                st.min_ms, st.p50_ms, st.p95_ms, st.p99_ms, st.max_ms
            );
        } else {
            println!("Polling Rate  : no motion interval pairs recorded");
        }
        if let Some(warn) = polling_mismatch {
            println!("WARNING       : {warn}");
        }
        println!(
            "Motion/Wheel  : net=({},{}) dist={:.1} max=|{}|,|{}| wheel={}",
            analyzer.total_dx,
            analyzer.total_dy,
            analyzer.total_distance,
            analyzer.max_abs_dx,
            analyzer.max_abs_dy,
            analyzer.total_wheel
        );
        println!(
            "Clicks (Press): L={} R={} M={} Side1={} Side2={} | peak_cps={} | chatter(<4ms)={}",
            analyzer.button_presses[0],
            analyzer.button_presses[1],
            analyzer.button_presses[2],
            analyzer.button_presses[3],
            analyzer.button_presses[4],
            analyzer.peak_cps,
            analyzer.chatter_events
        );
        if let Some((min, avg, max)) = hold {
            println!("Click Hold ms : min={min:.2} avg={avg:.2} max={max:.2}");
        }
    }

    Ok(())
}

fn read_kernel_banner() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(v) = fs::read_to_string("/proc/version") {
            return v.lines().next().unwrap_or("linux").trim().to_string();
        }
    }
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn run_live_capture(
    api: &HidApi,
    vid: u16,
    pid: u16,
    duration: Duration,
    analyzer: &mut TelemetryAnalyzer,
) -> Result<()> {
    let mouse_info = api
        .device_list()
        .find(|d| d.vendor_id() == vid && d.product_id() == pid && d.interface_number() == 0)
        .ok_or_else(|| {
            anyhow::anyhow!("No MI_00 mouse interface found for 0x{vid:04X}:0x{pid:04X}")
        })?;

    let vendor_dev = api
        .device_list()
        .find(|d| {
            d.vendor_id() == vid
                && d.product_id() == pid
                && d.interface_number() == 1
                && (d.usage_page() == 0xff00
                    || d.path().to_string_lossy().to_lowercase().contains("col04"))
        })
        .and_then(|d| d.open_device(api).ok());

    #[cfg(not(windows))]
    let mouse_dev = mouse_info.open_device(api)?;
    #[cfg(windows)]
    let raw_win = crate::raw_windows::Mouse::open(mouse_info.path().to_owned())?;

    let started = Instant::now();
    let mut last_motion_us: Option<u64> = None;
    let mut report = [0u8; 64];

    while started.elapsed() < duration {
        #[cfg(not(windows))]
        for _ in 0..64 {
            match mouse_dev.read_timeout(&mut report, 0) {
                Ok(0) => break,
                Ok(len) => {
                    let bytes = &report[..len];
                    let parsed = decode_mouse_hid_report(bytes)
                        .map(|(b, dx, dy, w)| (b, i32::from(dx), i32::from(dy), i32::from(w)));
                    let elapsed = started.elapsed().as_micros() as u64;
                    analyzer.record_packet(
                        elapsed,
                        "mouse-hid",
                        bytes,
                        parsed,
                        &mut last_motion_us,
                    );
                }
                Err(_) => break,
            }
        }

        #[cfg(windows)]
        {
            let cur_buttons = analyzer.prev_buttons;
            raw_win.drain_with(cur_buttons, |source, bytes, parsed| {
                let elapsed = started.elapsed().as_micros() as u64;
                analyzer.record_packet(elapsed, source, bytes, parsed, &mut last_motion_us);
                Ok(())
            })?;
        }

        if let Some(ref vdev) = vendor_dev {
            for _ in 0..16 {
                match vdev.read_timeout(&mut report, 0) {
                    Ok(0) => break,
                    Ok(len) => {
                        let elapsed = started.elapsed().as_micros() as u64;
                        analyzer.record_packet(
                            elapsed,
                            "vendor-42",
                            &report[..len],
                            None,
                            &mut last_motion_us,
                        );
                    }
                    Err(_) => break,
                }
            }
        }

        std::thread::sleep(Duration::from_micros(400));
    }

    Ok(())
}

fn export_telemetry_file(
    path: &Path,
    json_val: &Value,
    analyzer: &TelemetryAnalyzer,
) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "json" {
        fs::write(path, serde_json::to_string_pretty(json_val)?)?;
    } else {
        let mut w = BufWriter::new(File::create(path)?);
        writeln!(
            w,
            "elapsed_us,dt_us,source,raw_hex,buttons_mask,dx,dy,wheel,inst_hz,decoded"
        )?;
        for p in &analyzer.records {
            writeln!(
                w,
                "{},{},{},{},0x{:02X},{},{},{},{},\"{}\"",
                p.elapsed_us,
                p.dt_us,
                p.source,
                debug_log::hex(&p.raw),
                p.buttons_mask,
                p.dx,
                p.dy,
                p.wheel,
                p.inst_hz.map(|v| format!("{v:.2}")).unwrap_or_default(),
                p.decoded.replace('"', "\"\"")
            )?;
        }
        w.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_raw_hid_into_converted_analytics_and_chatter() {
        let mut analyzer = TelemetryAnalyzer::default();
        let mut last = None;

        // Move + Left click down (6-byte report: [btn, dX_lo, dX_hi, dY_lo, dY_hi, wheel])
        let p1 = [0x01, 0x05, 0x00, 0xfb, 0xff, 0x01];
        let parsed1 = decode_mouse_hid_report(&p1)
            .map(|(b, x, y, w)| (b, i32::from(x), i32::from(y), i32::from(w)));
        analyzer.record_packet(1_000, "mouse-hid", &p1, parsed1, &mut last);

        // Release 2ms later (< 4ms triggers switch chatter counter)
        let p2 = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let parsed2 = decode_mouse_hid_report(&p2)
            .map(|(b, x, y, w)| (b, i32::from(x), i32::from(y), i32::from(w)));
        analyzer.record_packet(3_000, "mouse-hid", &p2, parsed2, &mut last);

        assert_eq!(analyzer.total_dx, 5);
        assert_eq!(analyzer.total_dy, -5);
        assert_eq!(analyzer.total_wheel, 1);
        assert_eq!(analyzer.button_presses[0], 1);
        assert_eq!(analyzer.button_releases[0], 1);
        assert_eq!(analyzer.chatter_events, 1);

        let stats = analyzer.interval_report().unwrap();
        assert!((stats.p50_hz - 500.0).abs() < 0.1);
        assert_eq!(stats.inferred_tier_hz, 500);
        let (min_hold, _, _) = analyzer.hold_report().unwrap();
        assert!((min_hold - 2.0).abs() < 0.01);
    }

    #[test]
    fn interval_stats_computes_percentiles_and_jitter() {
        let stats = compute_interval_stats(&[1000, 1000, 1000, 2000]).unwrap();
        assert_eq!(stats.samples, 4);
        assert!((stats.p50_ms - 1.0).abs() < 0.001);
        assert!((stats.p99_ms - 2.0).abs() < 0.001);
        assert!(stats.jitter_std_ms > 0.3);
        assert_eq!(stats.inferred_tier_hz, 1000);
    }
}
