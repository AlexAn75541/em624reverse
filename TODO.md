# TODO.md — E-DRA EM624 Reverse Engineering Backlog & Honest Status

This file tracks verified hardware functionality alongside incomplete or unverified ported stock-EXE subsystems. No subsystem is marked hardware-verified until confirmed by captured raw packets, readback diffs, and physical observation on the mouse.

---

## Architecture & Tooling Status

| Component / Area | Current Status | Notes |
|---|---|---|
| **3-Binary Workspace (`em624-driver`, `em624-cli`, `em624-config`)** | **Completed & Shipped** | Cleanly separated over OS local IPC (Unix domain socket / Windows named pipe) with direct-USB fallback and zero web protocols. |
| **Release CI & Distribution Zip** | **Completed & Shipped** | Builds `linux-x64`, `windows-x64`, `windows-arm64`; archives contain only the 3 binaries + `LICENSE`. |
| **Deep CLI Telemetry (`em624-cli telemetry`)** | **Implemented** | Moved out of GUI into CLI: system/HID/IPC/EEPROM audit + raw HID frames & converted Hz/jitter/hold/CPS/chatter analytics + JSON/CSV export. |
| **Verbose Debug Logger (`debug_log`)** | **Implemented** | Timestamped `[HH:MM:SS.mmm] [TID] [TAG]` logs across UI, profile mutations, 5-sector checksums, IPC, USB replug, and `0x40`/`0x41` HID TX/RX in `em624/.logs/debug.log`. |
| **GUI Layout & Safety** | **Updated** | Telemetry tab removed, DSP Matrix card removed, Settings Check Connection pill removed, LED auto-sync opt-in (default `false`), `[UNFINISHED]` badges restored on unverified features. |
| **EEPROM Checksums & 2048B Codec** | **Verified on Reference `.bin`s** | `(sum ^ 0x5A) & 0xFF` across all 5 sectors matches all 6 authentic `.bin` files. |
| **USB Soft-Replug (`reset-usb` / `Replug USB`)** | **Implemented (Needs Win/Linux Hardware Run)** | Linux `usbfs` `USBDEVFS_RESET` + Windows `cfgmgr32` PnP disable/enable on composite parent node. |

---

## Ported Stock-EXE Subsystems Needing Live Physical Hardware Verification

1. **Key Bindings (`[UNFINISHED]`)**
   - **Fixed autonomously**: Per-mode table writes (`set_mode_button_binding` writes only Office `0x00C0` or Gaming `0x00F1` unless sync-both is checked); stopped clobbering Type `0x02` byte `[3]` with VK codes (stock `.bin`s keep `byte[3] = 0x00`); aligned Type `0x03` consumer codes with `[0x03, hi, lo, 0x00]`.
   - **Still needs physical verification**: Confirm whether live Gaming/Office bindings trigger reliably after `Flash to Mouse` and/or `Replug USB`, and verify slot numbering (`1, 4, 7, 2, 5, 9, 8`) for every physical switch using `em624-cli listen` or `em624-cli telemetry`.

2. **LED Lighting & Sync (`[UNFINISHED]`)**
   - **Fixed autonomously**: Disabled unwanted auto-flash by default (`auto_sync_led = false` toggle in App Settings); stopped masking `0x03F9 &= 0x7F`; kept CV-mapped zones from `assets/damouse.png`.
   - **Still needs physical verification**: Capture stock `EM624 Mouse.exe` readbacks (`em624-cli diag probe`) after changing each LED mode (0..6), speed (1..8), and brightness (Full vs Half) to verify whether `0x00A7`, `0x0038`, `0x00A5`, or `0x03F8..0x03FD` differ from physical MCU behavior.

3. **USB Polling Rate (`[UNFINISHED]`)**
   - **Fixed autonomously**: Stopped writing unverified `0x00AC` bits (authentic stock `.bin` files keep `0x00AC = 0x00`), keeping `0x0004` bits 5..4 (`125..1000 Hz`).
   - **Still needs physical verification**: Why changing polling rate felt like a placebo — test whether the MCU requires `0x40 0x0E` (`em624-cli diag test-commit0e`), a USB soft-replug (`em624-cli reset-usb`), or another EEPROM register to actually change USB host `bInterval` (verify real measured Hz via `em624-cli telemetry --seconds 5`).

4. **Fire Key & Auxiliary Bytecode (`[UNFINISHED]`)**
   - **Current state**: Writes `0x0124..0x012C` burst count/interval per Mode 1..3.
   - **Still needs physical verification**: Capture stock `EM624 Mouse.exe` before/after changing Fire Key settings (inspect `0x0122..0x012D` and `0x0130..0x01D7` via `em624-cli diag diff`) to confirm exact burst bytecode generation.

5. **OS Pointer & Wheel Speed**
   - **Fixed autonomously**: Windows EPP `[6, 10, 1]` vs `[0, 0, 0]` + error checking in `windows.rs`; real `gsettings` / `xset` handling + honest backend status reporting in `linux.rs` (stopped flashing OS settings as a side effect of `Flash to Mouse`).
   - **Still needs physical verification**: Test sliders 1..11, EPP checkbox, double-click speed, and scroll lines on Windows 11 physical session.

6. **Remaining Hardware Research**
   - EEPROM persistence across hard power-off vs `0x40 0x0E` commit command (`em624-cli diag test-commit0e` + USBPcap compare).
   - Lift-Off Distance (LOD) and hardware angle-snapping registers on SPCP6662 (verify if supported in silicon/EXE at all).
   - Linux desktop AppImage packaging (optional).
