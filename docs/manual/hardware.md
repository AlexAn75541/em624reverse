# Hardware Profile

Facts about the EM624 as used by the driver. **[Established]** = from the stock executable, USB descriptors, or captures. **[Code]** = what the Rust driver assumes. **[Unverified]** = not confirmed.

---

## Identity

- Product: E-DRA EM624 wired gaming mouse. USB VID `0x1BCF` (Sunplus Innovation), PID `0x08B8`. **[Established]**
- Controller: SunplusIT SPCP6651B MCU with SPCP6662 optical sensor. **[Established]** (stock app strings and project notes)
- Switches: Huano 50M. 7 buttons plus wheel.

### Button slots

The profile holds 12 four-byte button records per mode. The slot order is not the physical order (`MouseProfile::decode_button`):

| Slot | Physical button | Factory record (`STANDARD_BUTTON_TABLE`) |
|---|---|---|
| 1 | Button 1, Left | `01 01 00 00` |
| 2 | Button 5, Backward (Side 2) | `01 08 00 02` |
| 3 | Aux: Fire key | `06 92 00 1E` |
| 4 | Button 2, Right | `01 02 00 00` |
| 5 | Button 4, Forward (Side 1) | `01 10 00 00` |
| 6 | Button 6, DPI+ (top front) | `09 01 00 00` |
| 7 | Button 3, Middle (wheel click) | `01 04 00 00` |
| 8 | Aux, unused on EM624 | `09 00 00 00` |
| 9 | Button 7, DPI- (top back) | `09 02 00 00` |
| 10-12 | Unused | `00 00 00 00` |

See [BUTTON_SPEC.md](../../markdowns/BUTTON_SPEC.md) for the record format.

---

## USB interfaces

```
Device 1BCF:08B8
|- Interface 0 (MI_00): HID mouse, endpoint 0x81 IN
|     6-byte report [buttons, dX lo, dX hi, dY lo, dY hi, wheel]   (as decoded by the driver)
`- Interface 1 (MI_01): multi-collection HID
      Col01 keyboard, Col02 consumer, Col03 system,
      Col04 vendor (Usage Page 0xFF00, Usage 0x01): Feature 0x40/0x41, Input 0x42
```

All configuration reads and writes target `MI_01&Col04`. **[Established]** The project notes record that Feature reports sent to the other collections fail (`ERROR_GEN_FAILURE` on Windows, `-EPIPE` on Linux).

Interface 0 and the `Col01..Col03` collections are opened only for input listening (`open_input_endpoints`, `em624-cli listen`, `diag capture`, `telemetry`).

---

## Sensor orientation

Profile byte `0x0006` bits 7..6 select a coordinate rotation. Values below are from the project notes (AGENTS.md); the exact DSP behavior beyond the one verified setting is **[Unverified]**.

| Bits 7..6 | Example value | Rotation |
|---|---|---|
| `00` | `0x00` | 270 deg |
| `01` | `0x40`, `0x7F` | 180 deg: the value that gives correct tracking on this chassis |
| `10` | `0x80` | 90 deg |
| `11` | `0xC0` | 0 deg |

**[Code]** `apply_safe_profile`, `apply_standard_buttons`, and `apply_og_compat` force bytes `0x0005..0x0008` to `0F 7F 7F AF`. `em624-cli fix-orientation` (IPC `FixOrientation`) reads the profile from the mouse, applies the same fix, and writes it back.

---

## DPI steps

`DPI_STEPS` (`protocol.rs`) and `OFFICIAL_DPI_STEPS` (`profile.rs`) hold **15** steps, indices 0-14:

```
idx: 0   1   2   3   4    5    6    7    8    9    10   11   12   13    14
dpi: 200 400 600 800 1000 1200 1600 2000 2400 3200 4800 6400 8000 10000 12000
```

AGENTS.md lists 14 steps ending at 10000. The code, the `--level 0..=14` CLI check, and `clamp_dpi_nibbles` (max nibble 14) use 15 steps including 12000; this chapter follows the code. The table comes from the stock app's DFM strings. Whether every step is accepted by the sensor is **[Unverified]**.

Each stage stores its step index as one nibble in `0x002C..0x002E` (see [memory-map.md](memory-map.md)). Up to 6 stages exist; the active stage count is stored at `0x002B` as `count - 1`, and the current stage at `0x00A6` (low 3 bits). A nibble above 14 reads back as 8000 in the parsed view (`refresh_stages`).

---

## Polling rate

Polling rate is stored in `0x0004` bits 5..4 (`get_polling_rate`): `0` = 125 Hz, `1` = 250, `2` = 500, `3` = 1000. `set_polling_rate` also forces the top bits to `0xC0`. Measured rate can be checked with `em624-cli telemetry` or `diag capture`. Whether the MCU honors every value was not verified here.

---

## Lighting

Modes `0..6`: Breathing, Colorful, Rainbow, Flow, Waltz, 4-Seasons, Off. Speed has 8 UI steps; brightness is Full or Half. Storage offsets are in [memory-map.md](memory-map.md). Live changes use MCU RAM writes `0x07C4`/`0x07C5` then `0x07B4 <- 0x30`.

No lift-off distance or angle-snapping register was found in the stock executable. **[Unverified]** whether the sensor has them.
