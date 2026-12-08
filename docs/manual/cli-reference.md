# CLI Command Reference (`em624-cli`)

Use `em624-cli` to inspect profiles offline, configure the mouse, or collect diagnostics. Device requests use local IPC when available, falling back to direct USB HID on transport errors. See [Architecture](driver-internals.md) for the fallback boundary. Run `em624-cli <command> --help` for exact options.

Global flags available on every command:
- `--direct`: Bypass `em624-driver` local IPC and communicate directly with USB HID.
- `--socket <PATH>`: Custom Unix socket (Unix) or Named Pipe (Windows) endpoint.
- `--vid <VID>` / `--pid <PID>`: Override target USB VID/PID (default `0x1BCF:0x08B8`).
- `-v, --verbose`: Enable verbose timestamped debug logging to `em624/.logs/debug.log` and `stderr` (or set `EM624_DEBUG=1`).

---

## Commands Overview

```text
driver-status     Query em624-driver IPC daemon and connected mouse status
list              Enumerate all connected USB HID devices (highlights 1BCF:08B8)
inspect-profile   Decode a 2048-byte .bin or .em624 profile file and check 5 checksums
apply-profile     Flash a 2048-byte profile (.em624 or .bin) to mouse hardware
read-profile      Save the device's current 2048-byte profile
probe             Live probe of connected mouse hardware state
convert-profile   Repair/convert a .bin profile to safe .em624 (never touches *.bin)
convert-all       Batch-convert all .bin profiles in a directory to .em624
fix-orientation   Enforce 180-deg SPCP6662 sensor orientation (0x0006 = 0x7F)
export            Export a 2048-byte stock-compatible .bin file
set-mode          Switch active mode ('gaming' | 'office') offline or live
set-polling       Set profile polling rate (125 | 250 | 500 | 1000 Hz; hardware effect unverified)
set-dpi           Configure DPI stages, calibrated levels (0..=14), RGB colors
set-led           Configure LED mode, speed (1..=8), and brightness (full | half)
set-fire          Set Fire Key burst count and interval (modes 1–3; hardware effect unverified)
rebind            Rebind button slot (1..=12) on --mode both|gaming|office
macro             Manage macro banks (27,200B) and pack/unpack EEPROM 0x01F0..0x03EF
os-mouse          Read or apply OS-level pointer speed, precision, double-click, wheel
reset-usb         Soft-unplug & replug EM624 USB (Linux usbfs / Windows PnP)
telemetry         Deep system/EEPROM check + live raw & converted capture report
listen            Live raw input packet sniffer (alias: sniff)
log-viewer        Stream em624/.logs/debug.log in real time
diag              Embedded low-level diagnostic suite (list, probe, inspect, diff, capture, suite, test-commit0e)
```

---

## Examples

### Measure input timing

`telemetry` estimates report rate and jitter from motion events observed by the host. It does not independently verify the USB polling schedule. Keep the mouse moving during the sample.

```bash
# System and device checks without live input capture
em624-cli --verbose telemetry --no-capture

# 10-second live capture (move mouse + click buttons) and save full raw+converted JSON
em624-cli telemetry --seconds 10 --out telemetry_report.json

# Export CSV containing both raw_hex and decoded fields
em624-cli telemetry --seconds 5 --out telemetry_capture.csv
```

### USB Soft-Replug (`reset-usb`)
```bash
em624-cli reset-usb
```

### Profile Inspection, Recovery & Button Rebinding
```bash
# Flash the DailyUse reference with standard button assignments (from repo root)
em624-cli apply-profile exampleProfiles/DailyUse.em624 --buttons standard

# Bind Gaming table slot 2 to Space without editing the Office table
em624-cli rebind --slot 2 --mode gaming --action key:space --live

# Capture the current profile and compare it with an earlier backup
em624-cli diag probe after.em624
em624-cli diag diff before.em624 after.em624
```
