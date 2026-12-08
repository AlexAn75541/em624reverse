use super::{resolve_cli_executable, simple_time_hms, DeviceStatus, OsMouseSettings};
use crate::debug_log;
use crate::device::Em624Device;
use crate::protocol::decode_mouse_hid_report;
use anyhow::{bail, Result};
use hidapi::HidApi;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

pub fn trim_working_set() {
    #[cfg(target_env = "gnu")]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        unsafe {
            let _ = malloc_trim(0);
        }
    }
}

pub fn ensure_console_allocated() {}

pub fn spawn_debug_terminal(log_path: Option<&std::path::Path>) {
    let exe = resolve_cli_executable();
    let terminals = [
        ("x-terminal-emulator", "-e"),
        ("gnome-terminal", "--"),
        ("konsole", "-e"),
        ("xfce4-terminal", "-e"),
        ("alacritty", "-e"),
        ("xterm", "-e"),
    ];

    let mut spawned = false;
    for (term, exec_flag) in terminals {
        let mut cmd = std::process::Command::new(term);
        cmd.arg(exec_flag).arg(&exe).arg("log-viewer");
        if let Some(p) = log_path {
            cmd.arg("--log-file").arg(p);
        }
        if cmd.spawn().is_ok() {
            debug_log::trace("SEC_PROC", "spawned debug terminal via direct argv");
            spawned = true;
            break;
        }
    }
    if !spawned {
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("log-viewer");
        if let Some(p) = log_path {
            cmd.arg("--log-file").arg(p);
        }
        let _ = cmd.spawn();
        debug_log::trace(
            "SEC_PROC",
            "spawned headless debug log viewer via direct argv",
        );
    }
}

pub fn set_console_title(title: &str) {
    print!("\x1b]0;{}\x07", title);
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

fn has_cmd(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .is_ok_and(|o| o.status.success())
}

fn gnome_schema_present() -> bool {
    has_cmd("gsettings")
        && Command::new("gsettings")
            .args(["get", "org.gnome.desktop.peripherals.mouse", "speed"])
            .output()
            .is_ok_and(|o| o.status.success())
}

pub fn os_mouse_backend_status() -> &'static str {
    if gnome_schema_present() {
        "Linux GNOME gsettings (speed + accel-profile)"
    } else if std::env::var_os("DISPLAY").is_some() && has_cmd("xset") {
        "Linux X11 xset (acceleration only)"
    } else {
        "Linux: OS pointer speed unavailable in this session (hardware DPI works)"
    }
}

pub fn get_os_mouse_settings() -> OsMouseSettings {
    let mut settings = OsMouseSettings {
        pointer_speed: 10,
        enhance_precision: true,
        double_click_speed: 500,
        rolling_speed: 3,
        scroll_one_screen: false,
    };

    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.peripherals.mouse", "speed"])
        .output()
    {
        if out.status.success() {
            if let Ok(v) = String::from_utf8_lossy(&out.stdout).trim().parse::<f64>() {
                // Map -1.0..=1.0 -> Windows-like 1..=20
                settings.pointer_speed = ((v.clamp(-1.0, 1.0) + 1.0) * 9.5 + 1.0).round() as u32;
            }
        }
    }
    if let Ok(out) = Command::new("gsettings")
        .args([
            "get",
            "org.gnome.desktop.peripherals.mouse",
            "accel-profile",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            settings.enhance_precision = !text.contains("flat");
        }
    }
    debug_log::trace(
        "OS_MOUSE",
        &format!("linux get_os_mouse_settings={settings:?}"),
    );
    settings
}

pub fn apply_os_mouse_settings(settings: &OsMouseSettings) -> Result<()> {
    debug_log::log(
        "OS_MOUSE",
        &format!("linux apply_os_mouse_settings={settings:?}"),
    );
    if gnome_schema_present() {
        let gnome_speed = ((settings.pointer_speed.clamp(1, 20) as f64 - 1.0) / 9.5) - 1.0;
        let profile = if settings.enhance_precision {
            "default"
        } else {
            "flat"
        };
        let s1 = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.peripherals.mouse",
                "speed",
                &format!("{gnome_speed:.2}"),
            ])
            .status()?;
        let s2 = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.peripherals.mouse",
                "accel-profile",
                profile,
            ])
            .status()?;
        if s1.success() && s2.success() {
            debug_log::log(
                "OS_MOUSE",
                &format!("applied via gsettings speed={gnome_speed:.2} accel-profile={profile}"),
            );
            return Ok(());
        }
    }

    if std::env::var_os("DISPLAY").is_some() && has_cmd("xset") {
        let thresh = if settings.enhance_precision { "4" } else { "0" };
        let ratio = if settings.enhance_precision {
            format!("{}/10", settings.pointer_speed.clamp(1, 20))
        } else {
            "1/1".to_string()
        };
        let st = Command::new("xset").args(["m", &ratio, thresh]).status()?;
        if st.success() {
            debug_log::log("OS_MOUSE", &format!("applied via xset m {ratio} {thresh}"));
            return Ok(());
        }
    }

    debug_log::log(
        "OS_MOUSE",
        "no writable Linux desktop pointer backend (gsettings/xset); settings not applied to OS",
    );
    bail!(
        "OS pointer speed requires Windows, X11 (xset), or GNOME (gsettings); hardware DPI still works via EEPROM"
    )
}

pub fn start_device_monitor() -> Receiver<DeviceStatus> {
    let (tx, rx) = channel();
    thread::Builder::new()
        .name("em624-device-monitor-linux".to_string())
        .spawn(move || {
            let mut api = match HidApi::new() {
                Ok(a) => a,
                Err(_) => return,
            };

            let mut was_connected = false;
            if let Ok(dev) = Em624Device::find_candidate(&api) {
                was_connected = true;
                let _ = tx.send(DeviceStatus::Connected {
                    info: format!(
                        "E-DRA EM624 (VID 0x{:04x}, PID 0x{:04x})",
                        dev.vendor_id(),
                        dev.product_id()
                    ),
                    vid: dev.vendor_id(),
                    pid: dev.product_id(),
                });
            } else {
                let _ = tx.send(DeviceStatus::Disconnected);
            }

            loop {
                thread::sleep(Duration::from_millis(1000));
                let _ = api.refresh_devices();
                let is_connected = Em624Device::find_candidate(&api).is_ok();
                if is_connected != was_connected {
                    was_connected = is_connected;
                    if is_connected {
                        if let Ok(dev) = Em624Device::find_candidate(&api) {
                            if tx
                                .send(DeviceStatus::Connected {
                                    info: format!(
                                        "E-DRA EM624 (VID 0x{:04x}, PID 0x{:04x})",
                                        dev.vendor_id(),
                                        dev.product_id()
                                    ),
                                    vid: dev.vendor_id(),
                                    pid: dev.product_id(),
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                    } else if tx.send(DeviceStatus::Disconnected).is_err() {
                        break;
                    }
                }
            }
        })
        .expect("Failed to spawn Linux device monitor thread");

    rx
}

pub fn apply_window_sizing_restriction(
    free_resize: bool,
    min_w: u32,
    min_h: u32,
    scale_factor: f32,
) -> Result<()> {
    debug_log::trace(
        "WINDOW",
        &format!(
            "linux apply_window_sizing_restriction free={free_resize} min={min_w}x{min_h} sf={scale_factor:.2}"
        ),
    );
    Ok(())
}

pub fn set_native_window_size(client_w: u32, client_h: u32, scale_factor: f32) -> Result<()> {
    debug_log::trace(
        "WINDOW",
        &format!("linux set_native_window_size {client_w}x{client_h} sf={scale_factor:.2}"),
    );
    Ok(())
}

pub fn listen_raw_input(timeout: Option<u64>) -> Result<()> {
    let api = HidApi::new()?;
    let endpoints = Em624Device::open_input_endpoints(&api)?;

    println!("========================================================================");
    println!("  E-DRA EM624 HARDWARE INPUT EVENT SNIFFER & PROBED PACKET LISTENER (LINUX)");
    println!("  Listening to live USB HID Input Reports across all mouse interfaces...");
    println!("  Click physical buttons, roll wheel, or trigger macros. Press Ctrl+C to stop.");
    println!("========================================================================\n");

    for (idx, ep) in endpoints.iter().enumerate() {
        println!("  Endpoint [{}]: {}", idx + 1, ep.interface_name);
    }
    println!();

    let start = std::time::Instant::now();
    let mut buf = [0u8; 64];

    loop {
        if let Some(t) = timeout {
            if start.elapsed().as_secs() >= t {
                println!("Listening timeout reached ({} seconds). Exiting.", t);
                break;
            }
        }

        let mut received = false;
        for ep in &endpoints {
            if let Ok(len) = ep.device.read_timeout(&mut buf, 10) {
                if len > 0 {
                    received = true;
                    let ts = simple_time_hms();
                    let hex_slice = &buf[..len];
                    print!(
                        "[{}] [{}] RAW [{}B]: {:02X?}",
                        ts, ep.interface_name, len, hex_slice
                    );

                    if ep.interface_name.contains("MI_00") {
                        if let Some((btn_mask, dx, dy, wheel)) = decode_mouse_hid_report(hex_slice)
                        {
                            let mut pressed = Vec::new();
                            if (btn_mask & 0x01) != 0 {
                                pressed.push("Left");
                            }
                            if (btn_mask & 0x02) != 0 {
                                pressed.push("Right");
                            }
                            if (btn_mask & 0x04) != 0 {
                                pressed.push("Middle");
                            }
                            if (btn_mask & 0x08) != 0 {
                                pressed.push("Side1(Fwd)");
                            }
                            if (btn_mask & 0x10) != 0 {
                                pressed.push("Side2(Back)");
                            }

                            print!(
                                " -> Buttons: [{}] | dX: {:6}, dY: {:6}, Wheel: {:4}",
                                if pressed.is_empty() {
                                    "None".to_string()
                                } else {
                                    pressed.join("+")
                                },
                                dx,
                                dy,
                                wheel
                            );
                        }
                    } else if ep.interface_name.contains("Col04") && len >= 4 && buf[0] == 0x42 {
                        print!(
                            " -> Vendor Input 0x42: {:02x} {:02x} {:02x}",
                            buf[1], buf[2], buf[3]
                        );
                    } else if ep.interface_name.contains("Col01") && len >= 2 {
                        print!(
                            " -> Keyboard Modifier: 0x{:02x}, Key: 0x{:02x}",
                            buf[0], buf[1]
                        );
                    } else if ep.interface_name.contains("Col02") && len >= 2 {
                        print!(" -> Consumer/Media Usage: 0x{:02x}{:02x}", buf[1], buf[0]);
                    }

                    println!();
                }
            }
        }

        if !received {
            thread::sleep(Duration::from_millis(5));
        }
    }

    Ok(())
}
