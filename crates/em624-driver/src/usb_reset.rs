use crate::device::{DEFAULT_PID, DEFAULT_VID};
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
    let number = |name| -> Result<u8> { Ok(fs::read_to_string(usb.join(name))?.trim().parse()?) };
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

fn is_em624(d: &[u8; 18]) -> bool {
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

#[cfg(test)]
mod tests {
    use super::is_em624;

    #[test]
    fn reset_requires_em624_device_descriptor() {
        let mut d = [0; 18];
        d[..2].copy_from_slice(&[18, 1]);
        d[8..12].copy_from_slice(&[0xcf, 0x1b, 0xb8, 0x08]);
        assert!(is_em624(&d));
        d[10] = 0xb9;
        assert!(!is_em624(&d));
        d[10] = 0xb8;
        d[1] = 2;
        assert!(!is_em624(&d));
    }
}
