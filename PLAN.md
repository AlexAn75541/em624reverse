# Plan

Short roadmap. Detailed open items are in `TODO.md`; protocol facts are in `docs/manual/`; reverse-engineering background is in `markdowns/HISTORY.md`.

## Done

- Protocol recovered from the stock app and USB captures: `0x40` control and `0x41` data reports on interface 1, collection 4.
- Profile codec with checksum handling and safety clamps (stage 6 mask, DPI range, orientation byte).
- Workspace split into `em624-driver`, `em624-cli`, `em624-config`.
- GUI tabs: Buttons, DPI, LED, Macros, Advanced, Settings. Themes, English and Vietnamese, font cache, window sizing.
- Macro compiler and EEPROM macro bank (`0x01F0..0x03EF`).
- CLI telemetry, raw-input listener, diagnostics, debug logging.
- Release CI for Windows x64, Windows ARM64 and Linux x64.

## Next

1. **Verify on hardware** the items listed in `TODO.md` (buttons, LED, polling, fire key, replug). Remove `[UNFINISHED]` badges only after each is confirmed.
2. **Settle persistence.** Determine what makes a write survive a power cycle and make the apply path match.
3. **OS pointer settings.** Finish and test the Windows and Linux backends.
4. **Macro recording** from live input, if still wanted.
5. **Packaging.** Optional Linux AppImage.

## Constraints

- Native Rust only (`eframe`/`glow`); no webview or JS runtime.
- GUI working set target is about 10 MB; release binary under 5 MB.
- Release archives contain only the three binaries and `LICENSE`.
- `exampleProfiles/*.bin` are never modified.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace --locked` must pass.
