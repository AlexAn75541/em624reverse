use super::{resolve_cli_executable, simple_time_hms, DeviceStatus, OsMouseSettings};
use crate::debug_log;
use crate::device::Em624Device;
use anyhow::{bail, Result};
use hidapi::HidApi;
use std::os::windows::process::CommandExt;
use std::ptr::null_mut;
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, SetDoubleClickTime};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
    RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEKEYBOARD,
    RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CallWindowProcW, CreateWindowExW, DestroyWindow, DispatchMessageW,
    EnumWindows, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible,
    MsgWaitForMultipleObjectsEx, PeekMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, HWND_MESSAGE,
    MINMAXINFO, MSG, PM_REMOVE, QS_ALLINPUT, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETMOUSE,
    SPI_GETMOUSESPEED, SPI_GETWHEELSCROLLLINES, SPI_SETMOUSE, SPI_SETMOUSESPEED,
    SPI_SETWHEELSCROLLLINES, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SW_RESTORE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_GETMINMAXINFO, WM_INPUT, WNDPROC,
    WS_MAXIMIZEBOX, WS_THICKFRAME,
};

const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
const RI_MOUSE_LEFT_BUTTON_UP: u16 = 0x0002;
const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0004;
const RI_MOUSE_RIGHT_BUTTON_UP: u16 = 0x0008;
const RI_MOUSE_MIDDLE_BUTTON_DOWN: u16 = 0x0010;
const RI_MOUSE_MIDDLE_BUTTON_UP: u16 = 0x0020;
const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
const RI_MOUSE_BUTTON_4_UP: u16 = 0x0080;
const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;
const RI_MOUSE_BUTTON_5_UP: u16 = 0x0200;
const RI_MOUSE_WHEEL: u16 = 0x0400;

pub fn trim_working_set() {
    unsafe {
        let heap = windows_sys::Win32::System::Memory::GetProcessHeap();
        if !heap.is_null() {
            let _ = windows_sys::Win32::System::Memory::HeapCompact(heap, 0);
        }
        let handle = windows_sys::Win32::System::Threading::GetCurrentProcess();
        let _ = windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet(handle);
        let _ = windows_sys::Win32::System::Threading::SetProcessWorkingSetSize(
            handle,
            usize::MAX,
            usize::MAX,
        );
    }
}

pub fn ensure_console_allocated() {
    unsafe {
        if windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        ) == 0
        {
            let _ = windows_sys::Win32::System::Console::AllocConsole();
        }
    }
}

pub fn spawn_debug_terminal(log_path: Option<&std::path::Path>) {
    let exe = resolve_cli_executable();
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("log-viewer");
    if let Some(p) = log_path {
        cmd.arg("--log-file").arg(p);
    }
    let _ = cmd.creation_flags(0x00000010).spawn();
}

pub fn set_console_title(title: &str) {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        extern "system" {
            fn SetConsoleTitleW(title: *const u16) -> i32;
        }
        let _ = SetConsoleTitleW(wide.as_ptr());
    }
}

pub fn get_os_mouse_settings() -> OsMouseSettings {
    let mut pointer_speed: u32 = 10;
    unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSESPEED,
            0,
            &mut pointer_speed as *mut u32 as *mut _,
            0,
        );
    }
    if pointer_speed == 0 || pointer_speed > 20 {
        pointer_speed = 10;
    }

    let mut mouse_params = [0i32; 3];
    unsafe {
        SystemParametersInfoW(SPI_GETMOUSE, 0, mouse_params.as_mut_ptr() as *mut _, 0);
    }
    let enhance_precision = mouse_params[2] != 0;

    let double_click_speed = unsafe { GetDoubleClickTime() };

    let mut scroll_lines: u32 = 3;
    unsafe {
        SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            &mut scroll_lines as *mut u32 as *mut _,
            0,
        );
    }
    let scroll_one_screen = scroll_lines == u32::MAX;
    let rolling_speed = if scroll_one_screen {
        3
    } else {
        scroll_lines.clamp(1, 100)
    };

    OsMouseSettings {
        pointer_speed,
        enhance_precision,
        double_click_speed,
        rolling_speed,
        scroll_one_screen,
    }
}

pub fn os_mouse_backend_status() -> &'static str {
    "Windows SystemParametersInfoW (live)"
}

pub fn apply_os_mouse_settings(settings: &OsMouseSettings) -> Result<()> {
    unsafe {
        let speed = settings.pointer_speed.clamp(1, 20);
        let ok_speed = SystemParametersInfoW(
            SPI_SETMOUSESPEED,
            0,
            speed as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );

        let mouse_params = if settings.enhance_precision {
            [6i32, 10i32, 1i32]
        } else {
            [0i32, 0i32, 0i32]
        };
        let ok_accel = SystemParametersInfoW(
            SPI_SETMOUSE,
            0,
            mouse_params.as_ptr() as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );

        let dbl_time = settings.double_click_speed.clamp(100, 1000);
        let ok_dbl = SetDoubleClickTime(dbl_time);

        let lines = if settings.scroll_one_screen {
            u32::MAX
        } else {
            settings.rolling_speed.clamp(1, 100)
        };
        let ok_wheel = SystemParametersInfoW(
            SPI_SETWHEELSCROLLLINES,
            lines,
            null_mut(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );

        debug_log::log(
            "OS_MOUSE",
            &format!(
                "win32 apply speed={speed}(ok={ok_speed}) accel={mouse_params:?}(ok={ok_accel}) dbl={dbl_time}ms(ok={ok_dbl}) wheel_lines={lines}(ok={ok_wheel})"
            ),
        );
        if ok_speed == 0 || ok_accel == 0 || ok_dbl == 0 || ok_wheel == 0 {
            bail!(
                "SystemParametersInfoW returned failure (speed={ok_speed}, accel={ok_accel}, dbl={ok_dbl}, wheel={ok_wheel})"
            );
        }
    }
    Ok(())
}

pub fn start_device_monitor() -> Receiver<DeviceStatus> {
    let (tx, rx) = channel();
    thread::Builder::new()
        .name("em624-device-monitor-win32".to_string())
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

            let class_name = [0x53, 0x54, 0x41, 0x54, 0x49, 0x43, 0];
            let hwnd: HWND = unsafe {
                CreateWindowExW(
                    0,
                    class_name.as_ptr(),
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

            let mut msg: MSG = unsafe { std::mem::zeroed() };

            loop {
                unsafe {
                    MsgWaitForMultipleObjectsEx(0, null_mut(), 1000, QS_ALLINPUT, 0);
                }

                while unsafe { PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) } != 0 {
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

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

            if !hwnd.is_null() {
                unsafe { DestroyWindow(hwnd) };
            }
        })
        .expect("Failed to spawn Windows device monitor thread");

    rx
}

pub fn listen_raw_input(timeout: Option<u64>) -> Result<()> {
    let class_name = [0x53, 0x54, 0x41, 0x54, 0x49, 0x43, 0];
    let hwnd: HWND = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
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
        bail!("Failed to create Windows Raw Input message receiver window.");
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

    let registered = unsafe {
        RegisterRawInputDevices(
            rid.as_ptr(),
            rid.len() as u32,
            std::mem::size_of::<RAWINPUTDEVICE>() as u32,
        )
    };

    if registered == 0 {
        unsafe { DestroyWindow(hwnd) };
        bail!("Failed to register Raw Input devices with Windows OS.");
    }

    println!("========================================================================");
    println!("  E-DRA EM624 RAW HARDWARE INPUT SNIFFER & PACKET MONITOR (WINDOWS)");
    println!("  Connected via Windows Raw Input Subsystem (bypassing mouhid exclusive lock)");
    println!("  Active Listeners: Physical Buttons, Scroll Wheel, Optical Sensor & Hotkeys");
    println!("  Click buttons, move mouse, roll wheel. Press Ctrl+C to stop.");
    println!("========================================================================\n");

    let start = Instant::now();
    let mut msg: MSG = unsafe { std::mem::zeroed() };

    loop {
        if let Some(t) = timeout {
            if start.elapsed().as_secs() >= t {
                println!("Listening timeout reached ({} seconds). Exiting.", t);
                break;
            }
        }

        let has_msg = unsafe { PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) };

        if has_msg != 0 {
            if msg.message == WM_INPUT {
                process_raw_input(msg.lParam);
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }

    unsafe { DestroyWindow(hwnd) };
    Ok(())
}

fn process_raw_input(lparam: LPARAM) {
    let mut size: u32 = 0;
    let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;

    unsafe {
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            null_mut(),
            &mut size,
            header_size,
        );
    }

    if size == 0 {
        return;
    }

    let num_u64s = (size as usize).div_ceil(std::mem::size_of::<u64>());
    let mut buffer = vec![0u64; num_u64s];
    let bytes_read = unsafe {
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            buffer.as_mut_ptr() as *mut _,
            &mut size,
            header_size,
        )
    };

    if bytes_read == u32::MAX || (bytes_read as usize) < std::mem::size_of::<RAWINPUTHEADER>() {
        return;
    }

    let raw = unsafe { &*(buffer.as_ptr() as *const RAWINPUT) };
    let ts = simple_time_hms();

    let dev_name = get_device_name(raw.header.hDevice);
    let is_em624 =
        dev_name.to_lowercase().contains("1bcf") && dev_name.to_lowercase().contains("08b8");
    let dev_tag = if is_em624 {
        "[E-DRA EM624]"
    } else {
        "[INPUT_EVENT]"
    };

    if raw.header.dwType == RIM_TYPEMOUSE {
        let mouse = unsafe { &raw.data.mouse };
        let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
        let button_data = unsafe { mouse.Anonymous.Anonymous.usButtonData as i16 };
        let dx = mouse.lLastX;
        let dy = mouse.lLastY;

        let mut events = Vec::new();
        if (flags & RI_MOUSE_LEFT_BUTTON_DOWN) != 0 {
            events.push("LEFT [DOWN]");
        }
        if (flags & RI_MOUSE_LEFT_BUTTON_UP) != 0 {
            events.push("LEFT [UP]");
        }
        if (flags & RI_MOUSE_RIGHT_BUTTON_DOWN) != 0 {
            events.push("RIGHT [DOWN]");
        }
        if (flags & RI_MOUSE_RIGHT_BUTTON_UP) != 0 {
            events.push("RIGHT [UP]");
        }
        if (flags & RI_MOUSE_MIDDLE_BUTTON_DOWN) != 0 {
            events.push("MIDDLE [DOWN]");
        }
        if (flags & RI_MOUSE_MIDDLE_BUTTON_UP) != 0 {
            events.push("MIDDLE [UP]");
        }
        if (flags & RI_MOUSE_BUTTON_4_DOWN) != 0 {
            events.push("SIDE 1 (FORWARD) [DOWN]");
        }
        if (flags & RI_MOUSE_BUTTON_4_UP) != 0 {
            events.push("SIDE 1 (FORWARD) [UP]");
        }
        if (flags & RI_MOUSE_BUTTON_5_DOWN) != 0 {
            events.push("SIDE 2 (BACKWARD) [DOWN]");
        }
        if (flags & RI_MOUSE_BUTTON_5_UP) != 0 {
            events.push("SIDE 2 (BACKWARD) [UP]");
        }
        if (flags & RI_MOUSE_WHEEL) != 0 {
            events.push("WHEEL");
        }

        if !events.is_empty() {
            let wheel_str = if (flags & RI_MOUSE_WHEEL) != 0 {
                format!(" | Wheel: {:+}", button_data / 120)
            } else {
                String::new()
            };

            println!(
                "[{}] {} {:<32} | dX={:+5}, dY={:+5}{}",
                ts,
                dev_tag,
                events.join(" + "),
                dx,
                dy,
                wheel_str
            );
        }
    } else if raw.header.dwType == RIM_TYPEKEYBOARD {
        let kbd = unsafe { &raw.data.keyboard };
        let is_up = (kbd.Flags & 1) != 0;
        let action = if is_up { "UP" } else { "DOWN" };
        println!(
            "[{}] {} KEYBOARD HOTKEY: VKey=0x{:02X}, MakeCode=0x{:02X} [{}]",
            ts, dev_tag, kbd.VKey, kbd.MakeCode, action
        );
    }
}

fn get_device_name(h_device: HANDLE) -> String {
    let mut size: u32 = 0;
    unsafe {
        GetRawInputDeviceInfoW(h_device, RIDI_DEVICENAME, null_mut(), &mut size);
    }
    if size == 0 {
        return String::new();
    }
    let mut name = vec![0u16; size as usize];
    let res = unsafe {
        GetRawInputDeviceInfoW(
            h_device,
            RIDI_DEVICENAME,
            name.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if res == u32::MAX {
        return String::new();
    }
    if let Some(pos) = name.iter().position(|&c| c == 0) {
        name.truncate(pos);
    }
    String::from_utf16_lossy(&name)
}

use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering};

static MIN_TRACK_W: AtomicI32 = AtomicI32::new(700);
static MIN_TRACK_H: AtomicI32 = AtomicI32::new(500);
static SUBCLASSED_HWND: AtomicIsize = AtomicIsize::new(0);
static PREV_WNDPROC: AtomicIsize = AtomicIsize::new(0);

#[repr(C)]
struct EnumFindWindow {
    pid: u32,
    hwnd: HWND,
}

unsafe extern "system" fn enum_find_process_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let mut win_pid = 0u32;
    let _ = GetWindowThreadProcessId(hwnd, &mut win_pid);
    let state = &mut *(lparam as *mut EnumFindWindow);
    if win_pid == state.pid {
        state.hwnd = hwnd;
        return 0;
    }
    1
}

fn find_current_process_hwnd() -> Option<HWND> {
    let mut state = EnumFindWindow {
        pid: unsafe { GetCurrentProcessId() },
        hwnd: null_mut(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_find_process_window),
            (&mut state as *mut EnumFindWindow) as LPARAM,
        );
    }
    if state.hwnd.is_null() {
        None
    } else {
        Some(state.hwnd)
    }
}

unsafe extern "system" fn window_sizing_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let prev_raw = PREV_WNDPROC.load(Ordering::Acquire);
    let prev: WNDPROC = if prev_raw == 0 {
        None
    } else {
        Some(std::mem::transmute::<
            isize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(prev_raw))
    };

    if msg == WM_GETMINMAXINFO && lparam != 0 {
        let ret = if prev.is_some() {
            CallWindowProcW(prev, hwnd, msg, wparam, lparam)
        } else {
            0
        };
        let mmi = &mut *(lparam as *mut MINMAXINFO);
        let min_w = MIN_TRACK_W.load(Ordering::Acquire);
        let min_h = MIN_TRACK_H.load(Ordering::Acquire);
        if min_w > 0 && min_h > 0 {
            mmi.ptMinTrackSize.x = min_w;
            mmi.ptMinTrackSize.y = min_h;
        }
        return ret;
    }

    if prev.is_some() {
        CallWindowProcW(prev, hwnd, msg, wparam, lparam)
    } else {
        0
    }
}

pub fn apply_window_sizing_restriction(
    free_resize: bool,
    min_w: u32,
    min_h: u32,
    scale_factor: f32,
) -> Result<()> {
    let Some(hwnd) = find_current_process_hwnd() else {
        debug_log::trace(
            "WIN32_WINDOW",
            "apply_window_sizing_restriction: no visible HWND yet",
        );
        return Ok(());
    };

    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as WINDOW_STYLE;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as WINDOW_EX_STYLE;
        let new_style = style | WS_THICKFRAME | WS_MAXIMIZEBOX;
        if new_style != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style as isize);
        }

        let sf = scale_factor.clamp(0.5, 4.0);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: (min_w as f32 * sf).round() as i32,
            bottom: (min_h as f32 * sf).round() as i32,
        };
        let _ = AdjustWindowRectEx(&mut rect, new_style, 0, ex_style);
        let outer_w = (rect.right - rect.left).max(160);
        let outer_h = (rect.bottom - rect.top).max(120);

        MIN_TRACK_W.store(outer_w, Ordering::Release);
        MIN_TRACK_H.store(outer_h, Ordering::Release);

        let hwnd_raw = hwnd as isize;
        if SUBCLASSED_HWND.load(Ordering::Acquire) != hwnd_raw {
            let old = SetWindowLongPtrW(
                hwnd,
                GWLP_WNDPROC,
                window_sizing_wndproc as *const () as isize,
            );
            if old != 0 {
                PREV_WNDPROC.store(old, Ordering::Release);
                SUBCLASSED_HWND.store(hwnd_raw, Ordering::Release);
            }
        }

        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
        );
        debug_log::log(
            "WIN32_WINDOW",
            &format!(
                "apply_window_sizing_restriction free={} min={}x{} sf={:.2} outer_min={}x{}",
                free_resize, min_w, min_h, sf, outer_w, outer_h
            ),
        );
    }
    Ok(())
}

pub fn set_native_window_size(client_w: u32, client_h: u32, scale_factor: f32) -> Result<()> {
    let Some(hwnd) = find_current_process_hwnd() else {
        debug_log::trace(
            "WIN32_WINDOW",
            "set_native_window_size: no visible HWND yet",
        );
        return Ok(());
    };

    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as WINDOW_STYLE;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as WINDOW_EX_STYLE;
        let sf = scale_factor.clamp(0.5, 4.0);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: (client_w as f32 * sf).round() as i32,
            bottom: (client_h as f32 * sf).round() as i32,
        };
        let _ = AdjustWindowRectEx(&mut rect, style, 0, ex_style);
        let outer_w = (rect.right - rect.left).max(200);
        let outer_h = (rect.bottom - rect.top).max(160);
        let ok = SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            outer_w,
            outer_h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        debug_log::log(
            "WIN32_WINDOW",
            &format!(
                "set_native_window_size {}x{} sf={:.2} outer={}x{} ok={ok}",
                client_w, client_h, sf, outer_w, outer_h
            ),
        );
    }
    Ok(())
}
