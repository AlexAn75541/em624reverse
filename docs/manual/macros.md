# Macro Manager & Hardware Macro Bytecode Guide

The E-DRA EM624 stores onboard hardware macros in a packed **512-byte EEPROM region at offsets `0x01F0..0x03EF`**, triggered directly by button records in the Office (`0x00C0..0x00EF`) or Gaming (`0x00F1..0x0120`) button tables.

---

## Part 1: Step-by-Step Usage in `em624-config` (GUI)

### Step 1 — Create or Select a Macro
1. Open the **Macro Manager** tab from the centered top bar.
2. Click **New Macro** under **Macro Library** (or pick an existing macro such as `Burst Fire`, `Quick Scope`, or `Double Jump`).
3. Edit the **Name** field at the top of the **Macro Sequence Timeline**.

### Step 2 — Build Action Steps
Use the pickers below the timeline to compose sequences cleanly:
- **+ Add Key**: Appends `Key Down -> Delay -> Key Up` for the selected key (Space, Enter, Esc, Tab, Backspace, `A..Z`, `0..9`, `F1..F12`).
- **+ Add Click**: Appends `Mouse Down -> Delay -> Mouse Up` (`Left`, `Right`, `Middle`, `Forward`, `Backward`).
- **+ Add Delay**: Inserts a standalone pause using **Default Step Timing** (50 ms, Custom 10..2550 ms, or 10 ms tick).
- Edit individual `Delay` durations directly inside the timeline or click `X` to remove a step.
- Watch the **EEPROM Macro Budget** bar at the top: all non-empty macros share the **512-byte (`0x01F0..0x03EF`)** hardware limit.

### Step 3 — Choose Playback / Loop Mode
In **Execution & Storage** on the right:
- **Play Once**: Executes 1 time (`RepeatCount(1)` -> `0xFD 0x01 0xFE`).
- **Hold Until Released**: Loops continuously while the physical mouse button is held down (`0xFB`).
- **Repeat N Times**: Loops `1..=250` times (`0xFD <N> 0xFE`).
- **Stop on Next Key**: Loops until another key/button press interrupts it (`0xFC`).

### Step 4 — Pack Macros & Bind to a Mouse Button
1. Click **Save Macro Bank to Disk** (saves `em624/.cache/macros.bin`, 27,200 bytes) and **Sync to Mouse Profile** (packs bytecode into `0x01F0..0x03EF` and recalculates all 5 EEPROM checksums).
2. Switch to **Game Mode** or **Office Mode**.
3. Click the physical button slot you want to trigger the macro (for example Button `[4] Forward` or `[5] Backward`).
4. In the remapping modal, choose category **Macro**, select your macro (shown as `Macro #N: Name (K steps, XB @0x01F0)`), and click **Done Keybinding**.

### Step 5 — Flash to Mouse Hardware
1. Click **Flash to Mouse** in the bottom bar.
2. If the mouse needs a clean re-enumeration after flashing button tables, click **Replug USB** next to Flash (or unplug/replug USB for 5 seconds).

---

## Part 2: Step-by-Step Usage in `em624-cli`

```bash
# 1. Add a macro to a 27,200-byte macro bank file
#    Step tokens: kd:<key>, ku:<key>, md:<btn>, mu:<btn>, d:<ms>
em624-cli macro add em624/.cache/macros.bin \
  --name "JumpThrow" \
  --steps "kd:space,d:30,ku:space,d:40,md:left,d:30,mu:left" \
  --cycle once

# 2. List all macros in the bank
em624-cli macro list em624/.cache/macros.bin

# 3. Pack the bank into a .em624 profile AND bind Macro #0 to Forward (slot 2)
em624-cli macro pack em624/.cache/macros.bin exampleProfiles/DailyUse.em624 \
  --output exampleProfiles/MacroTest.em624 \
  --bind-macro 0 \
  --slot 2

# 4. Flash to hardware (and optionally verify)
em624-cli apply-profile exampleProfiles/MacroTest.em624 --buttons keep

# 5. Inspect embedded hardware macros inside any saved or read-back profile
em624-cli macro unpack exampleProfiles/MacroTest.em624
```

Cycle flags for `--cycle`: `once`, `hold`, `release`, or `repeat:<1..250>`.

---

## Part 3: Hardware EEPROM Format & Bytecode Reference

### Button Trigger Record (`0x00C0..0x00EF` / `0x00F1..0x0120`)
When a button triggers a hardware macro, its 4-byte button record is:
```
[0x10, Offset_MSB, Offset_LSB, 0x00]
```
For example, `[0x10, 0x01, 0xF0, 0x00]` jumps the MCU to EEPROM offset `0x01F0`.

### EEPROM Packed Macro Bytecode (`0x01F0..0x03EF`, 512 Bytes)
Recovered from `EM624 Mouse.exe` (`0x0058eccc` / `0x00595820`):

| Action | Opcode(s) | Notes |
|---|---|---|
| Left Click Down / Up | `0xA1` / `0x21` | 1 byte |
| Right Click Down / Up | `0xA2` / `0x22` | 1 byte |
| Middle Click Down / Up | `0xA4` / `0x24` | 1 byte |
| Side Forward Down / Up | `0xA8` / `0x28` | 1 byte |
| Side Backward Down / Up | `0xB0` / `0x30` | 1 byte |
| Key Down / Up | `0x82 <HID>` / `0x02 <HID>` | USB HID Usage ID (Page `0x07`) |
| Modifier Down / Up | `0x81 <Mod>` / `0x01 <Mod>` | `0x01` Ctrl, `0x02` Shift, `0x04` Alt, `0x08` Win |
| Delay (10 ms tick) | `0xFE <ticks>` | `ticks = (ms / 10).clamp(1, 255)` |
| Hold To Repeat | `0xFB` | End-of-macro footer |
| Stop On Any Key | `0xFC` | End-of-macro footer |
| Repeat N Times | `0xFD <N> 0xFE` | End-of-macro footer (`N` in `1..=250`) |

### Disk Bank Format (`macros.bin`, 27,200 Bytes)
- 100 slots x 272 bytes (`16-byte ASCII name + 256-byte bytecode buffer`), where disk delays use `0xFE <ms_hi> <ms_lo>`.
- **Important**: `PackMacrosToProfile` packs only non-empty macros sequentially into `0x01F0..0x03EF`, padding unused bytes with `0xFF`.

---

## Troubleshooting & Recovery
- **Out of 512-byte budget**: Shorten long key chains or reuse delays; remove unused test macros from Macro Library and click **Sync to Mouse Profile**.
- **Key stuck down**: Every `KeyDown` / `MouseDown` MUST have a matching `KeyUp` / `MouseUp`. If a test macro gets stuck, click **Replug USB** or unplug the USB cable for 5 seconds, then flash `exampleProfiles/DailyUse.em624`.
