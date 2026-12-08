use crate::debug_log;
use crate::device::{Em624Device, HidDeviceSummary};
use crate::ipc::{
    default_ipc_endpoint, execute_direct_request, send_ipc_request, DriverStatusInfo, IpcRequest,
    IpcResponse,
};
use anyhow::{bail, Result};
use hidapi::HidApi;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct DriverClient {
    pub socket_path: PathBuf,
    pub force_direct: bool,
    pub force_ipc: bool,
}

impl Default for DriverClient {
    fn default() -> Self {
        Self {
            socket_path: default_ipc_endpoint(),
            force_direct: false,
            force_ipc: false,
        }
    }
}

impl DriverClient {
    pub fn new(socket_path: Option<PathBuf>, force_direct: bool) -> Self {
        Self {
            socket_path: socket_path.unwrap_or_else(default_ipc_endpoint),
            force_direct,
            force_ipc: false,
        }
    }

    pub fn with_ipc_only(mut self, ipc_only: bool) -> Self {
        self.force_ipc = ipc_only;
        self
    }

    pub fn call(&self, req: IpcRequest) -> Result<(&'static str, IpcResponse)> {
        if !self.force_direct {
            match send_ipc_request(&self.socket_path, &req) {
                Ok(resp) => {
                    debug_log::trace(
                        "IPC_TX",
                        &format!("served via IPC ({})", self.socket_path.display()),
                    );
                    return Ok(("IPC", resp));
                }
                Err(err) if self.force_ipc => {
                    debug_log::log("IPC_ERR", &format!("forced IPC unreachable: {err}"));
                    bail!(
                        "Failed to reach em624-driver IPC at {}: {}",
                        self.socket_path.display(),
                        err
                    );
                }
                Err(err) => {
                    debug_log::trace(
                        "IPC_FALLBACK",
                        &format!("IPC unavailable ({err}), using direct USB"),
                    );
                }
            }
        } else {
            debug_log::trace("IPC_SKIP", "force_direct=true, using direct USB");
        }
        Ok(("USB", execute_direct_request(req)))
    }

    pub fn ping_ipc(&self) -> Result<String> {
        match send_ipc_request(&self.socket_path, &IpcRequest::Ping) {
            Ok(IpcResponse::Pong { version }) => Ok(version),
            Ok(IpcResponse::Err(e)) => bail!("{e}"),
            Ok(_) => bail!("Unexpected IPC ping response"),
            Err(e) => bail!(
                "Driver daemon unreachable at {}: {e}",
                self.socket_path.display()
            ),
        }
    }

    pub fn status(&self) -> Result<(&'static str, DriverStatusInfo)> {
        let (transport, resp) = self.call(IpcRequest::Status)?;
        match resp {
            IpcResponse::Status(mut info) => {
                info.transport = transport.to_string();
                Ok((transport, info))
            }
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to Status"),
        }
    }

    pub fn list_devices(&self) -> Result<(&'static str, Vec<HidDeviceSummary>)> {
        let (transport, resp) = self.call(IpcRequest::ListDevices)?;
        match resp {
            IpcResponse::Devices(devs) => Ok((transport, devs)),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to ListDevices"),
        }
    }

    pub fn read_chip_id(
        &self,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<(&'static str, [u8; 8])> {
        let (transport, resp) = self.call(IpcRequest::ReadChipId { vid, pid })?;
        match resp {
            IpcResponse::ChipId(bytes) if bytes.len() >= 8 => {
                let mut arr = [0u8; 8];
                arr.copy_from_slice(&bytes[..8]);
                Ok((transport, arr))
            }
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to ReadChipId"),
        }
    }

    pub fn read_profile(
        &self,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<(&'static str, Vec<u8>)> {
        let (transport, resp) = self.call(IpcRequest::ReadProfile { vid, pid })?;
        match resp {
            IpcResponse::Profile(bytes) => Ok((transport, bytes)),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to ReadProfile"),
        }
    }

    pub fn write_profile(
        &self,
        raw: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::WriteProfile { raw, vid, pid })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to WriteProfile"),
        }
    }

    pub fn sync_led(
        &self,
        raw: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::SyncLed { raw, vid, pid })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to SyncLed"),
        }
    }

    pub fn sync_keybinds(
        &self,
        raw: Vec<u8>,
        include_macros: bool,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::SyncKeybinds {
            raw,
            include_macros,
            vid,
            pid,
        })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to SyncKeybinds"),
        }
    }

    pub fn sync_dpi(
        &self,
        raw: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::SyncDpi { raw, vid, pid })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to SyncDpi"),
        }
    }

    pub fn switch_mode(
        &self,
        sector1: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::SwitchMode { sector1, vid, pid })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to SwitchMode"),
        }
    }

    pub fn write_registers_3b(
        &self,
        start_addr: u16,
        data: Vec<u8>,
        vid: Option<u16>,
        pid: Option<u16>,
    ) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::WriteRegisters3b {
            start_addr,
            data,
            vid,
            pid,
        })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to WriteRegisters3b"),
        }
    }

    pub fn fix_orientation(&self, vid: Option<u16>, pid: Option<u16>) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::FixOrientation { vid, pid })?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to FixOrientation"),
        }
    }

    pub fn reset_usb(&self) -> Result<&'static str> {
        let (transport, resp) = self.call(IpcRequest::ResetUsb)?;
        match resp {
            IpcResponse::Ok(_) => Ok(transport),
            IpcResponse::Err(e) => bail!("{e}"),
            _ => bail!("Unexpected response to ResetUsb"),
        }
    }

    /// Direct USB read with progress callback (used by GUI progress bar when streaming directly).
    pub fn read_profile_with_progress<F>(&self, mut on_progress: F) -> Result<Vec<u8>>
    where
        F: FnMut(f32, &str),
    {
        if !self.force_direct && send_ipc_request(&self.socket_path, &IpcRequest::Ping).is_ok() {
            on_progress(0.25, "Reading mouse EEPROM via em624-driver IPC...");
            let (_, bytes) = self.read_profile(None, None)?;
            on_progress(1.0, "Read Complete (IPC).");
            return Ok(bytes);
        }

        let api = HidApi::new()?;
        let dev = Em624Device::open_auto(&api)?;
        dev.read_profile_with_progress(on_progress)
    }

    /// Direct USB write with progress callback (used by GUI progress bar when streaming directly).
    pub fn write_profile_with_progress<F>(&self, raw: &[u8], mut on_progress: F) -> Result<bool>
    where
        F: FnMut(f32, &str),
    {
        if !self.force_direct && send_ipc_request(&self.socket_path, &IpcRequest::Ping).is_ok() {
            on_progress(0.35, "Flashing profile via em624-driver IPC...");
            self.write_profile(raw.to_vec(), None, None)?;
            on_progress(1.0, "Flash Complete (IPC).");
            return Ok(true);
        }

        let api = HidApi::new()?;
        let dev = Em624Device::open_auto(&api)?;
        dev.write_profile_with_progress(raw, on_progress)?;
        Ok(false)
    }
}
