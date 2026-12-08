# USB HID Protocol & Checksums

This chapter describes the host-side HID protocol as implemented in `crates/em624-driver/src/{protocol,device}.rs`. A host command does not by itself show what the MCU does with it.

Labels: **[Established]** = backed by the stock executable, the USBPcap traces, or hardware readback. **[Code]** = implemented in the Rust driver, not independently confirmed. **[Unverified]** = meaning unknown.

---

## HID Feature Reports

The EM624 (`1BCF:08B8`) exposes a vendor collection on USB interface 1 (`MI_01&Col04` on Windows): Usage Page `0xFF00`, Usage `0x01`. Its descriptor declares two Feature reports (`0x40`, `0x41`; 7 payload bytes plus ID each) and one Input report (`0x42`; 3 payload bytes plus ID). **[Established]** The descriptor gives framing only, not opcode meaning.

Device selection (`Em624Device::find_candidate`) prefers usage page `0xFF00` or a path containing `&col04`. If the vendor collection cannot be identified that way, it falls back to a matching interface 1 / `hidraw1`, then to a VID/PID match. A fallback is not proof that the handle can send configuration reports.

### Report 0x40: control (8 bytes)

```
Byte: 0     1       2         3         4         5         6    7
      0x40  opcode  addr MSB  addr LSB  len MSB   len LSB   0    0
```

The layout above is for opcodes `0x07` and `0x09`. Other opcodes reuse the payload bytes differently (see table).

| Opcode | Report as built by the driver | Use | Status |
|---|---|---|---|
| `0x01` | `40 01 AH AL VV 00 00 00` | MCU RAM write: byte `VV` to RAM address `AH:AL`. Used for LED speed (`0x07C4`), brightness (`0x07C5`), commit (`0x07B4 <- 0x30`). | Stock builder `0x005b7e18`; LED sequence from `cb_MCULEDNumChange` **[Established]** (static) |
| `0x05` | `40 05 AH AL D0 D1 D2 N` | Direct register write of 1-3 bytes (`N` = count in byte 7). | Seen in `em624-stock-apply.pcapng`; **[Established]** |
| `0x07` | `40 07 AH AL LH LL 00 00` | Prepare a streamed write of `L` bytes at address `A`. | **[Established]** |
| `0x09` | `40 09 AH AL LH LL 00 00` | Prepare a streamed read. `40 09 00 00 08 00 00 00` reads 2048 bytes. | **[Established]** |
| `0x0D` | `40 0D 00 00 00 00 00 00` | Rust sends it as a "chip ID" query, then reads Feature `0x41`. Response meaning not documented. | **[Code]** / **[Unverified]** |
| `0x0E` | `40 0E 00 00 00 00 00 00` | Sent by the stock app after the full-profile stream. Effect not verified. | **[Unverified]** |

`0x0E` is available as `em624-cli diag test-commit0e`. Rust's flash path does not send it.

### Report 0x41: data chunks (8 bytes)

```
Byte: 0     1..7
      0x41  7 payload bytes
```

- A 2048-byte profile is `2048 / 7 = 292` full chunks plus one 4-byte chunk, **293 chunks** in one stream (`TOTAL_CHUNKS`). **[Established]**
- Writes (`write_chunked_region`): a short final chunk is padded with `0xFF`. The stock routine reuses a buffer for the remainder instead.
- Reads: the driver issues `0x40 0x09`, waits 15 ms, then calls GetFeature `0x41` 293 times (4 ms between calls) and truncates to 2048 bytes. `read_registers(offset, len)` does the same for an arbitrary range.
- Driver timing: 12 ms after each control report, 8 ms after each write chunk, 25 ms/40 ms in the DPI/mode reload pulses. The minimum timing the MCU accepts is **[Unverified]**.

### Input report 0x42

Declared in the descriptor (3 payload bytes). `em624-cli diag capture` logs these packets as `vendor-42`. Meaning **[Unverified]**.

### Mouse input (interface 0)

`decode_mouse_hid_report` reads the 6-byte MI_00 report `[buttons, dX lo, dX hi, dY lo, dY hi, wheel]` (16-bit little-endian X/Y). It also accepts 3- and 4-byte boot-style reports. `motion()` (used by `diag`) accepts only the 6-byte form.

---

## Checksums

The MCU is reported to reject or ignore a profile with a bad sector checksum; with a bad sector 0 checksum, tracking works but buttons do not. **[Established]** per project notes (AGENTS.md).

```
checksum = (sum(sector_bytes) ^ 0x5A) & 0xFF
```

| Sector | Bytes summed | Stored at |
|---|---|---|
| 0 (header, DPI, colors) | `0x0000..0x00A2` (163) | `0x00A3` |
| 1 (mode/LED control) | `0x00A4..0x00BE` (27) | `0x00BF` |
| Office buttons | `0x00C0..0x00EF` (48) | `0x00F0` |
| Gaming buttons | `0x00F1..0x0120` (48) | `0x0121` |
| Footer | `0x03F8..0x03FE` (7) | `0x03FF` |

Implemented in `protocol::checksum` / `verify_checksums` and `MouseProfile::recalculate_checksums`. Every `MouseProfile` setter recalculates all five.

---

## Stock and Rust Write Paths

**Stock static evidence:** `extracted/EM624 Mouse.exe` (SHA-256 `34a0f5d0b1efa955fdbfa5319eecb2145c143f26b4f82125e52e2c1f84375604`). Addresses are PE virtual addresses.

| Address | Observation |
|---|---|
| `0x005a02e0` | One stock branch calls `0x005b888c` with offset `0` and length `0x800`, then `0x0055c744`. |
| `0x005b88f3` | Calls the `0x40` builder at `0x005b7e18` with opcode `0x07`. Length byte order confirmed at `0x005b88bd`-`0x005b88d1` and `0x005b7e3c`-`0x005b7e49`. |
| `0x005b89f0`, `0x005b8ae0` | Call the `0x41` chunk builder at `0x005b7e8c`. |
| `0x0055c784`-`0x0055c789` | Loads opcode `0x0E` (not `0x0D`), calls `0x005b7e18` with zero payload fields. |

**Current Rust** ([`write_profile_with_progress`](https://github.com/AlexAn75541/em624reverse/blob/main/crates/em624-driver/src/device.rs)) does not reproduce the stock single stream. Order:

1. `0x40 0x05` register writes, 3 bytes each: `0x0000..0x00A3`, then `0x00A4..0x00BF`.
2. `0x07`/`0x41` streams: `0x00C0..0x0121`, `0x0122..0x012D`, `0x0130..0x01D7`, `0x01D8..0x03EF`, `0x03F0..0x03FF`, `0x0400..0x07FF`.
3. LED RAM commit (`0x07C4`, `0x07C5`, `0x07B4 <- 0x30`), then a DPI reload pulse (`0x00A6` moved off and back), then the mode reload pulse (`0x00A4 <- 0x0F`, 40 ms, `<- mode`).

It sends no `0x0E`. A successful host transfer or the absence of a USB error does not prove persistence.

Partial/live paths (also in `device.rs`): `sync_led_lighting`, `sync_keybinds_live`, `sync_dpi_live`, `switch_mode_live`. Their register sequences were taken from stock functions and `em624-stock-apply.pcapng` frames (see the doc comments in the source); they are **[Code]**.

**Linux USB reset [UNFINISHED]:** `reset-usb` and the GUI Reset USB resolve the EM624's `/dev/bus/usb/BBB/DDD` node from the hidraw sysfs entry, check the device descriptor VID/PID, and issue `USBDEVFS_RESET`. It needs write access to that node and does not elevate privileges. On Windows a PnP-based soft replug is used. This is a bus reset, not a power cycle. A successful reset does not show that buttons became active.

**Observed WarThunder -> DailyUse transition:** After applying `DailyUse.bin`, device readback matched the file, but both side buttons still sent WarThunder's Gaming bindings (`Ctrl+Numpad1`, `Ctrl+Numpad2`). After unplug/replug, readback was unchanged and the side buttons sent the stored DailyUse bindings (`Meta+D`, `Shift+Meta+S`). This shows persistence and activation after reconnect for that transition. It says nothing about what `0x0E` does.
