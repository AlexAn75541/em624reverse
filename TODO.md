# TODO

Open work and honest status. Nothing is marked hardware-verified unless it was confirmed by captured packets, a readback diff and observation on the mouse.

## Working

- Three-binary workspace (`em624-driver`, `em624-cli`, `em624-config`) over local IPC with direct-USB fallback.
- 2048-byte profile codec. The 5-sector checksum `(sum ^ 0x5A) & 0xFF` matches all reference `.bin` files.
- Release CI builds `linux-x64`, `windows-x64`, `windows-arm64` zips (three binaries plus `LICENSE`).
- CLI: `telemetry`, `listen`, `diag`, `log-viewer`, profile and device commands.
- Debug logger writing to `em624/.logs/debug.log`.

## Needs verification on real hardware

Items marked `[UNFINISHED]` in the GUI.

1. **Button bindings**
   - Confirm bindings take effect after `Flash to Mouse` and after `Replug USB`.
   - Check slot numbering (`1, 4, 7, 2, 5, 9, 8`) for each physical switch with `em624-cli listen` or `telemetry`.
2. **LED**
   - Capture stock-app readbacks (`em624-cli diag probe`) for each mode (0..6), speed and brightness. Compare `0x00A7`, `0x0038`, `0x00A5`, `0x03F8..0x03FD`.
   - LED auto-sync is opt-in (`auto_sync_led`, default off).
3. **Polling rate**
   - Changing it has no measurable effect so far. Test whether the MCU needs `0x40 0x0E` (`em624-cli diag test-commit0e`), a USB replug, or another register. Measure with `em624-cli telemetry --seconds 5`.
4. **Fire key**
   - The driver writes `0x0124..0x012C`. Diff stock-app writes (`0x0122..0x012D`, `0x0130..0x01D7`) with `em624-cli diag diff`.
5. **OS pointer and wheel speed**
   - Test sliders, pointer precision, double-click speed and scroll lines on a Windows 11 session.
6. **USB soft replug**
   - `reset-usb` uses `USBDEVFS_RESET` on Linux and `cfgmgr32` disable/enable on Windows. Run on both.

## Open research

- Does a flash survive a power cycle? Compare `0x40 0x0E` against no commit (`diag test-commit0e` plus a USBPcap trace).
- Lift-off distance and angle snapping registers on the SPCP6662, if the stock app exposes them at all.
- Linux AppImage packaging (optional).
- Macro recording from live input (not implemented).
