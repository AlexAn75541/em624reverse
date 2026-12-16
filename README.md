# E-DRA EM624 Configurator

[![CI](https://github.com/AlexAn75541/em624reverse/actions/workflows/ci.yml/badge.svg)](https://github.com/AlexAn75541/em624reverse/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-amber.svg)](LICENSE)

An unofficial Windows and Linux configurator for the **E-DRA EM624 wired mouse** (USB `1BCF:08B8`). It replaces the stock utility for editing button mappings, DPI stages, lighting, and onboard macros. The Rust implementation is based on the stock `EM624 Mouse.exe` and USB captures. No custom kernel driver is needed.

## Quick start

1. Download the Windows x64 installer (or ZIP) from [GitHub Releases](https://github.com/AlexAn75541/em624reverse/releases). On Windows ARM64 or Linux, use the matching ZIP. The installer places the app in `C:\Program Files\E-DRA EM624 Configurator`.
2. On Linux, follow the [USB permissions setup](docs/manual/installation.md#linux-usb-permissions) if the mouse cannot be opened.
3. Before flashing, save a backup with `em624-cli read-profile backup.em624` (choose a new filename to avoid overwriting an earlier backup). Use [Configuration](docs/manual/configuration.md) for the GUI workflow or [CLI reference](docs/manual/cli-reference.md) for headless use.

**Hardware caveats:** Polling rate and Fire Key are marked `[UNFINISHED]`. Flashing can leave clicks unresponsive. A successful write does not establish persistence after power loss. See [Recovery](docs/manual/troubleshooting.md). Do not modify the reference dumps in `exampleProfiles/*.bin`.

## Architecture

| Crate | Responsibility |
|---|---|
| [em624-config](crates/em624-config) | Native desktop GUI (egui/eframe, Glow). Edits profiles and runs device I/O off the UI thread. |
| [em624-cli](crates/em624-cli) | Configuration commands, offline profile tools, live telemetry, and diagnostics. |
| [em624-driver](crates/em624-driver) | Shared profile codec, macro compiler, USB HID transport, and optional local daemon. |

Both clients share the driver library. Most client requests try the daemon over local IPC, then use the same request handler directly if IPC fails. Configuration reports go to the mouse's vendor HID collection, separate from ordinary pointer input. See [Architecture](docs/manual/driver-internals.md) for the data flow and source map.

## Build and contribute

```sh
cargo build --workspace --release --locked
cargo test --workspace --locked
```

See [Installation](docs/manual/installation.md) for build dependencies, [Project status](TODO.md) for open work, and [AGENTS.md](AGENTS.md) for contributor constraints and checks.

## Documentation

- [Manual](docs/manual/README.md) · [Docs site](https://alexan75541.github.io/em624reverse/)
- [Hardware](docs/manual/hardware.md) · [USB HID protocol](docs/manual/protocol.md) · [Profile memory map](docs/manual/memory-map.md) · [Macro bytecode](docs/manual/macros.md)
- [Reverse-engineering history](markdowns/HISTORY.md) · [Button records](markdowns/BUTTON_SPEC.md)

[MIT](LICENSE). Independent project, not affiliated with E-DRA or Sunplus.
