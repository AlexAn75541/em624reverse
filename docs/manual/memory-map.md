# 2048-Byte Profile Memory Map

Layout of the 2048-byte profile (`.bin` / `.em624`) and of the MCU memory read with `0x40 0x09`. Offsets below are what `crates/em624-driver/src/profile.rs` reads and writes.

> **Code vs AGENTS.md.** AGENTS.md section 4 lists several fields at other offsets (active-stage mask at `0x0004`, LED speed/brightness/mode at `0x0007`/`0x0008`/`0x0018`, DPI colors at `0x003C`, 4 bytes per stage). The driver uses the offsets in this chapter, and its unit tests run against the example profiles. The older offsets are not used by the driver and are not documented as fact here. Confidence labels: **[Code]** = implemented and exercised by tests or by flashing; **[Unverified]** = not confirmed on hardware.

---

## Overview

```
Offset            Size   Field
0x0000-0x0003     4      Magic 1B CF 08 B8                                  [Code]
0x0004            1      Polling rate (bits 5..4); other bits forced to 0xC0/0x0F by setters
0x0005-0x0008     4      Sensor bytes; driver forces 0F 7F 7F AF (0x0006 = orientation)
0x002B            1      DPI stage count - 1 (0..5)
0x002C-0x002E     3      DPI step indices, one nibble per stage
0x0039-0x0056     30     Breathing palette (label only, not decoded by the driver)
0x0057-0x0068     18     DPI stage RGB, 3 bytes per stage (R,G,B)
0x006F-0x0081     19     Device name string (read as bytes 111..129, NUL terminated)
0x00A3            1      Checksum, sector 0 (0x0000..0x00A2)
0x00A4-0x00BE     27     Mode / LED / DPI control registers
0x00BF            1      Checksum, sector 1 (0x00A4..0x00BE)
0x00C0-0x00EF     48     Office button table (12 x 4 bytes)
0x00F0            1      Checksum, Office table
0x00F1-0x0120     48     Gaming button table (12 x 4 bytes)
0x0121            1      Checksum, Gaming table
0x0122-0x012D     12     Fire key parameters
0x0130-0x01D7     168    Fire key bytecode (written as a block; not decoded)
0x01F0-0x03EF     512    Hardware macro area (packed bytecode)
0x03F0-0x03FE     15     LED footer; 0x03F8 = LED speed, 0x03F9 = brightness
0x03FF            1      Checksum, footer (0x03F8..0x03FE)
0x0400-0x07FF     1024   Extended macro bank / padding
```

Region names used by `em624-cli diag diff` are in `protocol::region_label`.

---

## Fields

### Magic (`0x0000..0x0003`)
`1B CF 08 B8`. Profiles without it are rejected by `MouseProfile::from_bytes` and by the IPC server.

### Polling rate and sensor bytes (`0x0004..0x0008`)
- `0x0004` bits 5..4: `0`=125, `1`=250, `2`=500, `3`=1000 Hz. `set_polling_rate` writes `(old & 0x0F) | 0xC0 | rate<<4`; `apply_safe_profile` writes `(old & 0x30) | 0xCF`.
- `0x0005..0x0008`: forced to `0F 7F 7F AF` by `apply_safe_profile`, `apply_standard_buttons`, `apply_og_compat`. `0x0006` bits 7..6 are the orientation (see [hardware.md](hardware.md)). The meaning of the other three bytes is **[Unverified]**.

### DPI (`0x002B`, `0x002C..0x002E`, `0x0057..0x0068`, `0x00A6`)
- `0x002B` = stage count - 1, clamped to `0..5`.
- Nibbles: `0x002C` low = stage 1, high = stage 2; `0x002D` low = stage 3, high = stage 4; `0x002E` low = stage 5, high = stage 6. Each nibble indexes the 15-step DPI table (0-14, 200-12000).
- Colors: stage `n` (0-based) at `0x0057 + 3n`, bytes R, G, B.
- `0x00A6` low 3 bits: currently selected stage (0-based), clamped to the stage count.
- The Sector 0 checksum covers these bytes, so a change to `0x002B`..`0x0068` needs a new `0x00A3`.

### Device name (`0x006F`)
ASCII, e.g. `USB Gaming Mouse`. Read-only in practice.

### Sector 1 control registers (`0x00A4..0x00BE`)
| Offset | Use | Status |
|---|---|---|
| `0x00A4` | Active mode, low nibble: `0` = Office, nonzero = Gaming. Setters write `0x00`/`0x01`. `0x0F` is used transiently as a reload pulse. | [Code] |
| `0x00A5` | LED mode: `0x80` OR `(mode+1)`, mode `0..6` (Breathing, Colorful, Rainbow, Flow, Waltz, 4-Seasons, Off). Value without bit 7, or low nibble 0 or >=7, reads as Off. | [Code] |
| `0x00A6` | Selected DPI stage (low 3 bits) | [Code] |
| `0x00A7` | Printed by `diag inspect`/telemetry as "brightness"; not written by setters | [Unverified] |
| `0x00A8`, `0x00AA` | Set with the mode: Gaming `0x0F`/`0x18`, Office `0x00`/`0x00` | [Code], meaning [Unverified] |

### LED speed and brightness (footer)
- `0x03F8`: speed, stored as `8 - step` (UI step 1 = slowest = `7`, step 8 = fastest = `0`).
- `0x03F9`: bit 7 = Half brightness; low bits default `0x04`.
- Live copies are written to MCU RAM `0x07C4` / `0x07C5` with commit `0x07B4 <- 0x30`.
- `em624-cli inspect-profile` and `telemetry` print "speed" from `0x0038` and "brightness" from `0x00A7`. These do not match the setters (`0x03F8`/`0x03F9`) and should be treated as unreliable until reconciled. **[Unverified]**

### Fire key (`0x0122..0x012D`)
Three modes at `0x0124 + 3*m` (m = 0..2): byte 0 = repeat count - 1, bytes 1-2 = interval in ms, big-endian. `set_fire_key` also zeroes `0x0122`, `0x0123`, `0x012D`. Source: stock EXE functions near `0x00566f91` and `0x0058b8e7`. `0x0130..0x01D7` is copied as a block when flashing.

### Footer (`0x03F0..0x03FF`)
LED footer written with its own `0x07` stream. `VERIFIED_FOOTER` (`07 04 00 00 00 00 00 51`) is the footer found in the reference profile; `sanitize_buttons` can overwrite `0x03F8..0x03FF` with it.

### Macro areas
`0x01F0..0x03EF` holds the packed hardware macros referenced by button records of type `0x10`. `0x0400..0x07FF` is written during a full flash. See [macros.md](macros.md).

---

## Button tables

Two tables of 12 records x 4 bytes: Office at `0x00C0`, Gaming at `0x00F1`. Record at `table + 4*(slot-1)`. Record format, slot-to-button mapping, and type codes: [BUTTON_SPEC.md](../../markdowns/BUTTON_SPEC.md) and [hardware.md](hardware.md).

`apply_standard_buttons` copies the factory table (`STANDARD_BUTTON_TABLE`) into both tables and sets `0x00A4 = 0x01`.
`set_button_binding` writes one slot to both tables; `set_mode_button_binding` writes one table.

---

## Immutability

`MouseProfile::save_file` refuses any path under `exampleProfiles/` that ends in `.bin`. Write changed profiles to `.em624` or another path. Saves go through a temp file and rename.
