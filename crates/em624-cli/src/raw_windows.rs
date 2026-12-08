use anyhow::{bail, Result};
use em624_driver::protocol::windows_mouse_path;
use std::ffi::CString;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HANDLE, HWND, LPARAM},
    UI::{
        Input::{
            GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
            RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT,
            RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, PeekMessageW, TranslateMessage,
            HWND_MESSAGE, MSG, PM_REMOVE, WM_INPUT,
        },
    },
};

pub struct Mouse {
    hwnd: HWND,
    expected_path: String,
}

impl Mouse {
    pub fn open(hid_path: CString) -> Result<Self> {
        let class = [
            b'S' as u16,
            b'T' as u16,
            b'A' as u16,
            b'T' as u16,
            b'I' as u16,
            b'C' as u16,
            0,
        ];
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null_mut(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if hwnd.is_null() {
            bail!("CreateWindowExW failed");
        }
        let rid = [
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x06,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
        ];
        let ok = unsafe {
            RegisterRawInputDevices(
                rid.as_ptr(),
                rid.len() as u32,
                std::mem::size_of::<RAWINPUTDEVICE>() as u32,
            )
        };
        if ok == 0 {
            unsafe { DestroyWindow(hwnd) };
            bail!("RegisterRawInputDevices failed");
        }
        Ok(Self {
            hwnd,
            expected_path: hid_path.to_string_lossy().into_owned(),
        })
    }

    pub fn drain_with<F>(&self, mut current_buttons: u8, mut on_pkt: F) -> Result<()>
    where
        F: FnMut(&str, &[u8], Option<(u8, i32, i32, i32)>) -> Result<()>,
    {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, self.hwnd, 0, 0, PM_REMOVE) } != 0 {
            if msg.message == WM_INPUT {
                record(
                    msg.lParam,
                    &self.expected_path,
                    &mut current_buttons,
                    &mut on_pkt,
                )?;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

    pub fn drain(&self, state: &mut crate::diag::Capture) -> Result<()> {
        self.drain_with(state.buttons(), |source, bytes, parsed| {
            state.packet(source, bytes, parsed)?;
            Ok(())
        })
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        if !self.hwnd.is_null() {
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

fn device_name(handle: HANDLE) -> String {
    let mut len = 0u32;
    unsafe { GetRawInputDeviceInfoW(handle, RIDI_DEVICENAME, null_mut(), &mut len) };
    if len == 0 {
        return String::new();
    }
    let mut wide = vec![0u16; len as usize];
    if unsafe {
        GetRawInputDeviceInfoW(handle, RIDI_DEVICENAME, wide.as_mut_ptr().cast(), &mut len)
    } == u32::MAX
    {
        return String::new();
    }
    if let Some(end) = wide.iter().position(|&c| c == 0) {
        wide.truncate(end);
    }
    String::from_utf16_lossy(&wide)
}

fn record<F>(
    lparam: LPARAM,
    expected_path: &str,
    current_buttons: &mut u8,
    on_pkt: &mut F,
) -> Result<()>
where
    F: FnMut(&str, &[u8], Option<(u8, i32, i32, i32)>) -> Result<()>,
{
    let hdr = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let mut size = 0u32;
    unsafe { GetRawInputData(lparam as HRAWINPUT, RID_INPUT, null_mut(), &mut size, hdr) };
    if size == 0 {
        return Ok(());
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let got = unsafe {
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            buf.as_mut_ptr().cast(),
            &mut size,
            hdr,
        )
    };
    if got == u32::MAX || (got as usize) < std::mem::size_of::<RAWINPUTHEADER>() {
        return Ok(());
    }
    let raw = unsafe { &*(buf.as_ptr() as *const RAWINPUT) };
    let name = device_name(raw.header.hDevice);
    if !(windows_mouse_path(&name)
        || (name.eq_ignore_ascii_case(expected_path) && windows_mouse_path(expected_path)))
    {
        return Ok(());
    }
    if raw.header.dwType == RIM_TYPEMOUSE {
        let mouse = unsafe { &raw.data.mouse };
        let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
        let raw_wheel = unsafe { mouse.Anonymous.Anonymous.usButtonData as i16 };
        let wheel = if (flags & 0x0400) != 0 {
            i32::from(raw_wheel / 120)
        } else {
            0
        };
        let mut buttons = *current_buttons;
        for (down, up, bit) in [
            (0x0001u16, 0x0002u16, 0x01u8),
            (0x0004, 0x0008, 0x02),
            (0x0010, 0x0020, 0x04),
            (0x0040, 0x0080, 0x08),
            (0x0100, 0x0200, 0x10),
        ] {
            if (flags & down) != 0 {
                buttons |= bit;
            }
            if (flags & up) != 0 {
                buttons &= !bit;
            }
        }
        *current_buttons = buttons;
        let mut bytes = Vec::with_capacity(12);
        bytes.extend_from_slice(&flags.to_le_bytes());
        bytes.extend_from_slice(&raw_wheel.to_le_bytes());
        bytes.extend_from_slice(&mouse.lLastX.to_le_bytes());
        bytes.extend_from_slice(&mouse.lLastY.to_le_bytes());
        on_pkt(
            "raw-mouse",
            &bytes,
            Some((buttons, mouse.lLastX, mouse.lLastY, wheel)),
        )?;
    } else if raw.header.dwType == RIM_TYPEKEYBOARD {
        let kbd = unsafe { &raw.data.keyboard };
        let mut bytes = Vec::with_capacity(6);
        bytes.extend_from_slice(&kbd.VKey.to_le_bytes());
        bytes.extend_from_slice(&kbd.MakeCode.to_le_bytes());
        bytes.extend_from_slice(&kbd.Flags.to_le_bytes());
        on_pkt("raw-kbd", &bytes, None)?;
    }
    Ok(())
}
