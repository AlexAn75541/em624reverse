# Installation

The project ships three binaries: `em624-config` (GUI), `em624-cli`, and `em624-driver`. There is no installer and no combined binary.

## Pre-built packages

CI publishes pre-releases from the `new-version` branch on [GitHub Releases](https://github.com/AlexAn75541/em624reverse/releases):

- `em624-windows-x64.zip`
- `em624-windows-arm64.zip`
- `em624-linux-x64.zip`

Each archive holds the three binaries and `LICENSE`. Extract it anywhere and run `em624-config` (`em624-config.exe` on Windows). These are pre-release builds.

## Build from source

Install a Rust toolchain, then:

```bash
git clone https://github.com/AlexAn75541/em624reverse.git
cd em624reverse
cargo build --workspace --release
```

Binaries are in `target/release/`.

### Linux build dependencies

CI installs these on Ubuntu:

```bash
sudo apt-get install -y libudev-dev pkg-config libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libasound2-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
```

Other distributions need equivalent packages. See `markdowns/LINUX.md` in the repository.

## Linux USB permissions

Without a udev rule, the vendor HID interface needs root. Install the rule from the repository:

```bash
sudo bash scripts/install_udev.sh
```

It writes `/etc/udev/rules.d/99-em624.rules` (mode `0666` plus `uaccess` for `1bcf:08b8`) and reloads udev. Replug the mouse afterwards.

## Check that the mouse is found

```bash
em624-cli list
em624-cli driver-status
```

`list` prints HID devices and highlights `1BCF:08B8`. `driver-status` queries a running `em624-driver` and fails if no daemon is running. The CLI does not need the daemon: pass `--direct` to skip IPC (see [CLI reference](cli-reference.md)).

## Data directory

The GUI stores settings, cached fonts, and logs in `em624/` relative to the working directory (`.config`, `.fonts`, `.cache`, `.logs`). The location can be changed in App Settings.
