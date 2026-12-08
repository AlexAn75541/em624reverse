# Linux setup

Build or download the three binaries: `em624-config` (GUI), `em624-cli`, `em624-driver`. See `docs/manual/installation.md` for packages and build steps.

## Runtime libraries

The GUI needs OpenGL and X11/Wayland libraries.

```bash
# Debian / Ubuntu
sudo apt install -y libudev1 libgl1 libx11-6 libxcursor1 libxrandr2 libxi6 libxkbcommon0

# Fedora
sudo dnf install -y systemd-libs mesa-libGL libX11 libXcursor libXrandr libXi libxkbcommon

# Arch
sudo pacman -S --needed systemd-libs mesa libx11 libxcursor libxrandr libxi libxkbcommon
```

## USB permissions

Install the udev rule from the repository root:

```bash
sudo bash scripts/install_udev.sh
```

This writes `/etc/udev/rules.d/99-em624.rules` for `1bcf:08b8` (mode `0666`, `uaccess`) and reloads udev. Replug the mouse.

## Running

```bash
./em624-config            # GUI
./em624-cli list          # HID devices
./em624-cli probe         # read live mouse state
./em624-cli apply-profile exampleProfiles/DailyUse.em624
./em624-driver            # optional daemon (Unix socket)
```

The CLI and GUI use `em624-driver` over a Unix socket (`$XDG_RUNTIME_DIR/em624-driver.sock`, or `/tmp/em624-driver-<uid>.sock`) when it is running, and otherwise talk to USB directly. `em624-cli --direct` forces direct USB.

## WSL

WSL has no USB passthrough by default, so the mouse is not visible without extra setup (e.g. `usbipd`). That setup is untested here. In WSLg the GUI removes `WAYLAND_DISPLAY` to use X11.
