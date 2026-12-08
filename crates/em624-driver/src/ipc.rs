use crate::debug_log;
use crate::device::{list_hid_devices, Em624Device, HidDeviceSummary};
use crate::profile::{MouseProfile, PROFILE_MAGIC, PROFILE_SIZE};
use anyhow::{bail, Context, Result};
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAX_IPC_LINE_BYTES: usize = 64 * 1024;

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
) -> std::io::Result<Option<String>> {
    let mut limited = reader.take((max_bytes + 1) as u64);
    let mut line = String::new();
    let n = limited.read_line(&mut line)?;
    if n == 0 {
        return Ok(None);
    }
    if line.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "IPC frame exceeds maximum allowed size",
        ));
    }
    Ok(Some(line))
}

fn validate_profile_payload(kind: &str, raw: &[u8]) -> Result<()> {
    if raw.len() != PROFILE_SIZE || raw[0..4] != PROFILE_MAGIC {
        debug_log::log(
            "SEC_IPC",
            &format!(
                "rejected {kind} payload: len={} magic={:02x?}",
                raw.len(),
                &raw[..raw.len().min(4)]
            ),
        );
        bail!("Invalid {kind} profile payload");
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverStatusInfo {
    pub version: String,
    pub transport: String,
    pub device_connected: bool,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum IpcRequest {
    Ping,
    Status,
    ListDevices,
    ReadChipId {
        vid: Option<u16>,
        pid: Option<u16>,
    },
    ReadProfile {
        vid: Option<u16>,
        pid: Option<u16>,
    },
    WriteProfile {
        raw: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    SyncLed {
        raw: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    SyncKeybinds {
        raw: Vec<u8>,
        include_macros: bool,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    SyncDpi {
        raw: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    SwitchMode {
        sector1: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    WriteRegisters3b {
        start_addr: u16,
        data: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    FixOrientation {
        vid: Option<u16>,
        pid: Option<u16>,
    },
    ResetUsb,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum IpcResponse {
    Pong { version: String },
    Status(DriverStatusInfo),
    Devices(Vec<HidDeviceSummary>),
    ChipId(Vec<u8>),
    Profile(Vec<u8>),
    Ok(String),
    Err(String),
}

pub fn default_ipc_endpoint() -> PathBuf {
    #[cfg(unix)]
    {
        if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
            let trimmed = runtime.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("em624-driver.sock");
            }
        }
        let uid = unsafe { libc::geteuid() };
        PathBuf::from(format!("/tmp/em624-driver-{}.sock", uid))
    }
    #[cfg(windows)]
    {
        PathBuf::from(r"\\.\pipe\em624-driver")
    }
}

fn open_device(vid: Option<u16>, pid: Option<u16>) -> Result<Em624Device> {
    let api = HidApi::new().context("Failed to initialize HID API")?;
    match (vid, pid) {
        (Some(v), Some(p)) => Em624Device::open_vid_pid(&api, v, p),
        _ => Em624Device::open_auto(&api),
    }
}

fn req_name(req: &IpcRequest) -> &'static str {
    match req {
        IpcRequest::Ping => "Ping",
        IpcRequest::Status => "Status",
        IpcRequest::ListDevices => "ListDevices",
        IpcRequest::ReadChipId { .. } => "ReadChipId",
        IpcRequest::ReadProfile { .. } => "ReadProfile",
        IpcRequest::WriteProfile { .. } => "WriteProfile",
        IpcRequest::SyncLed { .. } => "SyncLed",
        IpcRequest::SyncKeybinds { .. } => "SyncKeybinds",
        IpcRequest::SyncDpi { .. } => "SyncDpi",
        IpcRequest::SwitchMode { .. } => "SwitchMode",
        IpcRequest::WriteRegisters3b { .. } => "WriteRegisters3b",
        IpcRequest::FixOrientation { .. } => "FixOrientation",
        IpcRequest::ResetUsb => "ResetUsb",
    }
}

pub fn execute_direct_request(req: IpcRequest) -> IpcResponse {
    let name = req_name(&req);
    let started = std::time::Instant::now();
    debug_log::trace("DRV_EXEC", &format!("dispatching {name}"));
    match handle_request_inner(req) {
        Ok(resp) => {
            debug_log::trace(
                "DRV_EXEC",
                &format!("finished {name} in {}ms", started.elapsed().as_millis()),
            );
            resp
        }
        Err(err) => {
            let msg = format!("{err:#}");
            debug_log::log("DRV_ERR", &format!("{name} failed: {msg}"));
            IpcResponse::Err(msg)
        }
    }
}

fn handle_request_inner(req: IpcRequest) -> Result<IpcResponse> {
    match req {
        IpcRequest::Ping => Ok(IpcResponse::Pong {
            version: env!("CARGO_PKG_VERSION").to_string(),
        }),
        IpcRequest::Status => {
            let api = HidApi::new()?;
            let found = Em624Device::find_candidate(&api).ok();
            Ok(IpcResponse::Status(DriverStatusInfo {
                version: env!("CARGO_PKG_VERSION").to_string(),
                transport: "OS Local IPC".to_string(),
                device_connected: found.is_some(),
                vid: found.map(|d| d.vendor_id()),
                pid: found.map(|d| d.product_id()),
            }))
        }
        IpcRequest::ListDevices => {
            let api = HidApi::new()?;
            Ok(IpcResponse::Devices(list_hid_devices(&api)))
        }
        IpcRequest::ReadChipId { vid, pid } => {
            let dev = open_device(vid, pid)?;
            let id = dev.read_chip_id()?;
            Ok(IpcResponse::ChipId(id.to_vec()))
        }
        IpcRequest::ReadProfile { vid, pid } => {
            let dev = open_device(vid, pid)?;
            let data = dev.read_profile()?;
            Ok(IpcResponse::Profile(data))
        }
        IpcRequest::WriteProfile { raw, vid, pid } => {
            validate_profile_payload("WriteProfile", &raw)?;
            let dev = open_device(vid, pid)?;
            dev.write_profile(&raw)?;
            Ok(IpcResponse::Ok("Profile written to mouse".to_string()))
        }
        IpcRequest::SyncLed { raw, vid, pid } => {
            validate_profile_payload("SyncLed", &raw)?;
            let dev = open_device(vid, pid)?;
            dev.sync_led_lighting(&raw)?;
            Ok(IpcResponse::Ok("LED lighting synced".to_string()))
        }
        IpcRequest::SyncKeybinds {
            raw,
            include_macros,
            vid,
            pid,
        } => {
            validate_profile_payload("SyncKeybinds", &raw)?;
            let dev = open_device(vid, pid)?;
            dev.sync_keybinds_live(&raw, include_macros)?;
            Ok(IpcResponse::Ok("Keybinds synced live".to_string()))
        }
        IpcRequest::SyncDpi { raw, vid, pid } => {
            validate_profile_payload("SyncDpi", &raw)?;
            let dev = open_device(vid, pid)?;
            dev.sync_dpi_live(&raw)?;
            Ok(IpcResponse::Ok("DPI stages synced live".to_string()))
        }
        IpcRequest::SwitchMode { sector1, vid, pid } => {
            if sector1.len() != 28 {
                debug_log::log(
                    "SEC_IPC",
                    &format!("rejected SwitchMode payload: len={}", sector1.len()),
                );
                bail!("Invalid SwitchMode payload length: {}", sector1.len());
            }
            let dev = open_device(vid, pid)?;
            dev.switch_mode_live(&sector1)?;
            Ok(IpcResponse::Ok("Mode switched live".to_string()))
        }
        IpcRequest::WriteRegisters3b {
            start_addr,
            data,
            vid,
            pid,
        } => {
            if data.is_empty() || usize::from(start_addr).saturating_add(data.len()) > PROFILE_SIZE
            {
                debug_log::log(
                    "SEC_IPC",
                    &format!(
                        "rejected WriteRegisters3b bounds: start=0x{start_addr:04x} len={}",
                        data.len()
                    ),
                );
                bail!("Invalid WriteRegisters3b bounds");
            }
            let dev = open_device(vid, pid)?;
            dev.write_registers_3b(start_addr, &data)?;
            Ok(IpcResponse::Ok("Registers written".to_string()))
        }
        IpcRequest::FixOrientation { vid, pid } => {
            let dev = open_device(vid, pid)?;
            let data = dev.read_profile()?;
            let mut profile = MouseProfile::from_bytes(&data)?;
            profile.raw[0x0005] = 0x0f;
            profile.raw[0x0006] = 0x7f;
            profile.raw[0x0007] = 0x7f;
            profile.raw[0x0008] = 0xaf;
            profile.apply_safe_profile();
            dev.write_profile(&profile.raw)?;
            Ok(IpcResponse::Ok(
                "Sensor orientation restored to 180 deg (0x7F)".to_string(),
            ))
        }
        IpcRequest::ResetUsb => {
            crate::usb_reset::soft_replug_current_device()?;
            Ok(IpcResponse::Ok(
                "EM624 USB soft-replug completed".to_string(),
            ))
        }
    }
}

fn process_line<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    lock: &Arc<Mutex<()>>,
) -> Result<()> {
    let line = match read_bounded_line(reader, MAX_IPC_LINE_BYTES) {
        Ok(Some(line)) => line,
        Ok(None) => return Ok(()),
        Err(e) => {
            debug_log::log(
                "SEC_IPC",
                &format!("rejected malformed/oversized IPC frame: {e}"),
            );
            let resp = IpcResponse::Err(format!("Invalid IPC request: {e}"));
            let encoded = serde_json::to_string(&resp)?;
            writer.write_all(encoded.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
            return Ok(());
        }
    };
    let resp = match serde_json::from_str::<IpcRequest>(line.trim()) {
        Ok(req) => {
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            execute_direct_request(req)
        }
        Err(e) => {
            debug_log::log("SEC_IPC", &format!("rejected invalid IPC JSON: {e}"));
            IpcResponse::Err(format!("Invalid IPC request: {e}"))
        }
    };
    let encoded = serde_json::to_string(&resp)?;
    writer.write_all(encoded.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

#[cfg(unix)]
pub fn send_ipc_request(endpoint: &Path, req: &IpcRequest) -> std::io::Result<IpcResponse> {
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let mut stream = UnixStream::connect(endpoint)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let encoded = serde_json::to_string(req)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    stream.write_all(encoded.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let line = read_bounded_line(&mut reader, MAX_IPC_LINE_BYTES)?.unwrap_or_default();
    serde_json::from_str(line.trim())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

#[cfg(unix)]
pub fn serve_ipc(endpoint: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    if let Some(parent) = endpoint.parent() {
        if !parent.as_os_str().is_empty() {
            let existed = parent.exists();
            let _ = std::fs::create_dir_all(parent);
            if !existed {
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
    }
    if let Ok(meta) = std::fs::symlink_metadata(endpoint) {
        if meta.file_type().is_symlink() || meta.is_dir() {
            debug_log::log(
                "SEC_IPC",
                &format!("refused unsafe Unix IPC endpoint at {}", endpoint.display()),
            );
            bail!(
                "Refused unsafe Unix IPC endpoint path at {}",
                endpoint.display()
            );
        }
        let _ = std::fs::remove_file(endpoint);
    }

    let listener = UnixListener::bind(endpoint).with_context(|| {
        format!(
            "Failed to bind driver Unix socket at {}",
            endpoint.display()
        )
    })?;
    std::fs::set_permissions(endpoint, std::fs::Permissions::from_mode(0o600))
        .with_context(|| format!("Failed to harden permissions on {}", endpoint.display()))?;
    debug_log::log("SEC_IPC", "unix ipc socket bound with mode 0600");
    let lock = Arc::new(Mutex::new(()));

    println!(
        "em624-driver v{} listening on Unix IPC socket: {}",
        env!("CARGO_PKG_VERSION"),
        endpoint.display()
    );

    for conn in listener.incoming() {
        match conn {
            Ok(stream) => {
                let lock = Arc::clone(&lock);
                let mut writer = stream.try_clone()?;
                let mut reader = BufReader::new(stream);
                let _ = process_line(&mut reader, &mut writer, &lock);
            }
            Err(err) => {
                eprintln!("[em624-driver] accept error: {err}");
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn send_ipc_request(endpoint: &Path, req: &IpcRequest) -> std::io::Result<IpcResponse> {
    use std::fs::OpenOptions;
    let mut file = OpenOptions::new().read(true).write(true).open(endpoint)?;
    let encoded = serde_json::to_string(req)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    file.write_all(encoded.as_bytes())?;
    file.write_all(b"\n")?;
    file.flush()?;
    let mut reader = BufReader::new(file);
    let line = read_bounded_line(&mut reader, MAX_IPC_LINE_BYTES)?.unwrap_or_default();
    serde_json::from_str(line.trim())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

#[cfg(windows)]
pub fn serve_ipc(endpoint: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    let wide: Vec<u16> = endpoint
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let lock = Arc::new(Mutex::new(()));
    debug_log::log(
        "SEC_IPC",
        "windows named pipe bound with PIPE_REJECT_REMOTE_CLIENTS",
    );
    println!(
        "em624-driver v{} listening on Windows Named Pipe: {}",
        env!("CARGO_PKG_VERSION"),
        endpoint.display()
    );

    loop {
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            anyhow::bail!(
                "CreateNamedPipeW failed: {}",
                std::io::Error::last_os_error()
            );
        }
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) } != 0
            || std::io::Error::last_os_error().raw_os_error() == Some(535);
        if connected {
            let mut file = unsafe { std::fs::File::from_raw_handle(handle as _) };
            let mut cloned = file.try_clone()?;
            let mut reader = BufReader::new(&mut file);
            let _ = process_line(&mut reader, &mut cloned, &lock);
            let _ = cloned.flush();
            // Do not double-close: `file` owns `handle` after `DisconnectNamedPipe`.
            unsafe {
                DisconnectNamedPipe(handle);
            }
        } else {
            unsafe {
                CloseHandle(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_cursor_ping_roundtrip() {
        let req_line = format!("{}\n", serde_json::to_string(&IpcRequest::Ping).unwrap());
        let mut reader = BufReader::new(std::io::Cursor::new(req_line.into_bytes()));
        let mut out = Vec::new();
        let lock = Arc::new(Mutex::new(()));
        process_line(&mut reader, &mut out, &lock).unwrap();
        let resp: IpcResponse = serde_json::from_slice(&out).unwrap();
        match resp {
            IpcResponse::Pong { version } => assert_eq!(version, env!("CARGO_PKG_VERSION")),
            other => panic!("Unexpected cursor ping response: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_ipc_ping_and_status_roundtrip() {
        use std::os::unix::net::UnixListener;
        use std::time::{SystemTime, UNIX_EPOCH};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir();
        let sock_path = dir.join(format!("em624_test_{stamp}.sock"));
        let _ = std::fs::remove_file(&sock_path);

        let listener = UnixListener::bind(&sock_path).unwrap();
        let lock = Arc::new(Mutex::new(()));
        let handle = std::thread::spawn(move || {
            for conn in listener.incoming().take(2) {
                let stream = conn.unwrap();
                let mut writer = stream.try_clone().unwrap();
                let mut reader = BufReader::new(stream);
                process_line(&mut reader, &mut writer, &lock).unwrap();
            }
        });

        let pong = send_ipc_request(&sock_path, &IpcRequest::Ping).unwrap();
        match pong {
            IpcResponse::Pong { version } => assert_eq!(version, env!("CARGO_PKG_VERSION")),
            other => panic!("Unexpected ping response: {other:?}"),
        }

        let status = send_ipc_request(&sock_path, &IpcRequest::Status).unwrap();
        match status {
            IpcResponse::Status(info) => assert_eq!(info.transport, "OS Local IPC"),
            other => panic!("Unexpected status response: {other:?}"),
        }

        handle.join().unwrap();
        let _ = std::fs::remove_file(&sock_path);
    }

    #[test]
    fn rejects_oversized_ipc_frame() {
        let huge = format!("{}\n", "x".repeat(MAX_IPC_LINE_BYTES + 64));
        let mut reader = BufReader::new(std::io::Cursor::new(huge.into_bytes()));
        let mut out = Vec::new();
        let lock = Arc::new(Mutex::new(()));
        process_line(&mut reader, &mut out, &lock).unwrap();
        let resp: IpcResponse = serde_json::from_slice(&out).unwrap();
        assert!(matches!(resp, IpcResponse::Err(msg) if msg.contains("maximum allowed size")));
    }

    #[test]
    fn rejects_invalid_ipc_payloads_before_usb() {
        let bad_reqs = [
            IpcRequest::WriteProfile {
                raw: vec![0x00; 16],
                vid: None,
                pid: None,
            },
            IpcRequest::SyncLed {
                raw: vec![0x00; PROFILE_SIZE],
                vid: None,
                pid: None,
            },
            IpcRequest::SwitchMode {
                sector1: vec![0x01; 4],
                vid: None,
                pid: None,
            },
            IpcRequest::WriteRegisters3b {
                start_addr: (PROFILE_SIZE as u16) - 2,
                data: vec![1, 2, 3, 4],
                vid: None,
                pid: None,
            },
        ];
        for req in bad_reqs {
            assert!(matches!(execute_direct_request(req), IpcResponse::Err(_)));
        }
    }
}
