# Project status

This page tracks open work. See the [manual](docs/manual/README.md) for usage and [reverse-engineering history](markdowns/HISTORY.md) for earlier observations. Hardware verification requires captured packets, a readback diff, and observed mouse behavior.

## Implemented

- Three-binary workspace (`em624-driver`, `em624-cli`, `em624-config`) over local IPC with direct-USB fallback.
- 2048-byte profile codec with five checksummed sectors. Checksums are validated against reference dumps; that does not verify live hardware writes.
- Release CI builds the `linux-x64`, `windows-x64`, and `windows-arm64` ZIPs (three binaries plus `LICENSE`) and a Windows x64 Inno Setup installer.
- CLI: `telemetry`, `listen`, `diag`, `log-viewer`, profile and device commands.
- Debug logger writing to `em624/.logs/debug.log`.

## Needs verification on real hardware

Polling rate and Fire Key are explicitly marked `[UNFINISHED]` in the GUI. The other checks below also need hardware evidence.

Passive artifacts checked: `live_dump.bin` matches `exampleProfiles/DailyUse.em624` byte-for-byte. In `raw.pcapng`, 223 mouse-endpoint reports have a median 4.001 ms spacing (206 of 222 intervals fall between 3.5 and 4.5 ms), consistent with about 250 Hz in that capture; it does not test a rate change. `em624-stock-apply.pcapng` contains 18 outbound HID reports and successful USB transfer completions, including writes to `0x00A4`; it does not establish physical behavior, persistence, or Fire Key behavior.

1. **Button bindings**
   - Confirm bindings take effect after `Flash to Mouse` and after `Replug USB`.
   - Check slot numbering (`1, 4, 7, 2, 5, 9, 8`) for each physical switch with `em624-cli listen` or `telemetry`.
2. **LED**
   - Capture stock-app readbacks (`em624-cli diag probe`) for each mode (0..6), speed and brightness. Compare `0x00A7`, `0x0038`, `0x00A5`, `0x03F8..0x03FD`.
   - LED auto-sync is opt-in (`auto_sync_led`, default off).
3. **Polling rate**
   - Changing it has no measurable effect so far. Test whether the MCU needs `0x40 0x0E` (`em624-cli diag test-commit0e`), a USB replug, or another register. Measure with `em624-cli telemetry --seconds 5`.
4. **Fire key**
   - Fire Key fields are staged at `0x0124..0x012C`. Diff stock-app writes (`0x0122..0x012D`, `0x0130..0x01D7`) with `em624-cli diag diff`.
5. **OS pointer and wheel speed**
   - Test sliders, pointer precision, double-click speed and scroll lines on a Windows 11 session.
6. **USB soft replug**
   - `reset-usb` uses `USBDEVFS_RESET` on Linux and `cfgmgr32` disable/enable on Windows. Run on both.

## Open research

- Does a flash survive a power cycle? Compare `0x40 0x0E` against no commit (`diag test-commit0e` plus a USBPcap trace).
- Lift-off distance and angle snapping registers on the SPCP6662, if the stock app exposes them at all.
- Linux AppImage packaging (optional).
- Macro recording from live input (not implemented).
