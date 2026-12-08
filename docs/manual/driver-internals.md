# Architecture

The project uses the operating system's HID stack. The desktop app and CLI share a Rust library so they use the same profile structures and device protocol regardless of whether the daemon is running.

## Source map

| Component | Where to look |
|---|---|
| Desktop UI | [crates/em624-config/src/gui/](https://github.com/AlexAn75541/em624reverse/tree/main/crates/em624-config/src/gui/) owns tabs, the staged profile, and app preferences. `io_worker.rs` runs blocking operations off the UI thread. |
| CLI | [crates/em624-cli/src/](https://github.com/AlexAn75541/em624reverse/tree/main/crates/em624-cli/src/) contains command parsing, diagnostics, telemetry, and Windows Raw Input support. |
| Client and daemon | [client.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/client.rs) chooses IPC or direct dispatch. [ipc.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/ipc.rs) defines requests, responses, and their shared handler. The daemon serves requests sequentially. |
| Profile and macros | [profile.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/profile.rs) parses and edits the binary profile and computes checksums. [macro_engine.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/macro_engine.rs) compiles macro actions to onboard bytecode. |
| Device transport | [device.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/device.rs) selects the HID collection and performs I/O. [protocol.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/protocol.rs) builds reports. [usb_reset.rs](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/usb_reset.rs) handles platform-specific replug requests. |

## Request flow

```text
em624-config (UI and I/O worker)         em624-cli
                 \                        /
                   shared driver library
                    /                  \
       local IPC to daemon          direct dispatch
                    \                  /
                   shared request handler
                            |
                  HID Feature reports
                            |
                EM624 interface 1, collection 4
```

IPC is newline-delimited JSON over a Unix socket or a Windows named pipe, not a network service. For requests using `DriverClient::call`, an IPC transport error can trigger direct dispatch; an error response from the daemon is returned as-is. The CLI's `--direct` skips IPC. Daemon status requires a running daemon. Offline profile inspection and conversion need neither the daemon nor the mouse. Input capture uses separate endpoints; see [Hardware](hardware.md#usb-interfaces).

## Profile flow

1. **Read or load.** GUI edits a local 2,048-byte image. Its parsed fields are views of the underlying bytes; settings not decoded by the tool can still be present in the image.
2. **Edit and prepare.** The codec recalculates five checksums and applies path-specific safety fixes, including DPI index clamping and sensor orientation correction. The GUI rebind path mirrors a slot into both Office and Gaming tables so the binding remains available after a mode switch. CLI rebinds can target just one table. LED live sync is separate from a full profile write.
3. **Flash.** The driver writes the first two sectors through `0x40 0x05`, streams selected ranges through `0x40 0x07` and `0x41`, then requests LED, DPI, and mode reloads. The stock app's full-profile path instead streams the entire image and ends with `0x40 0x0E`. The Rust normal flash path does not send that final command. A write and reload are not evidence of persistence.

The [memory map](memory-map.md) defines offsets and checksum ranges. The [protocol reference](protocol.md) separates stock observations from the Rust write sequence. See [Project status](https://github.com/AlexAn75541/em624reverse/blob/main/TODO.md) for the remaining hardware checks.

## Platform boundaries

| Concern | Linux | Windows |
|---|---|---|
| Configuration access | HID via hidraw; see [udev setup](installation.md#linux-usb-permissions) | Windows HID stack; select the vendor collection |
| Local IPC | Unix socket | Named pipe |
| Soft replug | USB reset through usbfs | Device disable/enable through Configuration Manager |

The desktop app uses eframe with Glow, not a webview. Working-set trimming after expensive UI actions and bounded logs help keep the app small; the working-set goal is a target, not a measured guarantee.
