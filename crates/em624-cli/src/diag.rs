#[cfg(windows)]
use crate::raw_windows;
use anyhow::{bail, Context, Result};
use clap::Subcommand;
use em624_driver::protocol::{
    append_chunk, diff_profiles, hz_stats, inspect_summary, motion, simulate_side_buttons,
    summarize_regions, CHIP_ID_CMD, COMMIT_0E_CMD, MAGIC, PID, PROFILE_SIZE, READ_PROFILE, VID,
};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Subcommand)]
pub enum DiagCommands {
    /// List attached EM624 HID interfaces (1BCF:08B8)
    List,
    /// Probe chip ID and read active 2048-byte EEPROM into a new .em624 file
    Probe {
        /// Destination .em624 file (must not already exist)
        out: PathBuf,
    },
    /// Inspect any 2048-byte .bin or .em624 profile file
    Inspect {
        /// Profile file path
        file: PathBuf,
    },
    /// Byte-level and region diff between two 2048-byte profiles
    Diff { left: PathBuf, right: PathBuf },
    /// Offline side-button simulation on a 2048-byte profile (no hardware I/O)
    SimulateButtons { file: PathBuf },
    /// Capture raw HID motion/vendor packets for N seconds into a new .csv file
    Capture {
        /// Capture duration in seconds (1..=600)
        seconds: u64,
        /// Output .csv path (must not already exist)
        out: PathBuf,
    },
    /// Run full non-destructive hardware + reference-profile diagnostic suite
    Suite {
        /// Optional output directory for saving probe_live.em624
        out_dir: Option<PathBuf>,
    },
    /// Send stock post-stream commit report (0x40 0x0E) to observe MCU effect
    TestCommit0e,
}

pub fn run_diag(cmd: DiagCommands) -> Result<()> {
    match cmd {
        DiagCommands::Inspect { file } => {
            let bytes = fs::read(&file)?;
            let summary = inspect_summary(&bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
            println!("{}: {}", file.display(), summary);
            Ok(())
        }
        DiagCommands::SimulateButtons { file } => {
            let mut bytes = Vec::with_capacity(PROFILE_SIZE + 1);
            fs::File::open(&file)?
                .take((PROFILE_SIZE + 1) as u64)
                .read_to_end(&mut bytes)?;
            println!(
                "{}",
                simulate_side_buttons(&bytes).map_err(|e| anyhow::anyhow!("{e}"))?
            );
            Ok(())
        }
        DiagCommands::Diff { left, right } => diff_files(&left, &right),
        other => {
            let api = HidApi::new()?;
            match other {
                DiagCommands::List => {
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
                        bail!("No EM624 found");
                    }
                    Ok(())
                }
                DiagCommands::Probe { out } => probe(&api, &out),
                DiagCommands::Capture { seconds, out } => {
                    if !(1..=600).contains(&seconds) {
                        bail!("Duration must be 1..=600 seconds");
                    }
                    capture(&api, Duration::from_secs(seconds), &out)
                }
                DiagCommands::Suite { out_dir } => run_suite(&api, out_dir.as_deref()),
                DiagCommands::TestCommit0e => {
                    let vendor = api.open_path(&select(&api, 1, 0xff00, 1)?)?;
                    vendor.send_feature_report(&COMMIT_0E_CMD)?;
                    println!("Sent 40 0E 00 00 00 00 00 00 to MI_01:Col04 OK.");
                    Ok(())
                }
                _ => unreachable!(),
            }
        }
    }
}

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
        .with_context(|| format!("No EM624 interface {interface}, usage {page:04x}:{usage:04x}"))?;
    if paths.any(|other| other != first) {
        bail!("Multiple EM624 devices match; connect only one");
    }
    Ok(first.to_owned())
}

fn new_file(path: &Path, extension: &str) -> Result<BufWriter<std::fs::File>> {
    if path.extension().and_then(|v| v.to_str()) != Some(extension) {
        bail!("Output requires .{extension}");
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
        append_chunk(&mut profile, &report[..received.min(report.len())])
            .map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    if profile[..4] != MAGIC {
        bail!("Unexpected profile signature; no file saved");
    }
    Ok(profile)
}

fn read_chip_id(vendor: &HidDevice) -> Result<[u8; 8]> {
    vendor.send_feature_report(&CHIP_ID_CMD)?;
    let mut report = [0; 8];
    report[0] = 0x41;
    let received = vendor.get_feature_report(&mut report)?;
    if received < 4 {
        bail!("Short chip ID response");
    }
    Ok(report)
}

fn probe(api: &HidApi, path: &Path) -> Result<()> {
    let vendor = api.open_path(&select(api, 1, 0xff00, 1)?)?;
    let chip = read_chip_id(&vendor)?;
    let profile = read_eeprom(&vendor)?;
    let mut out = new_file(path, "em624")?;
    out.write_all(&profile)?;
    out.flush()?;
    println!("Chip ID (0x40 0x0D -> 0x41): {:02x?}", &chip[..4]);
    println!(
        "Saved 2048 bytes to {}; {}",
        path.display(),
        inspect_summary(&profile).map_err(|e| anyhow::anyhow!("{e}"))?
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
    log: BufWriter<std::fs::File>,
}

impl Capture {
    fn new(path: &Path) -> Result<Self> {
        let mut log = new_file(path, "csv")?;
        writeln!(log, "elapsed_us,dt_us,source,data_hex,buttons,dx,dy,wheel")?;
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
        writeln!(
            self.log,
            "{},{dt_us},{source},{},{buttons:02x},{dx},{dy},{wheel}",
            now.duration_since(self.started).as_micros(),
            self.last
        )?;
        Ok(())
    }

    #[cfg(windows)]
    pub fn buttons(&self) -> u8 {
        self.buttons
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

fn capture(api: &HidApi, duration: Duration, log: &Path) -> Result<()> {
    let vendor = api.open_path(&select(api, 1, 0xff00, 1)?)?;
    #[cfg(not(windows))]
    let mouse = api.open_path(&select(api, 0, 1, 2)?)?;
    #[cfg(windows)]
    let mouse = raw_windows::Mouse::open(select(api, 0, 1, 2)?)?;
    let mut state = Capture::new(log)?;
    while state.started.elapsed() < duration {
        #[cfg(not(windows))]
        input(&mouse, &mut state, "mouse-hid")?;
        #[cfg(windows)]
        mouse.drain(&mut state)?;
        input(&vendor, &mut state, "vendor-42")?;
        std::thread::sleep(Duration::from_micros(500));
    }
    state.log.flush()?;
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

fn diff_files(left_path: &Path, right_path: &Path) -> Result<()> {
    let left = fs::read(left_path)?;
    let right = fs::read(right_path)?;
    let diffs = diff_profiles(&left, &right).map_err(|e| anyhow::anyhow!("{e}"))?;
    println!(
        "{} vs {}: {} differing bytes",
        left_path.display(),
        right_path.display(),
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

fn run_suite(api: &HidApi, out_dir: Option<&Path>) -> Result<()> {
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
                inspect_summary(&profile).map_err(|e| anyhow::anyhow!("{e}"))?
            );
            if let Some(dir) = out_dir {
                fs::create_dir_all(dir)?;
                let dest = dir.join("probe_live.em624");
                let mut out = new_file(&dest, "em624")?;
                out.write_all(&profile)?;
                out.flush()?;
                println!("  saved_probe: {}", dest.display());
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
            println!(
                "  ref {}: {}",
                bin.display(),
                inspect_summary(&bytes).map_err(|e| anyhow::anyhow!("{e}"))?
            );
        }
    }
    println!("  protocol_status: Fire Key (0x0124..0x012C), Live Mode Reload (0x00A4 <- 0x0F -> mode), LED Commit (0x40 0x01 0x07 0xB4 0x30), and Macro Slot 0x10 offsets implemented; LOD & angle snapping absent in stock EXE");
    Ok(())
}
