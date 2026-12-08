# AGENTS.md — EM624 Mouse Reverse Engineering & Driver Architecture

> **HARD HARDWARE MANDATE**:
> The target hardware of this repository is strictly the **E-DRA EM624 wired gaming mouse** (`VID: 0x1BCF`, `PID: 0x08B8`, Sunplus SPCP6662 optical sensor + SPCP6651B MCU). Every hardware capability, register, USB HID report, sensor parameter, macro engine instruction, lighting mode, and companion feature of the original `EM624 Mouse.exe` MUST be properly studied, reverse-engineered, and restored with zero compromises or second thoughts.
>
> **SNIFFING & TRAFFIC CAPTURE PROTOCOL**:
> Executing shell commands to monitor or capture traffic is part of your toolset. Once you run the capture script or tshark/tcpdump command, immediately terminate your current execution turn or conversation loop. Your final message MUST strictly end with the following exact text structure:
>
> `"Proceed to do [insert actions here] in the physical human side to complete the sniffing progress."`

## 1. Project Overview & Hardware Profile

- **Device Name**: E-DRA EM624 Gaming Mouse
- **Vendor ID (VID)**: `0x1BCF` (Sunplus Innovation Technology Inc.)
- **Product ID (PID)**: `0x08B8` (EM624 Gaming Mouse)
- **Controller / Sensor**: SunplusIT SPCP6662 (6662IC) Optical Gaming Sensor + SPCP6651B MCU
- **Switches**: Huano 50M (50 million clicks rated)
- **Buttons**: 7 physical switches + 1 scroll wheel
- **Calibrated DPI Table (14 discrete steps)**:
  `[200, 400, 600, 800, 1000, 1200, 1600, 2000, 2400, 3200, 4800, 6400, 8000, 10000]`
- **Polling Rates**: 125Hz, 250Hz, 500Hz, 1000Hz
- **USB Interface Architecture**:
  - **Interface 0 (`MI_00`)**: Standard USB HID Mouse (Endpoint `0x81` IN, 1000Hz polling rate, buttons + X/Y relative motion + wheel).
  - **Interface 1 (`MI_01`)**: Multi-collection HID containing:
    - `Col01`: HID Keyboard/Consumer controls
    - `Col02`: HID Consumer controls
    - `Col03`: HID System controls
    - `Col04` (`Usage Page 0xFF00`, `Usage 0x01`): **Vendor Configuration & Flash Interface**. All configuration reports (`0x40`, `0x41`) must target this collection exclusively.

---

## 2. Decompiled Stock Application Analysis

- **Binary**: `extracted/EM624 Mouse.exe` (Delphi PE32 GUI application)
- **Image Base**: `0x00400000`, Entry Point: `0x005b9860`
- **Main Form**: `TForm1` (Caption: `SPCP665x 005A Gaming Mouse`, DFM offset `0x3c4458`)
- **Key Method Pointers (Decompiled)**:
  - `Btn_Confirm1_1Click` (Apply / Save Settings): Address `0x0059bc8c` (File offset `0x19b08c`)
  - `Btn_DefaultClick` (Factory Reset): Address `0x0057c93c` (File offset `0x17bd3c`)
  - Stock stream writer: `0x005b888c`
  - Stock `0x40` control builder: `0x005b7e18`
  - Stock `0x41` chunk builder: `0x005b7e8c`
  - Factory Defaults Buffer: In-memory table at address `0x005c7cdc` (2048 bytes)

### Observed Stock Full-Profile Path
`0x005a02e0` calls the stream writer with offset `0` and length `0x800`. It sends `0x40 0x07` and streams 293 `0x41` chunks, then the caller reaches a `0x40 0x0E` report through `0x0055c744`. See [protocol evidence](docs/manual/protocol.md#stock-and-rust-write-paths). Persistence, reset timing, and a separate `0x0D` step are not established.

---

## 3. USB HID Protocol Specification

All configuration occurs via USB HID Feature Reports on Interface 1 / Col04.

### Feature Report 0x40: Prepare Write/Read Layout (8 bytes)
```
Byte 0: 0x40 (Report ID)
Byte 1: Opcode
Byte 2: Address Offset MSB
Byte 3: Address Offset LSB
Byte 4: Data Length MSB
Byte 5: Data Length LSB
Byte 6: Reserved (0x00)
Byte 7: Reserved (0x00)
```
- **`Opcode 0x07` (Prepare Write)**: `40 07 00 00 08 00 00 00` (Prepare 2048-byte write starting at offset 0).
- **`Opcode 0x0E` (Stock post-stream command)**: `40 0e 00 00 00 00 00 00` (MCU effect unverified).
- **`Opcode 0x09` (Prepare Read)**: `40 09 00 00 08 00 00 00` (Requests 2048-byte read starting at offset 0).

### Feature Report 0x41: Data Streaming (8 bytes)
```
Byte 0: 0x41 (Report ID)
Byte 1..7: 7-byte raw payload slice from profile memory
```
- Total chunks per 2048-byte profile: **293 chunks**.
- Rust inter-chunk delay: 8 ms. Minimum safe delay unverified.
- Vendor Input report `0x42`: three payload bytes plus ID; meaning unverified.

---

### Hardware Checksum Architecture
The Sunplus MCU validates 5 distinct checksum sectors before activating mouse button event dispatch:
1. **Sector 0 (`0x00A3`)**: Sum of bytes `0x0000..0x00A2` (163 bytes, covers Magic, Active Mask, DPI nibbles, RGB colors).
2. **Sector 1 (`0x00BF`)**: Sum of bytes `0x00A4..0x00BE` (27 bytes, mode & report control registers).
3. **Sector 2 (`0x00F0`)**: Sum of bytes `0x00C0..0x00EF` (48 bytes, Office Mode button table).
4. **Sector 3 (`0x0121`)**: Sum of bytes `0x00F1..0x0120` (48 bytes, Gaming Mode button table).
5. **Sector Footer (`0x03FF`)**: Sum of bytes `0x03F8..0x03FE` (7 bytes, hardware footer).

Algorithm for each sector:
```
checksum = (sum(sector_bytes) ^ 0x5A) & 0xFF
```
*If Sector 0 checksum at `0x00A3` fails, the MCU boots optical cursor tracking but completely shuts down physical button click dispatching.*

---

## 4. Profile Binary Format (`exampleProfiles/*.bin` and `*.em624`, 2048 Bytes)

> **CRITICAL IMMUTABILITY MANDATE**:
> **NEVER EVER modify the `.bin` profile files in the `exampleProfiles/` folder (`exampleProfiles/*.bin`).**
> Treat all `exampleProfiles/*.bin` files as strictly **READ-ONLY** authentic reference points from the original official application and user's daily mouse profiles.
> Any repairs, modified profiles, or exported configurations must be saved to `.em624` files (e.g. `exampleProfiles/*.em624`) or user-specified output paths, NEVER touching or overwriting `exampleProfiles/*.bin`.

| Offset Range | Length | Description |
|---|---|---|
| `0x0000..0x0003` | 4 bytes | Magic Hardware Signature: `1B CF 08 B8` (Little-endian VID `0x1BCF` + PID `0x08B8`) |
| `0x0004` | 1 byte | Active DPI Stages Bitmask (`0xDF` = 5 stages, `0xFF` = 6 stages) |
- **Optical Sensor Orientation / DSP Axis Matrix**: Byte `0x0006` is a packed bitfield where bits 7..6 configure the SPCP6662 optical DSP coordinate transformation:
  - `00` (`0x00`): 270° rotation.
  - `01` (`0x40` or default `0x7F`): **180° rotation** (The exact physical PCB sensor mounting orientation for the E-DRA EM624 chassis).
  - `10` (`0x80`): 90° rotation.
  - `11` (`0xC0`): 0° rotation.
  *Note: If byte `0x0006` is set to `0x00`, the optical DSP rotates motion 90° out-of-phase, inverting the physical tracking and swapping Up/Down with Left/Right. The driver strictly enforces `0x7F` (`180°`) across all profiles and flash operations.*
| `0x0007` | 1 byte | LED Breathing Speed (`1`..`5`) |
| `0x0008` | 1 byte | LED Brightness (`0`=Full, `1`=Half) |
| `0x0018` | 1 byte | LED Lighting Mode (`0`=Breathing, `1`=Colorful, `2`=Rainbow, `3`=Flow, `4`=Waltz, `5`=4-Seasons, `6`=Off) |
| `0x002C..0x002E` | 3 bytes | Packed DPI levels (Stage 1..6 nibbles: `[S1|S2], [S3|S4], [S5|S6]`) |
| `0x003C..0x0053` | 24 bytes | DPI Stage RGB Colors (4 bytes per stage: `[R, G, B, 0x00]`) |
| `0x006F..0x007F` | 17 bytes | Identifier string: `"USB Gaming Mouse\0"` |
| `0x00A0..0x0122` | 131 bytes | Button remap lookup tables & function triggers |
| `0x0400..0x07FF` | 1024 bytes | Macro sequence bytecode buffer & padding |

---

## 5. Button Mapping Architecture & Exact Checksum Formula

### Exact 12-Key Table Structure (4 Bytes per Key, 48 Bytes Table)
Decompilation of `EM624 Mouse.exe` (`0x0059bc8c`, `0x005a0000`, `0x005606a8`) revealed that button configurations are arranged as arrays of 12 keys (4 bytes each):
- **Office Mode Table**: `0x00C0..0x00EF` (48 bytes) followed by 1-byte checksum at `0x00F0`.
- **Gaming Mode Table**: `0x00F1..0x0120` (48 bytes) followed by 1-byte checksum at `0x0121`.
- **Active Mode Selector**: Offset `0x00A4` (`0x00` = Office Mode, `0x01` = Gaming Mode).

#### Key Record Layout: `[Type, Param1, Param2, Param3]`
- `0x01` (Mouse): Param1 `0x01` = Left, `0x02` = Right, `0x04` = Middle, `0x08` = Backward (Side 2), `0x10` = Forward (Side 1).
- `0x02` (Keyboard): Param1 = Modifier (`0x01`=Ctrl, `0x02`=Shift, `0x04`=Alt, `0x08`=Win), Param2 = Keycode.
- `0x03` (Media / Consumer): Param2 `0xb5` = Next Track, `0xcd` = Play/Pause, `0xe9` = Vol+, `0xea` = Vol-.
- `0x06` (CPI): Param1 `0x12` or `0x92` = CPI Loop.
- `0x09` (Fn): Param1 `0x00` = Office Mode, `0x01` = Gaming Mode, `0x02` = CPI+.

#### Exact Firmware Checksum Algorithm
The MCU validates four distinct profile sectors using the formula:
```
Checksum = (Sum_of_bytes ^ 0x5A) & 0xFF
```
1. **Sector A (`0x00A4..0x00BF`)**: Checksum stored at `0x00BF`.
2. **Office Table (`0x00C0..0x00F0`)**: Checksum stored at `0x00F0`.
3. **Gaming Table (`0x00F1..0x0121`)**: Checksum stored at `0x0121`.
4. **Footer Table (`0x03F8..0x03FF`)**: Checksum stored at `0x03FF`.

### Why Side Buttons Were Previously Mismapped
1. In `DailyUse.bin`, the side buttons were custom-bound to keyboard keys `0x4E` ('N') and `0x4B` ('K').
2. When the initial compatibility patch cloned the `DailyUse.bin` button block onto all profiles, it forced those 'N' and 'K' bindings onto every game profile, breaking standard Forward and Back.
3. The driver now provides two clean modes:
   - `--buttons standard` (default): Applies factory standard mouse actions (Left, Right, Middle, Forward Side 1, Back Side 2, CPI Loop) to both Office and Gaming modes.
   - `--buttons keep`: Preserves the profile's own authentic keybindings (e.g. Spacebar and Q for Valorant) while safely masking Stage 6 (`active_stages_mask &= 0xDF`) and verifying all four checksums.

### Real-Time GUI Keybinding & Hardware Flash Pipeline
1. **Mode Synchronized Rebinding**: Sunplus SPCP6651B MCU maintains dual button tables (`0x00C0` Office and `0x00F1` Gaming), steered by Mode Byte `0x00A4` (`0x00` Office, `0x01` Gaming). To ensure physical hardware buttons never become unresponsive if an internal mode toggle occurs (e.g. via Fn/Mode switch keys), custom keybindings applied in GUI are synchronized to both tables and `0x00A4` is explicitly set to active mode.
2. **Current transport**: `crates/em624-driver/src/device.rs` combines `0x40 0x05` direct register writes, segmented `0x07`/`0x41` streams, live `0x00A4` mode reload (`0x0F -> mode`), LED footer commit (`0x40 0x01 0x07 0xB4 0x30 0x00 0x00 0x00`), and `[0x10, msb, lsb, 0x00]` EEPROM macro button records (`0x01F0..0x03EF`). Both `em624-config` and `em624-cli` communicate with `em624-driver` via OS-native local IPC (Unix Domain Socket on Unix / Named Pipe on Windows) with direct-USB fallback and zero web protocols.

---

## 6. Mouse Recovery Procedure (Dead Buttons / Unresponsive Input)

If the mouse buttons or scroll wheel become unresponsive after flashing a custom profile (e.g. `Valorant+CS2.bin` had macro keybind overrides at offsets `0xA0..0x122`):

### Option A: Physical Hard Reset
1. Unplug the mouse USB cable.
2. Wait 5 seconds.
3. Plug the mouse back in. The Sunplus MCU reboots from persistent flash.

### Option B: Restore Default Working Profile via CLI
Run in the workspace or from a release package:
```bash
em624-cli apply-profile exampleProfiles/DailyUse.em624
```
*`DailyUse.bin` contains standard 1:1 mouse button mappings (Left, Right, Middle, Back, Forward, DPI Switch).*

### Option C: Restore via Official Vendor Utility
1. Launch `extracted/EM624 Mouse.exe`.
2. Click the **"Default"** button (triggers `Btn_DefaultClick` at `0x0057c93c`, writing factory defaults from `0x005c7cdc`).
3. Click **"Apply"** / **"Confirm"** (`Btn_Confirm1_1Click` at `0x0059bc8c`).

---

## 7. Rust Driver Workspace & Tooling Reference

- `Cargo.toml`: 3-crate Cargo workspace (`crates/em624-driver`, `crates/em624-cli`, `crates/em624-config`).
- `crates/em624-driver` (`em624-driver`): USB HID transport (`device.rs`, `protocol.rs`), 2048-byte profile & checksum codec (`profile.rs`), macro bytecode compiler/packer (`macro_engine.rs`), Linux USB reset (`usb_reset.rs`), OS native helpers (`platform/`), local OS IPC daemon/client (`ipc.rs`, `client.rs`).
- `crates/em624-cli` (`em624-cli`): Full CLI configurator and embedded diagnostic suite (`diag <list|probe|inspect|diff|simulate-buttons|capture|suite>`) with full feature parity (`apply-profile`, `read-profile`, `inspect-profile`, `fix-profile`, `repair-profiles`, `set-mode`, `set-polling`, `set-dpi`, `set-led`, `set-fire`, `rebind`, `macro`, `os-mouse`, `listen`, `driver-status`, `reset-usb`).
- `crates/em624-config` (`em624-config`): OpenMouse-inspired native `eframe`/`glow` desktop GUI connected to `em624-driver` via `DriverClient` (OS local IPC with direct-USB fallback).
- `assets/`: Tracked application UI assets (`em624.ico`, `fonts/`, `damouse.png`, `screenshotOG/`).
- `reversed-shit/`: Gitignored extracted PE resources (bitmaps, cursor groups, dialogs, RCDATA, strings) and `decompiled_delphi/` from stock `EM624 Mouse.exe` (moved out of `assets/`).
- `markdowns/`: Non-agent-crucial documentation (`BUTTON_SPEC.md`, `LINUX.md`, `MIGRATION.md`); root retains `AGENTS.md`, `PLAN.md`, `README.md`, `TODO.md`.
- `scripts/probe_windows.ps1`: Zero-dependency PowerShell script for device discovery.
- `em624.pcap` / `em624-stock-apply.pcapng`: USBPcap traces confirming USB protocol packet exchange.

---

## 8. Current Project State & Known Issues

### Verified Functionality
- [x] Stock full-profile branch, stream writer, and control/chunk builders recovered from the Delphi executable.
- [x] Extracted 497 PE resources (`reversed-shit/` containing bitmaps, cursor groups, dialogs, INI, RCDATA, and `decompiled_delphi/`, moved from `assets/`).
- [x] Identified Sunplus MCU VID (`0x1BCF`) and PID (`0x08B8`).
- [x] Matched `0x40` and `0x41` Feature report framing to the attached mouse descriptor.
- [x] Isolated vendor configuration interface on `Page 0xFF00, Usage 0x01` (`MI_01&Col04`).
- [ ] Verify persistence across a power cycle; a USB error alone does not confirm a flash write.
- [x] Decoded 2048-byte profile binary format (DPI stages, colors, active stage masks).
- [x] Successfully write custom DPI levels and custom RGB LED colors into mouse hardware.
- [x] Decoded exact 12-key button mapping tables (Office mode `0x00C0` and Gaming mode `0x00F1`).
- [x] Reverse-engineered exact Sunplus checksum algorithm: `(sum ^ 0x5a) & 0xff` across 5 sectors.
- [x] Implemented `--buttons standard` and `--buttons keep` with live profile verification.
- [x] Built Windows Raw Input hardware packet sniffer (`listen` subcommand).
- [x] Reverse-engineered EEPROM macro bytecode format, `0x01F0..0x03EF` packed table, and `[0x10, msb, lsb, 0x00]` button bindings (`crates/em624-driver/src/macro_engine.rs`).
- [x] Reverse-engineered Fire Key registers (`0x0124..0x012C`), live `0x00A4` mode reload (`0x0F -> mode`), and LED footer commit (`0x40 0x01 0x07 0xB4 0x30 0x00 0x00 0x00`).
- [x] Split architecture into 3 binaries (`em624-driver`, `em624-cli` with embedded `diag`, `em624-config`) over OS local IPC with zero web protocols.
- [x] Created Linux non-root udev rules installer (`scripts/install_udev.sh`).

---

## 9. Next Milestones & Future Inspirations
- [x] **OpenMouse-Inspired 3-Component Architecture**: Separated `em624-driver`, `em624-config`, and `em624-cli` with embedded diagnostics (`em624-cli diag`).
- [ ] Trace Lift-Off Distance (LOD) and hardware angle-snapping register offsets in SPCP6662 DSP.
- [ ] Package cross-platform AppImage bundle for Linux desktop distributions.

---

## 10. Mandatory Optimization & Resource Budget Guidelines (Every Feature Request)

Whenever new features, UI controls, hardware registers, or driver modules are added, agents and contributors must strictly enforce the following optimization standards:

### 1. Memory Budget (Strict <= 10MB Working Set Target)
- **Continuous Working Set Trimming**: The application must remain under the **10 MB Working Set** RAM limit during steady-state execution.
- **Heap Compaction**: Every major user interaction (tab switch, modal close, profile save/load, flash) and periodic background tick must invoke `crate::platform::trim_working_set()`, ensuring Windows `HeapCompact` + `K32EmptyWorkingSet` + `SetProcessWorkingSetSize` or Linux `malloc_trim(0)` actively purges unreferenced heap pages to OS standby.
- **Texture Memory Hygiene**: Maintain crisp native resolution for UI textures (e.g. 600x600 mouse chassis) to prevent pixelation under HiDPI / display scaling (125%–200%), while immediately dropping CPU-side decode vectors (`drop(pixels)`, `drop(img)`) and invoking `trim_working_set()` post-upload so zero image decode memory lingers in the working set.
- **Zero Memory Leaks**: Prevent unbounded collections in logs, event sniffers, or macro banks. Rotate or prune buffers at strict boundaries.

### 2. Layout Scalability & Universal Responsiveness
- **Universal Scrolling**: Every tab, sub-view, and dialog must be wrapped in `egui::ScrollArea::both().auto_shrink([false, false])` or maintain natural vertical growth.
- **No Hardcoded Height Clamps**: Never clamp container panels with `allocate_ui_with_layout(..., ui.available_height())` as it causes elements (e.g. action buttons or chassis diagrams) to be clipped when display scaling (125% to 200%) or window cropping is active.
- **High-Contrast Themes**: All UI elements must maintain legible contrast across Pitch Black (OLED), Windows 11 Dark, and High-Contrast White palettes.
- **Typography Standards**: Never use decorative emoji glyphs or symbols that render as broken tofu boxes on non-standard Windows/Linux fonts. Use clean typographic labels and ASCII indicators.
- **Feature Status Transparency**: Any WIP or partially reverse-engineered feature must be explicitly badged in the window title and page heading with `[UNFINISHED]`.

### 3. Binary Size & Compiler Optimizations
- **Release Profile**: Retain `opt-level = 3`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, and `strip = true` in `Cargo.toml`. The compiled release binary must not exceed 5 MB.
- **Zero Webview Overhead**: Maintain 100% native offline Rust execution (`eframe`/`glow`). Do not add Electron, CEF, Webview2, or external JavaScript/Node runtimes to the desktop client.
- **No Markdown Files or Example Profiles in Shipped Packages**: Shipped `.zip` distribution bundles (`em624-windows-x64.zip`, `em624-windows-arm64.zip`, `em624-linux-x64.zip`) must NEVER include `.md` documentation files (such as `README.md`, `LINUX.md`, `MIGRATION.md`, `BUTTON_SPEC.md`, `PLAN.md`, etc.) or `exampleProfiles/`. Distribution archives must contain exclusively the three standalone binaries (`em624-driver`, `em624-config`, `em624-cli`, with `.exe` on Windows) and `LICENSE`.

### 5. Profile & File Immutability Rules
- **NEVER EVER modify `exampleProfiles/*.bin`**: The `.bin` profile files are the user's authentic daily hardware reference profiles. Treat all `.bin` files as strictly read-only.
- All driver mutations, fixes, exports, or test profiles must target `.em624` files or temporary paths, never altering `exampleProfiles/*.bin`.

### 6. Verification & Quality Gates
- **Format & Lint**: Every commit must pass `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` with zero warnings.
- **Automated Tests**: Maintain unit tests (`cargo test --workspace --locked`) covering checksum formulas, packet framing, IPC roundtrips, CLI parsing, and macro bytecodes.
- **Cross-Platform CI**: Ensure both Windows and Linux GitHub Actions runners complete with green build and packaging checks.
