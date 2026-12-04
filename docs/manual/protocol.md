# USB HID Protocol & Checksum Architecture

This chapter describes the host-side HID protocol recovered from the stock utility and the Rust driver. A host-side command does not by itself establish what the MCU does with it.

---

## HID Feature Reports

The attached EM624 (`1BCF:08B8`) declares vendor Usage Page `0xFF00`, Usage `0x01` on USB interface 1 (`MI_01&Col04` on Windows). Its HID descriptor declares two Feature reports (`0x40`, `0x41`, each seven payload bytes plus ID) and one Input report (`0x42`, three payload bytes plus ID). The descriptor establishes framing, not opcode semantics.

### Feature Report 0x40: Control Dispatcher (8 Bytes)

Address and length are big-endian in the prepare-write/read header. Other opcodes can use a different payload layout.

```
┌──────┬────────┬────────────┬────────────┬────────────┬────────────┬──────────┬──────────┐
│ Byte0│ Byte 1 │   Byte 2   │   Byte 3   │   Byte 4   │   Byte 5   │  Byte 6  │  Byte 7  │
├──────┼────────┼────────────┼────────────┼────────────┼────────────┼──────────┼──────────┤
│ 0x40 │ Opcode │ Addr (MSB) │ Addr (LSB) │  Len (MSB) │  Len (LSB) │ Reserved │ Reserved │
└──────┴────────┴────────────┴────────────┴────────────┴────────────┴──────────┴──────────┘
```

#### Documented Control Opcodes:

| Opcode | Example report | Observed host use |
|---|---|---|
| `0x07` | `40 07 00 00 08 00 00 00` | Prepare a 2048-byte write at offset zero. |
| `0x09` | `40 09 00 00 08 00 00 00` | Prepare a 2048-byte read at offset zero. |
| `0x0E` | `40 0E 00 00 00 00 00 00` | Sent after the stock full-profile stream. Commit/reset behavior remains unverified. |

The examined stock full-profile branch does not establish a separate `0x0D` soft-apply step.

---

### Feature Report 0x41: Streaming Data Chunks (8 Bytes)

The Sunplus MCU transfers profile payload memory in **7-byte slices**:

```
┌──────────┬──────────┬──────────┬──────────┬──────────┬──────────┬──────────┬──────────┐
│  Byte 0  │  Byte 1  │  Byte 2  │  Byte 3  │  Byte 4  │  Byte 5  │  Byte 6  │  Byte 7  │
├──────────┼──────────┼──────────┼──────────┼──────────┼──────────┼──────────┼──────────┤
│   0x41   │ Payload0 │ Payload1 │ Payload2 │ Payload3 │ Payload4 │ Payload5 │ Payload6 │
└──────────┴──────────┴──────────┴──────────┴──────────┴──────────┴──────────┴──────────┘
```

- Total profile length: **2048 bytes**.
- Full chunks: `2048 / 7 = 292` full 7-byte chunks (`2044` bytes).
- Remainder chunk: `2048 % 7 = 4` profile bytes. Rust fills unused bytes with `0xFF`; the stock routine copies the remainder into a reused buffer.
- A single 2048-byte stream uses **293 chunks**. The current Rust path splits the profile into separate writes.
- Rust waits 12 ms after each prepare report and 8 ms after each chunk. Minimum safe device timing is unverified.

---

## 5-Sector Hardware Checksum Algorithm

The Sunplus SPCP6651B microcontroller validates five distinct profile sectors. If **any** sector checksum is invalid, the MCU disables button event dispatches or rejects the EEPROM write.

### Universal Formula:
```
Sector_Checksum = (SUM(Sector_Bytes) ^ 0x5A) & 0xFF
```

### The 5 Checksum Sectors:

```
0x0000 ┌────────────────────────────────────────────────────────┐
       │ Sector 0: Header, Magic, DPI, Colors (163 bytes)        │
0x00A2 ├────────────────────────────────────────────────────────┤
0x00A3 │ [CHECKSUM 0] = (sum(0x0000..0x00A2) ^ 0x5A) & 0xFF    │
       ├────────────────────────────────────────────────────────┤
       │ Sector 1: Mode & Polling Control Registers (27 bytes)   │
0x00BE ├────────────────────────────────────────────────────────┤
0x00BF │ [CHECKSUM 1] = (sum(0x00A4..0x00BE) ^ 0x5A) & 0xFF    │
       ├────────────────────────────────────────────────────────┤
       │ Sector 2: Office Mode Button Table (48 bytes)          │
0x00EF ├────────────────────────────────────────────────────────┤
0x00F0 │ [CHECKSUM 2] = (sum(0x00C0..0x00EF) ^ 0x5A) & 0xFF    │
       ├────────────────────────────────────────────────────────┤
       │ Sector 3: Gaming Mode Button Table (48 bytes)          │
0x0120 ├────────────────────────────────────────────────────────┤
0x0121 │ [CHECKSUM 3] = (sum(0x00F1..0x0120) ^ 0x5A) & 0xFF    │
       ├────────────────────────────────────────────────────────┤
       │ Profile Body / Macro Bytecode Storage                   │
       │ ...                                                    │
0x03F8 ├────────────────────────────────────────────────────────┤
       │ Sector 4: Hardware Footer Table (7 bytes)              │
0x03FE ├────────────────────────────────────────────────────────┤
0x03FF │ [CHECKSUM 4] = (sum(0x03F8..0x03FE) ^ 0x5A) & 0xFF    │
0x0400 └────────────────────────────────────────────────────────┘
```

```rust
// Verified Implementation in src/profile.rs:
fn calculate_checksum(slice: &[u8]) -> u8 {
    let sum: u32 = slice.iter().map(|&b| b as u32).sum();
    ((sum ^ 0x5A) & 0xFF) as u8
}
```

---

## Stock and Rust Write Paths

**Stock static evidence:** `extracted/EM624 Mouse.exe` (SHA-256 `34a0f5d0b1efa955fdbfa5319eecb2145c143f26b4f82125e52e2c1f84375604`). Addresses below are loaded PE virtual addresses.

| Address | Observation |
|---|---|
| `0x005a02e0` | One stock branch calls `0x005b888c` with offset `0` and length `0x800`, then calls `0x0055c744`. |
| `0x005b88f3` | Calls the `0x40` builder at `0x005b7e18` with opcode `0x07`. Assembly at `0x005b88bd`–`0x005b88d1` and `0x005b7e3c`–`0x005b7e49` confirms length byte order. |
| `0x005b89f0`, `0x005b8ae0` | Call the `0x41` chunk builder at `0x005b7e8c`. |
| `0x0055c784`–`0x0055c789` | Loads opcode `0x0E`, not `0x0D`, then calls `0x005b7e18` with zero payload fields. |

**Current Rust:** [`write_profile_with_progress`](../../src/device.rs) combines direct `0x05` register writes, segmented `0x07`/`0x41` streams, and optional LED commands. It sends no explicit final `0x0D` or `0x0E`. Neither a successful host transfer nor a USB error proves EEPROM persistence.

**Linux GUI USB reset [UNFINISHED]:** Flash requests a USB reset only after a successful write. **Reset USB** requests the same operation without writing a profile. Both require write access to the selected EM624's `/dev/bus/usb/BBB/DDD` node; neither elevates privileges. This is a USB bus reset, not a power cycle or a USB/IP detach/attach. A successful reset does not establish button activation.

**Observed WarThunder → DailyUse transition:** After applying `DailyUse.bin` in the Rust app, the 2,048-byte device readback matched that file, but both side buttons still emitted WarThunder's Gaming bindings (`Ctrl+Numpad1` and `Ctrl+Numpad2`). After unplugging and reattaching, the readback was unchanged and the side buttons emitted the stored DailyUse Gaming bindings (`Meta+D` and `Shift+Meta+S`). This verifies persistence and activation after reconnect for this transition, not the effect of `0x0E`. Verify the stock post-stream command on hardware before changing the Rust write sequence.
