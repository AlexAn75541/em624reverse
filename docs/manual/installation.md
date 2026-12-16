# Installation

The project ships three binaries: `em624-config` (GUI), `em624-cli`, and `em624-driver`. Windows x64 releases also include an Inno Setup installer.

## Pre-built packages

Download the package for your platform from [GitHub Releases](https://github.com/AlexAn75541/em624reverse/releases). CI publishes tagged releases and pre-releases from `new-version`. The Windows x64 installer places the three binaries and `LICENSE` in `C:\Program Files\E-DRA EM624 Configurator`. Its shortcut page lets you choose a Desktop shortcut, a Start menu app-list shortcut, or both. The Start menu entry is not a taskbar pin. The Windows ARM64 and Linux downloads remain ZIP packages.

- `em624-windows-x64.zip`
- `em624-setup-windows-x64.exe` (Windows x64 installer)
- `em624-windows-arm64.zip`
- `em624-linux-x64.zip`

Each ZIP holds the three binaries and `LICENSE`. Extract it anywhere and run `em624-config` (`em624-config.exe` on Windows).

## Build from source

Install a Rust toolchain, then:

```bash
git clone https://github.com/AlexAn75541/em624reverse.git
cd em624reverse
cargo build --workspace --release --locked
```

Binaries are in `target/release/`.

### Linux build dependencies

CI installs these on Ubuntu:

```bash
sudo apt-get install -y libudev-dev pkg-config libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libasound2-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
```

Other distributions need equivalent packages. See the [Linux notes](https://github.com/AlexAn75541/em624reverse/blob/main/markdowns/LINUX.md).

## Linux USB permissions

If your user cannot open the vendor HID interface, install the project’s udev rule from the repository. The script changes system configuration and grants all local users access to this VID/PID (`0666`); review it first on shared machines:

```bash
sudo bash scripts/install_udev.sh
```

It writes `/etc/udev/rules.d/99-em624.rules` (mode `0666` plus `uaccess` for `1bcf:08b8`) and reloads udev. Replug the mouse afterwards.

## Check that the mouse is found

```bash
em624-cli list
em624-cli driver-status
```

`list` prints HID devices and highlights `1BCF:08B8`. `driver-status` checks the optional daemon, not USB access; a failure is expected if the daemon is not running. The CLI does not need the daemon: pass `--direct` to skip IPC (see [CLI reference](cli-reference.md)).

## Data directory

On Windows, the GUI stores settings, cached fonts, and logs in an `em624/` folder beside `em624-config.exe`. With the installer, this is `C:\Program Files\E-DRA EM624 Configurator\em624\`; the installer creates it with write access for standard users. Settings are in `.config`, with fonts, cache, and logs in `.fonts`, `.cache`, and `.logs`. Other platforms continue to use a folder relative to the working directory. The location can be changed in App Settings.
