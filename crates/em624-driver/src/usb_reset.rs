use crate::debug_log;
use crate::device::{DEFAULT_PID, DEFAULT_VID};
use anyhow::Result;

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{DEFAULT_PID, DEFAULT_VID};
    use anyhow::{ensure, Context, Result};
    use std::fs::{self, File, OpenOptions};
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::path::Path;

    pub fn open_current_device() -> Result<File> {
        use std::os::unix::ffi::OsStrExt;
        let api = hidapi::HidApi::new()?;
        let candidate = crate::device::Em624Device::find_candidate(&api)?;
        let path = std::ffi::OsStr::from_bytes(candidate.path().to_bytes());
        open(Path::new(path))
    }

    pub fn open(hidraw: &Path) -> Result<File> {
        let name = hidraw.file_name().context("Missing EM624 hidraw name")?;
        ensure!(
            hidraw.parent() == Some(Path::new("/dev")),
            "Expected a /dev/hidraw path"
        );
        let sysfs = Path::new("/sys/class/hidraw").join(name).join("device");
        let sysfs = sysfs
            .canonicalize()
            .context("Resolve EM624 hidraw device")?;
        let usb = sysfs
            .ancestors()
            .find(|p| p.join("busnum").is_file() && p.join("devnum").is_file())
            .context("EM624 USB parent not found")?;
        let number =
            |name| -> Result<u8> { Ok(fs::read_to_string(usb.join(name))?.trim().parse()?) };
        let node = format!(
            "/dev/bus/usb/{:03}/{:03}",
            number("busnum")?,
            number("devnum")?
        );
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&node)
            .with_context(|| format!("Cannot open {node} for USB reset"))?;
        let mut descriptor = [0; 18];
        file.read_exact(&mut descriptor)
            .context("Read USB device descriptor")?;
        ensure!(is_em624(&descriptor), "USB device is not the EM624");
        Ok(file)
    }

    pub(super) fn is_em624(d: &[u8; 18]) -> bool {
        d[0] == 18
            && d[1] == 1
            && u16::from_le_bytes([d[8], d[9]]) == DEFAULT_VID
            && u16::from_le_bytes([d[10], d[11]]) == DEFAULT_PID
    }

    pub fn reset(file: File) -> Result<()> {
        // SAFETY: file is an open usbfs device fd; USBDEVFS_RESET takes no argument.
        let result = unsafe { libc::ioctl(file.as_raw_fd(), libc::_IO(b'U'.into(), 20)) };
        if result < 0 {
            return Err(std::io::Error::last_os_error()).context("EM624 USB reset ioctl failed");
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub use linux_impl::{open, open_current_device, reset};

#[cfg(any(target_os = "windows", test))]
pub(crate) fn is_em624_windows_usb_id(id: &str) -> bool {
    let upper = id.to_ascii_uppercase();
    let needle = format!("VID_{DEFAULT_VID:04X}&PID_{DEFAULT_PID:04X}");
    upper.starts_with("USB\\") && upper.contains(&needle)
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::is_em624_windows_usb_id;
    use anyhow::{bail, Result};
    use std::time::Duration;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Disable_DevNode, CM_Enable_DevNode, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
        CM_Locate_DevNodeW, CM_DISABLE_POLITE, CM_GETIDLIST_FILTER_ENUMERATOR,
        CM_GETIDLIST_FILTER_PRESENT, CM_LOCATE_DEVNODE_NORMAL, CR_ACCESS_DENIED, CR_SUCCESS,
    };

    pub fn soft_replug() -> Result<()> {
        let enum_filter: Vec<u16> = "USB\0".encode_utf16().collect();
        let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
        let mut len: u32 = 0;
        let cr_size = unsafe { CM_Get_Device_ID_List_SizeW(&mut len, enum_filter.as_ptr(), flags) };
        if cr_size != CR_SUCCESS || len == 0 {
            bail!("CM_Get_Device_ID_List_SizeW failed (CR={cr_size})");
        }

        let mut buf = vec![0u16; len as usize];
        let cr_list =
            unsafe { CM_Get_Device_ID_ListW(enum_filter.as_ptr(), buf.as_mut_ptr(), len, flags) };
        if cr_list != CR_SUCCESS {
            bail!("CM_Get_Device_ID_ListW failed (CR={cr_list})");
        }

        let mut all_matches = Vec::new();
        for slice in buf.split(|&ch| ch == 0) {
            if slice.is_empty() {
                continue;
            }
            let id = String::from_utf16_lossy(slice);
            if is_em624_windows_usb_id(&id) {
                all_matches.push(id);
            }
        }
        if all_matches.is_empty() {
            bail!("No connected E-DRA EM624 USB device node found (VID_1BCF&PID_08B8)");
        }

        // Prefer the composite USB parent node (no `&MI_`) so the whole mouse re-enumerates cleanly.
        let parents: Vec<String> = all_matches
            .iter()
            .filter(|id| !id.to_ascii_uppercase().contains("&MI_"))
            .cloned()
            .collect();
        let targets = if parents.is_empty() {
            all_matches
        } else {
            parents
        };

        for id in targets {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            let mut devinst: u32 = 0;
            let cr_loc = unsafe {
                CM_Locate_DevNodeW(&mut devinst, wide.as_ptr(), CM_LOCATE_DEVNODE_NORMAL)
            };
            if cr_loc != CR_SUCCESS {
                bail!("CM_Locate_DevNodeW failed for {id} (CR={cr_loc})");
            }

            let cr_dis = unsafe { CM_Disable_DevNode(devinst, CM_DISABLE_POLITE) };
            if cr_dis == CR_ACCESS_DENIED {
                bail!(
                    "Windows PnP soft-replug requires Administrator privileges (CR_ACCESS_DENIED)"
                );
            } else if cr_dis != CR_SUCCESS {
                bail!("CM_Disable_DevNode failed for {id} (CR={cr_dis})");
            }

            std::thread::sleep(Duration::from_millis(450));

            let cr_ena = unsafe { CM_Enable_DevNode(devinst, 0) };
            if cr_ena != CR_SUCCESS {
                bail!("CM_Enable_DevNode failed for {id} (CR={cr_ena})");
            }
        }
        Ok(())
    }
}

/// Firmware soft-replug via stock user-space HID Feature Report (`0x40 0x0E`, `FUN_0055c744`).
/// Works without Windows Administrator privileges or Linux `sudo`.
pub fn firmware_soft_replug_hid() -> Result<()> {
    let api = hidapi::HidApi::new()?;
    let dev = crate::device::Em624Device::open_auto(&api)?;
    debug_log::log(
        "USB_REPLUG",
        "sending stock HID soft-replug command (0x40 0x0E)",
    );
    std::thread::sleep(std::time::Duration::from_millis(150));
    if let Err(err) = dev.send_commit_0e() {
        // MCU may reset its USB SIE mid-transaction, causing a transient HID I/O error.
        debug_log::log(
            "USB_REPLUG",
            &format!("0x40 0x0E returned transient error (expected during USB reset): {err}"),
        );
    }
    drop(dev);
    drop(api);

    std::thread::sleep(std::time::Duration::from_millis(650));
    for attempt in 0..5 {
        if let Ok(check_api) = hidapi::HidApi::new() {
            if crate::device::Em624Device::find_candidate(&check_api).is_ok() {
                debug_log::log(
                    "USB_REPLUG",
                    &format!(
                        "EM624 re-enumerated after HID 0x40 0x0E (attempt {})",
                        attempt + 1
                    ),
                );
                return Ok(());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    anyhow::bail!("Sent HID 0x40 0x0E soft-replug, but EM624 did not re-enumerate in time")
}

/// Soft-unplugs and replugs the attached E-DRA EM624 USB device.
/// Uses the stock firmware HID command (`0x40 0x0E`, no Admin / `sudo` required) first,
/// falling back to OS USB PnP / usbfs bus reset only if the HID vendor interface cannot be opened.
pub fn soft_replug_current_device() -> Result<()> {
    debug_log::log("USB_REPLUG", "initiating firmware HID soft-replug");
    match firmware_soft_replug_hid() {
        Ok(()) => return Ok(()),
        Err(hid_err) => {
            debug_log::log(
                "USB_REPLUG",
                &format!("firmware HID soft-replug failed ({hid_err:#}); trying OS fallback"),
            );
        }
    }

    #[cfg(target_os = "linux")]
    {
        let file = linux_impl::open_current_device()?;
        let res = linux_impl::reset(file);
        debug_log::log(
            "USB_REPLUG",
            &format!("Linux usbfs result: {:?}", res.as_ref().map(|_| "ok")),
        );
        res
    }
    #[cfg(target_os = "windows")]
    {
        let res = windows_impl::soft_replug();
        debug_log::log(
            "USB_REPLUG",
            &format!("Windows PnP result: {:?}", res.as_ref().map(|_| "ok")),
        );
        res
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        anyhow::bail!("USB soft-replug is only supported on Linux and Windows")
    }
}

#[cfg(test)]
mod tests {
    use super::is_em624_windows_usb_id;

    #[cfg(target_os = "linux")]
    #[test]
    fn reset_requires_em624_device_descriptor() {
        let mut d = [0; 18];
        d[..2].copy_from_slice(&[18, 1]);
        d[8..12].copy_from_slice(&[0xcf, 0x1b, 0xb8, 0x08]);
        assert!(super::linux_impl::is_em624(&d));
        d[10] = 0xb9;
        assert!(!super::linux_impl::is_em624(&d));
        d[10] = 0xb8;
        d[1] = 2;
        assert!(!super::linux_impl::is_em624(&d));
    }

    #[test]
    fn matches_windows_em624_usb_device_ids() {
        assert!(is_em624_windows_usb_id(
            r"USB\VID_1BCF&PID_08B8\6&1A2B3C&0&4"
        ));
        assert!(is_em624_windows_usb_id(
            r"usb\vid_1bcf&pid_08b8&mi_01\7&1234"
        ));
        assert!(!is_em624_windows_usb_id(r"HID\VID_1BCF&PID_08B8\1234"));
        assert!(!is_em624_windows_usb_id(r"USB\VID_046D&PID_C08B\1234"));
    }
}
