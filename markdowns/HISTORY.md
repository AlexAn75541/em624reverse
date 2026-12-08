# Investigation History

Findings carried over from earlier working sessions. This is background, not a spec. For current protocol and layout facts see `docs/manual/protocol.md` and `docs/manual/memory-map.md`. Where this file disagrees with the code or those docs, they win.

## Stock application (`extracted/EM624 Mouse.exe`)

Delphi PE32 GUI. Image base `0x00400000`, entry `0x005b9860`, main form `TForm1` (DFM offset `0x3c4458`).

| Item | Address |
|---|---|
| `Btn_Confirm1_1Click` (Apply) | `0x0059bc8c` |
| `Btn_DefaultClick` (Default) | `0x0057c93c` |
| Stream writer | `0x005b888c` |
| `0x40` control builder | `0x005b7e18` |
| `0x41` chunk builder | `0x005b7e8c` |
| Factory default buffer (2048 bytes) | `0x005c7cdc` |
| Full-profile write caller | `0x005a02e0` |
| Macro routines | `0x0058eccc`, `0x0058ea38` |
| Fire key confirm (`Btn_FireConfirmClick`) | `0x005aaaa8` |
| Macro save (`Btn_SaveMacroClick`) | `0x00591ea0` |

Extracted PE resources are in `reversed-shit/` (gitignored).

## Problems found and how they were handled

1. **Buttons dead on some profiles.** The mouse tracked but buttons did nothing. Contributing causes found:
   - An invalid Sector 0 checksum at `0x00A3`.
   - Stage 6 enabled in the active-stage mask at `0x0004` (`0xFF` instead of `0xDF`), with a DPI nibble past the calibrated table.
   - The lockout bit (bit 7) of `0x03F9`.

   The driver clamps the stage mask with `& 0xDF`, clamps DPI nibbles to the table and recomputes all checksums. The exact firmware behaviour behind the stage 6 lockup was never confirmed.
2. **Side buttons sending `N` and `K`.** `DailyUse.bin` binds the side buttons to keyboard keys. An early patch copied that block into every profile. The CLI now has `--buttons standard` and `--buttons keep`.
3. **Inverted tracking.** Byte `0x0006` bits 7..6 set sensor orientation. `0x7F` (180 degrees) matches this mouse.
4. **Windows sniffer reading nothing.** `mouhid.sys` holds the HID mouse interface exclusively, so direct reads return no data. The `listen` command uses Windows Raw Input instead.
5. **High memory use.** Switching `eframe` from `wgpu` to `glow` and trimming the working set periodically brought the GUI to roughly 5-8 MB on the machines tested.

## Physical switch to table slot

Switches map to slots in the 12-entry button tables non-sequentially (4 bytes per slot, Office table at `0x00C0`, Gaming table at `0x00F1`). The full table is in `markdowns/BUTTON_SPEC.md`. The numbering is still being checked against real hardware; see `TODO.md`.

## Superseded claims

Older notes said the following. They are not established and should not be relied on:

- `0x40 0x0E` "burns RAM to EEPROM" and `0x40 0x0D` is a "soft reset". Only the stock call to `0x0E` is confirmed.
- A 14-step DPI table topping out at 10000. The code has 15 steps up to 12000.
- Polling rate stored at `0x00A8`. The driver uses `0x0004` bits 5..4.
- Fire key stored at `0x0010..0x0013`. The driver writes `0x0124..0x012C`.
