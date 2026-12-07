use crate::debug_log;
use crate::device::{list_hid_devices, Em624Device, HidDeviceSummary};
use crate::profile::MouseProfile;
use anyhow::{Context, Result};
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
            let dev = open_device(vid, pid)?;
            dev.write_profile(&raw)?;
            Ok(IpcResponse::Ok("Profile written to mouse".to_string()))
        }
        IpcRequest::SyncLed { raw, vid, pid } => {
            let dev = open_device(vid, pid)?;
            dev.sync_led_lighting(&raw)?;
            Ok(IpcResponse::Ok("LED lighting synced".to_string()))
        }
        IpcRequest::SwitchMode { sector1, vid, pid } => {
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
    let mut line = String::new();
    let n = reader.read_line(&mut line)?;
    if n == 0 {
        return Ok(());
    }
    let resp = match serde_json::from_str::<IpcRequest>(line.trim()) {
        Ok(req) => {
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            execute_direct_request(req)
        }
        Err(e) => IpcResponse::Err(format!("Invalid IPC request: {e}")),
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
    let mut line = String::new();
    reader.read_line(&mut line)?;
    serde_json::from_str(line.trim())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

#[cfg(unix)]
pub fn serve_ipc(endpoint: &Path) -> Result<()> {
    use std::os::unix::net::UnixListener;

    if let Some(parent) = endpoint.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    if endpoint.exists() {
        let _ = std::fs::remove_file(endpoint);
    }

    let listener = UnixListener::bind(endpoint).with_context(|| {
        format!(
            "Failed to bind driver Unix socket at {}",
            endpoint.display()
        )
    })?;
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
    let mut line = String::new();
    reader.read_line(&mut line)?;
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
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    let wide: Vec<u16> = endpoint
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let lock = Arc::new(Mutex::new(()));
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
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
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
}
