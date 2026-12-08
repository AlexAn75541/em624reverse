# EM624 Mouse Configurator

[![CI](https://github.com/AlexAn75541/em624reverse/actions/workflows/ci.yml/badge.svg)](https://github.com/AlexAn75541/em624reverse/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/AlexAn75541/em624reverse?label=Release)](https://github.com/AlexAn75541/em624reverse/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-amber.svg)](./LICENSE)

An unofficial, open-source replacement for the stock vendor utility of the E-DRA EM624 gaming mouse (USB `1BCF:08B8`). It is written in Rust. The USB protocol was reverse-engineered from the stock Delphi application (`EM624 Mouse.exe`) and USB captures.

Some features are still incomplete or unverified. Pages in the app marked `[UNFINISHED]` are work in progress. Flashing a profile can leave the mouse in a bad state, so keep a backup (see [Recovery](#recovery)).

## Components

The workspace builds three binaries:

| Binary | Purpose |
|---|---|
| `em624-config` | Desktop GUI (`egui`/`eframe`) |
| `em624-cli` | Command-line tool, including a `diag` diagnostics subcommand |
| `em624-driver` | Driver that talks to the mouse over USB HID. The GUI and CLI reach it through local IPC and fall back to direct USB access. |

## What it can configure

- Button mapping for Office and Gaming modes (7 physical buttons `1..7`; double-click a row or mouse badge to remap mouse actions, keyboard keys, media keys, fire key, or macros)
- DPI stages (`200..12000` DPI across 15 calibrated steps) and per-stage colors (staged locally and applied via **Flash & Soft-Replug**; Stage 6 is locked and greyed out by default and can be unlocked in App Settings)
- LED mode, speed, and brightness (staged locally by default; optional immediate sync toggle in App Settings)
- Polling rate (`125 / 250 / 500 / 1000 Hz`, marked `[UNFINISHED]`) and Fire Key (`[UNFINISHED]`)
- Onboard macros (memory budget written to debug logs; optional bar toggle in App Settings)
- Combined **Flash & Soft-Replug** bottom action button (flashes profile and triggers HID soft-replug without Admin/sudo; can be switched back to separate **Flash to Mouse** and **Replug USB** buttons in App Settings)
- Reading and writing 2048-byte profiles (`.em624` and stock-compatible `.bin` export)
- English and Vietnamese UI, plus Pitch Black (OLED), Windows 11 Dark, and High-Contrast White themes

## Install

Download a build from the [Releases page](https://github.com/AlexAn75541/em624reverse/releases):

- `em624-windows-x64.zip`
- `em624-windows-arm64.zip`
- `em624-linux-x64.zip`

Each archive contains the three binaries and the license.

### Linux

Install the udev rule so you do not need root:

```bash
sudo bash scripts/install_udev.sh
sudo udevadm control --reload-rules && sudo udevadm trigger
```

See [`markdowns/LINUX.md`](./markdowns/LINUX.md) for more.

## CLI usage

Run `em624-cli --help` for the full list. Common commands:

```bash
em624-cli list                                  # list detected devices
em624-cli probe                                 # probe the mouse
em624-cli read-profile backup.em624             # save the mouse's profile to a file
em624-cli inspect-profile profile.em624         # check a profile file
em624-cli apply-profile profile.em624           # write a profile to the mouse
em624-cli fix-profile old.bin -o fixed.em624    # repair an old profile
em624-cli set-mode | set-polling | set-dpi | set-led | set-fire | rebind | macro
em624-cli reset-usb                             # reset the USB device
```

## Build from source

```bash
git clone https://github.com/AlexAn75541/em624reverse.git
cd em624reverse
cargo build --release --workspace
cargo test --workspace --locked
```

On Linux you need `pkg-config`, `libudev-dev`, `libx11-dev`, `libxcursor-dev`, `libxrandr-dev`, `libxi-dev`, `libasound2-dev`, `libgl1-mesa-dev`, `libwayland-dev`, and `libxkbcommon-dev`.

## Recovery

If the buttons stop responding after a flash:

1. Unplug the mouse, wait 5 seconds and plug it back in.
2. If that fails, run `em624-cli apply-profile exampleProfiles/DailyUse.em624`.
3. As a last resort, use the stock utility's **Default** and **Apply** buttons.

## Notes

- Files in `exampleProfiles/*.bin` are reference dumps. Do not modify them. Use `.em624` files for edits.
- Whether a flash survives a power cycle has not been fully verified.
- Debug logs are written to `em624/.logs/debug.log`.

## Documentation

- [Docs site](https://alexan75541.github.io/em624reverse/) and [`docs/manual/`](./docs/manual)
- [`AGENTS.md`](./AGENTS.md): reverse-engineering notes
- [`markdowns/BUTTON_SPEC.md`](./markdowns/BUTTON_SPEC.md)
- [`markdowns/LINUX.md`](./markdowns/LINUX.md)
- [`markdowns/MIGRATION.md`](./markdowns/MIGRATION.md)
- [`markdowns/HISTORY.md`](./markdowns/HISTORY.md)

## License

[MIT](./LICENSE). Independent project, not affiliated with E-DRA or Sunplus Innovation Technology.
