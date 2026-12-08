# Macros

Source: `crates/em624-driver/src/macro_engine.rs`. Opcodes were taken from the stock executable (`0x00595820..0x00595dfe`, packer `0x0058eccc`). That the MCU executes each opcode as the code assumes is **[Established]** only for the stock-packed layout; everything else is **[Code]**.

---

## How a macro runs

A button record of type `0x10` points at a packed macro in the profile:

```
[0x10, offset MSB, offset LSB, 0x00]      e.g. 10 01 F0 00 -> offset 0x01F0
```

The record goes in the Office (`0x00C0`) or Gaming (`0x00F1`) button table. The macro bytes live in `0x01F0..0x03EF` (512 bytes). The last byte of a record is a length in some profiles; stock packing writes `0x00` and the macro ends at its terminator. `unpack_macros_from_profile` accepts both (`len == 0` scans to the end of the region).

---

## Two formats

### Hardware format (inside the profile, `0x01F0..0x03EF`)

`MacroEntry::to_hardware_bytes`. Macros are packed back to back; unused bytes are `0xFF`. Total budget for all macros: 512 bytes.

| Action | Bytes |
|---|---|
| Left down / up | `A1` / `21` |
| Right down / up | `A2` / `22` |
| Middle down / up | `A4` / `24` |
| Backward (side 2) down / up | `A8` / `28` |
| Forward (side 1) down / up | `B0` / `30` |
| Key down / up | `82 <HID usage>` / `02 <HID usage>` |
| Modifier down / up | `81 <mask>` / `01 <mask>` (`01` Ctrl, `02` Shift, `04` Alt, `08` Win) |
| Delay | `FE <ticks>`, `ticks = (ms / 10)` clamped to 1..255 (10 ms per tick) |

Every macro ends with one footer:

| Mode | Footer |
|---|---|
| Repeat N times (`1..=250`) | `FD <N> FE` |
| Hold to repeat (cycles while the button is held) | `FB` |
| Release / stop (`MacroCycleMode::ReleaseStop`, GUI "Stop on Next Key") | `FC` |

Decoding (`from_hardware_slice`) stops at `0x00`, `0xFF`, or a footer opcode. Unknown opcodes are skipped one byte at a time.

### Disk format (macro bank file, 27,200 bytes)

`MacroBank::to_bytes` / `from_bytes`. 100 slots of 272 bytes: 16-byte NUL-padded name (15 usable) plus 256-byte bytecode. Empty-name slots are ignored on load.

Disk bytecode differs from the hardware format:

- Delay is `FE <ms hi> <ms lo>` (3 bytes, milliseconds), not ticks.
- `Loop(n)` is `FD <n>` (2 bytes).
- The buffer ends with `FC` if space remains.
- Cycle mode is **not** stored on disk. A bank loaded from disk always has `RepeatCount(1)`.

So `disassemble_bytecode` and `from_hardware_slice` are not interchangeable. Converting a bank to the profile always goes through `to_hardware_bytes`.

---

## Packing and binding

- `pack_macros_to_profile(bank, profile_raw)`: fills `0x01F0..0x03EF` with `0xFF`, then writes each non-empty macro in order. Returns `(index, offset, length)` per macro. It fails if the total exceeds 512 bytes. Macros with no actions are skipped.
- `bind_macro_to_slot(profile, slot, offset)`: writes `[0x10, hi, lo, 0x00]` to the slot in **both** button tables.
- `unpack_macros_from_profile`: scans both tables for type `0x10`, requires the offset to be inside `0x01F0..0x03EF`, and decodes each.
- `estimate_packed_bytes(bank)`: total packed size, for the budget display.

A full flash also writes `0x0400..0x07FF` and the `0x01D8..0x03EF` range (see [protocol.md](protocol.md)). `MouseProfile::write_macro_bytecode` (legacy helper) writes slot 0 at `0x01F0` and other slots at `0x0338`, and mirrors to `0x0400 + 256*slot`; the CLI and GUI use `pack_macros_to_profile` instead.

Not verified on hardware: behavior of overlong or unterminated macros, and behavior of a macro that is still running when the mode is switched.

---

## CLI

Step tokens: `kd:<key>`, `ku:<key>`, `md:<btn>`, `mu:<btn>`, `d:<ms>`. Buttons: `left`, `right`, `middle`, `forward`, `back`. Cycle: `once` (default), `hold`, `release`, `repeat:<N>`.

```bash
em624-cli macro add macros.bin --name JumpThrow \
  --steps "kd:space,d:30,ku:space,d:40,md:left,d:30,mu:left" --cycle once
em624-cli macro list macros.bin
em624-cli macro remove macros.bin 0
# pack into a copy of a profile and bind macro 0 to slot 2
em624-cli macro pack macros.bin exampleProfiles/DailyUse.em624 \
  --output MacroTest.em624 --bind-macro 0 --slot 2
em624-cli macro unpack MacroTest.em624
em624-cli apply-profile MacroTest.em624 --buttons keep
```

The bank file does not store the cycle mode (see above). `macro add --cycle` is therefore lost when the bank is saved, and `macro pack` packs every macro read from disk as `once` (`FD 01 FE`). Check the result with `macro unpack`. `macro pack` refuses to write over `exampleProfiles/*.bin`.

---

## GUI (`em624-config`)

The Macro tab edits the bank, shows a 512-byte budget, and has these controls (English labels from `macro_tab.rs`): New Macro; Play Once, Hold Until Released, Repeat N Times, Stop on Next Key; Default Step Timing; Sync to Mouse Profile; Save Macro Bank to Disk. The bank is saved as `macros.bin` in the app's cache directory. After syncing, bind the macro to a button in the remap dialog (category Macro) and use Flash.

A stuck key from a bad macro: unplug the mouse for 5 seconds, then flash a known-good profile (`em624-cli apply-profile exampleProfiles/DailyUse.em624`).
