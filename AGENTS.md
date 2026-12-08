# AGENTS.md

Guidance for agents and contributors working on the E-DRA EM624 mouse driver.

## Hard rules

- **Target hardware**: E-DRA EM624 wired gaming mouse, `VID 0x1BCF`, `PID 0x08B8` (Sunplus SPCP6662 sensor, SPCP6651B MCU). Features of the stock `EM624 Mouse.exe` should be studied and restored where possible.
- **Never modify `exampleProfiles/*.bin`.** They are read-only reference dumps. Write repairs and exports to `.em624` files or other paths.
- **Sniffing protocol**: after you start a capture (tshark, tcpdump, USBPcap script), end your turn. Your final message must end with exactly:
  `"Proceed to do [insert actions here] in the physical human side to complete the sniffing progress."`
- **Do not claim hardware verification** without captured packets, a readback diff and physical observation. Mark unverified work `[UNFINISHED]` in the GUI window title and page heading.

## Device facts

- Interface 0 (`MI_00`): standard HID mouse, endpoint `0x81`.
- Interface 1 (`MI_01`): keyboard, consumer and system collections plus `Col04` (`Usage Page 0xFF00`, `Usage 0x01`). All configuration reports (`0x40`, `0x41`) go to `Col04`.
- DPI: 15 steps, `200 .. 12000` (see `crates/em624-driver/src/profile.rs`). The code is the source of truth.
- Polling rates: 125, 250, 500, 1000 Hz.
- Profile: 2048 bytes, magic `1B CF 08 B8`.

Checksum for each sector: `(sum(bytes) ^ 0x5A) & 0xFF`.

| Sector | Bytes summed | Stored at |
|---|---|---|
| 0 | `0x0000..0x00A2` | `0x00A3` |
| 1 | `0x00A4..0x00BE` | `0x00BF` |
| 2 (Office buttons) | `0x00C0..0x00EF` | `0x00F0` |
| 3 (Gaming buttons) | `0x00F1..0x0120` | `0x0121` |
| Footer | `0x03F8..0x03FE` | `0x03FF` |

A bad Sector 0 checksum leaves the cursor working but disables button dispatch.

Safety clamps the driver applies: active-stage mask `& 0xDF` (stage 6 off), DPI nibbles within the table, byte `0x0006` set to `0x7F` (180 degree sensor orientation for this chassis).

Button tables hold 12 records of `[Type, P1, P2, P3]`. Office table at `0x00C0`, Gaming table at `0x00F1`, active mode at `0x00A4` (`0` Office, `1` Gaming). Edits are synchronised to both tables so buttons stay usable after a mode toggle.

Details: [`docs/manual/protocol.md`](docs/manual/protocol.md), [`docs/manual/memory-map.md`](docs/manual/memory-map.md), [`markdowns/BUTTON_SPEC.md`](markdowns/BUTTON_SPEC.md). Stock-app addresses and past findings: [`markdowns/HISTORY.md`](markdowns/HISTORY.md).

## Workspace

- `crates/em624-driver`: USB HID transport (`device.rs`, `protocol.rs`), profile codec (`profile.rs`), macro compiler (`macro_engine.rs`), IPC (`ipc.rs`, `client.rs`), USB reset, platform helpers, debug log.
- `crates/em624-cli`: CLI plus `diag`, `telemetry`, `listen`, `log-viewer`.
- `crates/em624-config`: `eframe`/`glow` GUI. Tabs in `src/gui/`.
- `assets/`: icon, fonts, chassis image. `reversed-shit/` and `extracted/` hold stock-app material (the former is gitignored).
- `scripts/`: `install_udev.sh`, `probe_windows.ps1`, `convert_profile.py`, `em624_tool.sh`.
- `docs/manual/`: user and technical docs. `markdowns/`: button spec, Linux notes, migration, history.
- Root docs: `README.md`, `PLAN.md`, `TODO.md`, this file.

The GUI and CLI talk to `em624-driver` over local IPC (Unix socket or Windows named pipe) and fall back to direct USB. No web protocols.

## Write path (current)

`device.rs` combines `0x40 0x05` register writes, segmented `0x40 0x07` + `0x41` streams, live mode reload for `0x00A4`, an LED footer commit, and `[0x10, msb, lsb, 0x00]` macro button records (macro bank `0x01F0..0x03EF`). The stock app's full-profile path sends `0x40 0x07`, 293 `0x41` chunks, then `0x40 0x0E`. Persistence across power cycles, reset timing and the role of `0x0D` are not established.

## Recovery for a dead-button mouse

1. Unplug, wait 5 s, replug.
2. `em624-cli apply-profile exampleProfiles/DailyUse.em624`
3. Stock utility: **Default**, then **Apply**.

## Resource and quality rules

- GUI working set target about 10 MB. Call `crate::platform::trim_working_set()` after tab switches, modal closes, profile load/save and flash. Drop decoded image buffers after texture upload. Bound all logs and buffers.
- Every tab and dialog scrolls (`egui::ScrollArea::both().auto_shrink([false, false])`). Do not clamp panels with `ui.available_height()`.
- Themes must stay legible: Pitch Black (OLED), Windows 11 Dark, High-Contrast White.
- No emoji or private-use glyphs in the UI. Use plain text labels.
- Release profile keeps `opt-level = 3`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Binary under 5 MB. No webview or JS runtime.
- Release zips contain only `em624-driver`, `em624-config`, `em624-cli` (`.exe` on Windows) and `LICENSE`. No `.md` files or example profiles.
- Before committing: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`.
