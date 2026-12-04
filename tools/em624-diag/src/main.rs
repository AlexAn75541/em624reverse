mod protocol;
#[cfg(windows)]
mod raw_windows;

use font8x8::{BASIC_FONTS, UnicodeFonts};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use minifb::{Key, Window, WindowOptions};
use protocol::{
    CHIP_ID_CMD, MAGIC, PID, PROFILE_SIZE, READ_PROFILE, VID, append_chunk, diff_profiles,
    hz_stats, inspect_summary, motion, simulate_side_buttons, summarize_regions,
};
use std::{
    error::Error,
    ffi::CString,
    fs::{self, OpenOptions},
    io::{self, BufWriter, Read, Write},
    path::Path,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const WIDTH: usize = 640;
const HEIGHT: usize = 360;
const HELP: &str = "em624-diag [window [new.csv] | capture <seconds> <new.csv> | list | probe <new.em624> | inspect <file> | simulate-buttons <file> | diff <a_file> <b_file> | suite [out_dir] | --help]";

fn devices(api: &HidApi) -> impl Iterator<Item = &DeviceInfo> {
    api.device_list()
        .filter(|d| d.vendor_id() == VID && d.product_id() == PID)
}

fn select(api: &HidApi, interface: i32, page: u16, usage: u16) -> Result<CString> {
    let mut paths = devices(api)
        .filter(|d| {
            d.interface_number() == interface && d.usage_page() == page && d.usage() == usage
        })
        .map(|d| d.path());
    let first = paths
        .next()
        .ok_or_else(|| format!("No EM624 interface {interface}, usage {page:04x}:{usage:04x}"))?;
    if paths.any(|other| other != first) {
        return Err("Multiple EM624 devices match; connect only one".into());
    }
    Ok(first.to_owned())
}

fn new_file(path: &str, extension: &str) -> Result<BufWriter<std::fs::File>> {
    if Path::new(path).extension().and_then(|v| v.to_str()) != Some(extension) {
        return Err(format!("Output requires .{extension}").into());
    }
    Ok(BufWriter::new(
        OpenOptions::new().write(true).create_new(true).open(path)?,
    ))
}

fn read_eeprom(vendor: &HidDevice) -> Result<Vec<u8>> {
    let mut profile = Vec::with_capacity(PROFILE_SIZE);
    vendor.send_feature_report(&READ_PROFILE)?;
    while profile.len() < PROFILE_SIZE {
        let mut report = [0; 8];
        report[0] = 0x41;
        let received = vendor.get_feature_report(&mut report)?;
        append_chunk(&mut profile, &report[..received.min(report.len())])?;
    }
    if profile[..4] != MAGIC {
        return Err("Unexpected profile signature; no file saved".into());
    }
    Ok(profile)
}

fn read_chip_id(vendor: &HidDevice) -> Result<[u8; 8]> {
    vendor.send_feature_report(&CHIP_ID_CMD)?;
    let mut report = [0; 8];
    report[0] = 0x41;
    let received = vendor.get_feature_report(&mut report)?;
    if received < 4 {
        return Err("Short chip ID response".into());
    }
    Ok(report)
}

fn probe(api: &HidApi, path: &str) -> Result<()> {
    let vendor = api.open_path(&select(api, 1, 0xff00, 1)?)?;
    let chip = read_chip_id(&vendor)?;
    let profile = read_eeprom(&vendor)?;
    let mut out = new_file(path, "em624")?;
    out.write_all(&profile)?;
    out.flush()?;
    println!("Chip ID (0x40 0x0D -> 0x41): {:02x?}", &chip[..4]);
    println!("Saved 2048 bytes to {path}; {}", inspect_summary(&profile)?);
    println!(
        "LOD and angle snapping: absent in stock EM624 Mouse.exe static analysis; Fire Key and live mode switching remain unverified on hardware"
    );
    Ok(())
}

pub struct Capture {
    started: Instant,
    last_motion: Option<Instant>,
    intervals_us: Vec<u64>,
    count: u64,
    vendor_42_count: u64,
    x: i64,
    y: i64,
    distance: f64,
    buttons: u8,
    wheel: i32,
    last: String,
    log: Option<BufWriter<std::fs::File>>,
}

impl Capture {
    fn new(path: Option<&str>) -> Result<Self> {
        let mut log = path.map(|name| new_file(name, "csv")).transpose()?;
        if let Some(log) = &mut log {
            writeln!(log, "elapsed_us,dt_us,source,data_hex,buttons,dx,dy,wheel")?;
        }
        Ok(Self {
            started: Instant::now(),
            last_motion: None,
            intervals_us: Vec::with_capacity(4096),
            count: 0,
            vendor_42_count: 0,
            x: 0,
            y: 0,
            distance: 0.0,
            buttons: 0,
            wheel: 0,
            last: String::new(),
            log,
        })
    }

    pub fn packet(
        &mut self,
        source: &str,
        bytes: &[u8],
        motion_data: Option<(u8, i32, i32, i32)>,
    ) -> io::Result<()> {
        use std::fmt::Write as _;
        let now = Instant::now();
        self.last.clear();
        for byte in bytes {
            let _ = write!(self.last, "{byte:02x}");
        }
        let mut dt_us = 0u64;
        let (buttons, dx, dy, wheel) = motion_data.unwrap_or((self.buttons, 0, 0, 0));
        if motion_data.is_some() {
            if let Some(prev) = self.last_motion {
                dt_us = now.duration_since(prev).as_micros() as u64;
                if self.intervals_us.len() < 100_000 {
                    self.intervals_us.push(dt_us);
                }
            }
            self.last_motion = Some(now);
            self.count += 1;
            self.buttons = buttons;
            self.x = self.x.saturating_add(i64::from(dx));
            self.y = self.y.saturating_add(i64::from(dy));
            self.wheel = self.wheel.saturating_add(wheel);
            self.distance += f64::from(dx).hypot(f64::from(dy));
        } else if source == "vendor-42" {
            self.vendor_42_count += 1;
        }
        if let Some(log) = &mut self.log {
            writeln!(
                log,
                "{},{dt_us},{source},{},{buttons:02x},{dx},{dy},{wheel}",
                now.duration_since(self.started).as_micros(),
                self.last
            )?;
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn buttons(&self) -> u8 {
        self.buttons
    }

    fn reset(&mut self) {
        self.started = Instant::now();
        self.last_motion = None;
        self.intervals_us.clear();
        self.count = 0;
        self.vendor_42_count = 0;
        self.x = 0;
        self.y = 0;
        self.distance = 0.0;
        self.wheel = 0;
    }

    fn summary(&self) -> String {
        let wall_hz = self.count as f64 / self.started.elapsed().as_secs_f64().max(0.001);
        match hz_stats(&self.intervals_us) {
            Some((mean, p50, p95, max)) => {
                format!(
                    "{} pkts | mean {mean:.0}Hz p50 {p50:.0}Hz p95 {p95:.0}Hz max {max:.0}Hz (wall {wall_hz:.1}Hz)",
                    self.count
                )
            }
            None => format!(
                "{} pkts | waiting for motion (wall {wall_hz:.1}Hz)",
                self.count
            ),
        }
    }
}

fn text(frame: &mut [u32], x: usize, y: usize, color: u32, message: &str) {
    for (i, ch) in message
        .chars()
        .take((WIDTH.saturating_sub(x)) / 8)
        .enumerate()
    {
        if let Some(glyph) = BASIC_FONTS.get(ch) {
            for (dy, row) in glyph.into_iter().enumerate() {
                for dx in 0..8 {
                    if row & (1 << dx) != 0 {
                        frame[(y + dy) * WIDTH + x + i * 8 + dx] = color;
                    }
                }
            }
        }
    }
}

fn input(device: &HidDevice, state: &mut Capture, source: &str) -> Result<()> {
    let mut report = [0; 64];
    for _ in 0..64 {
        let len = device.read_timeout(&mut report, 0)?;
        if len == 0 {
            break;
        }
        let bytes = &report[..len];
        if source == "mouse-hid" {
            let parsed = motion(bytes).map(|(b, x, y, w)| (b, x.into(), y.into(), w.into()));
            state.packet(source, bytes, parsed)?;
        } else if bytes.len() == 4 && bytes[0] == 0x42 {
            state.packet(source, bytes, None)?;
        }
    }
    Ok(())
}

fn capture(api: &HidApi, duration: Option<Duration>, log: Option<&str>) -> Result<()> {
    let mut hw_note: Option<String> = None;
    let vendor = match select(api, 1, 0xff00, 1).and_then(|p| api.open_path(&p).map_err(Into::into))
    {
        Ok(dev) => Some(dev),
        Err(err) if duration.is_none() => {
            hw_note = Some(format!("vendor HID unavailable: {err}"));
            None
        }
        Err(err) => return Err(err),
    };
    #[cfg(target_os = "linux")]
    let mouse = match select(api, 0, 1, 2).and_then(|p| api.open_path(&p).map_err(Into::into)) {
        Ok(dev) => Some(dev),
        Err(err) if duration.is_none() => {
            hw_note.get_or_insert_with(|| format!("mouse HID unavailable: {err}"));
            None
        }
        Err(err) => return Err(err),
    };
    #[cfg(windows)]
    let mouse = Some(raw_windows::Mouse::open(select(api, 0, 1, 2)?)?);
    let mut window = duration
        .is_none()
        .then(|| {
            Window::new(
                "EM624 Diagnostics [UNFINISHED]",
                WIDTH,
                HEIGHT,
                WindowOptions::default(),
            )
        })
        .transpose()?;
    if let Some(window) = &mut window {
        window.set_target_fps(0);
    }
    let mut frame = window.as_ref().map(|_| vec![0; WIDTH * HEIGHT]);
    let mut state = Capture::new(log)?;
    let mut last_frame = Instant::now();
    while duration.is_none_or(|limit| state.started.elapsed() < limit) {
        #[cfg(target_os = "linux")]
        if let Some(mouse) = &mouse {
            input(mouse, &mut state, "mouse-hid")?;
        }
        #[cfg(windows)]
        if let Some(mouse) = &mouse {
            mouse.drain(&mut state)?;
        }
        if let Some(vendor) = &vendor {
            input(vendor, &mut state, "vendor-42")?;
        }
        if let (Some(window), Some(frame)) = (&mut window, &mut frame) {
            if !window.is_open() || window.is_key_down(Key::Escape) {
                break;
            }
            if window.is_key_pressed(Key::R, minifb::KeyRepeat::No) {
                state.reset();
            }
            if last_frame.elapsed() >= Duration::from_millis(16) {
                frame.fill(0x15191f);
                text(
                    frame,
                    16,
                    16,
                    0xeeeeee,
                    "EM624 ONLY (1BCF:08B8) - Raw 1:1 Diagnostics [UNFINISHED]",
                );
                let status_line = hw_note.clone().unwrap_or_else(|| state.summary());
                text(frame, 16, 36, 0x88ffbb, &status_line);
                text(
                    frame,
                    16,
                    54,
                    0xcccccc,
                    &format!(
                        "X={} Y={} dist={:.0}px btn=0x{:02x} whl={} v42={}",
                        state.x,
                        state.y,
                        state.distance,
                        state.buttons,
                        state.wheel,
                        state.vendor_42_count
                    ),
                );
                text(
                    frame,
                    16,
                    72,
                    0x99aabb,
                    &format!("last raw: {}", state.last),
                );
                text(
                    frame,
                    16,
                    334,
                    0x8899aa,
                    "1 count = 1 px (wraps). [R] reset  [Esc] close. No writes.",
                );
                let px = (state.x + (WIDTH / 2) as i64).rem_euclid(WIDTH as i64) as usize;
                let py = state.y.rem_euclid(220) as usize + 96;
                for d in -3isize..=3 {
                    let cx = (px as isize + d).clamp(0, (WIDTH - 1) as isize) as usize;
                    let cy = (py as isize + d).clamp(96, 315) as usize;
                    frame[py * WIDTH + cx] = 0x88ffbb;
                    frame[cy * WIDTH + px] = 0x88ffbb;
                }
                window.update_with_buffer(frame, WIDTH, HEIGHT)?;
                last_frame = Instant::now();
            }
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    if let Some(log) = &mut state.log {
        log.flush()?;
    }
    println!(
        "{}; X={} Y={} dist={:.1} wheel={} vendor42={}",
        state.summary(),
        state.x,
        state.y,
        state.distance,
        state.wheel,
        state.vendor_42_count
    );
    Ok(())
}

fn inspect_file(path: &str) -> Result<()> {
    let bytes = fs::read(path)?;
    println!("{path}: {}", inspect_summary(&bytes)?);
    Ok(())
}

fn diff_files(left_path: &str, right_path: &str) -> Result<()> {
    let left = fs::read(left_path)?;
    let right = fs::read(right_path)?;
    let diffs = diff_profiles(&left, &right)?;
    println!(
        "{} vs {}: {} differing bytes",
        left_path,
        right_path,
        diffs.len()
    );
    for (label, count) in summarize_regions(&diffs) {
        println!("  region {label}: {count} bytes");
    }
    for (off, lv, rv, label) in diffs.iter().take(32) {
        println!("  0x{off:04x} ({label}): 0x{lv:02x} -> 0x{rv:02x}");
    }
    if diffs.len() > 32 {
        println!("  ... ({} more)", diffs.len() - 32);
    }
    Ok(())
}

fn run_suite(api: &HidApi, out_dir: Option<&str>) -> Result<()> {
    let all_em624: Vec<_> = devices(api).collect();
    let other_hid = api.device_list().count().saturating_sub(all_em624.len());
    println!(
        "suite: em624_interfaces={} non_em624_ignored={other_hid}",
        all_em624.len()
    );
    for d in &all_em624 {
        println!(
            "  1bcf:08b8 if={} usage={:04x}:{:04x} path={}",
            d.interface_number(),
            d.usage_page(),
            d.usage(),
            d.path().to_string_lossy()
        );
    }
    match select(api, 1, 0xff00, 1).and_then(|p| api.open_path(&p).map_err(Into::into)) {
        Ok(vendor) => {
            let chip = read_chip_id(&vendor)?;
            let profile = read_eeprom(&vendor)?;
            println!(
                "  hardware_probe: OK chip_id={:02x?} {}",
                &chip[..4],
                inspect_summary(&profile)?
            );
            if let Some(dir) = out_dir {
                fs::create_dir_all(dir)?;
                let dest = Path::new(dir).join("probe_live.em624");
                let dest_str = dest.to_string_lossy();
                let mut out = new_file(&dest_str, "em624")?;
                out.write_all(&profile)?;
                out.flush()?;
                println!("  saved_probe: {dest_str}");
            }
        }
        Err(err) => println!("  hardware_probe: UNAVAILABLE ({err})"),
    }
    if Path::new("exampleProfiles").is_dir() {
        let mut bins: Vec<_> = fs::read_dir("exampleProfiles")?
            .filter_map(std::result::Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bin"))
            .collect();
        bins.sort();
        for bin in bins {
            let bytes = fs::read(&bin)?;
            println!("  ref {}: {}", bin.display(), inspect_summary(&bytes)?);
        }
    }
    println!(
        "  unfinished_features_status: Fire Key (0x0122..0x012d candidate) & Live Mode Switch (0x00a4/a8/aa) unverified on hardware; LOD & angle snapping absent in stock EXE"
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if matches!(args.as_slice(), ["--help"] | ["-h"]) {
        println!("{HELP}");
        return Ok(());
    }
    match args.as_slice() {
        ["inspect", path] => inspect_file(path),
        ["simulate-buttons", path] => {
            let mut bytes = Vec::with_capacity(PROFILE_SIZE + 1);
            fs::File::open(path)?
                .take((PROFILE_SIZE + 1) as u64)
                .read_to_end(&mut bytes)?;
            println!("{}", simulate_side_buttons(&bytes)?);
            Ok(())
        }
        ["diff", left, right] => diff_files(left, right),
        _ => {
            let api = HidApi::new()?;
            match args.as_slice() {
                [] | ["window"] => capture(&api, None, None),
                ["window", log] => capture(&api, None, Some(log)),
                ["capture", seconds, log] => {
                    let seconds: u64 = seconds.parse()?;
                    if !(1..=600).contains(&seconds) {
                        return Err("Duration must be 1..=600 seconds".into());
                    }
                    capture(&api, Some(Duration::from_secs(seconds)), Some(log))
                }
                ["probe", path] => probe(&api, path),
                ["suite"] => run_suite(&api, None),
                ["suite", out_dir] => run_suite(&api, Some(out_dir)),
                ["list"] => {
                    let mut found = false;
                    for d in devices(&api) {
                        found = true;
                        println!(
                            "1bcf:08b8 interface={} usage={:04x}:{:04x} {}",
                            d.interface_number(),
                            d.usage_page(),
                            d.usage(),
                            d.path().to_string_lossy()
                        );
                    }
                    if !found {
                        return Err("No EM624 found".into());
                    }
                    Ok(())
                }
                _ => Err(HELP.into()),
            }
        }
    }
}
