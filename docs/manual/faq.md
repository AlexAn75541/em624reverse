# FAQ

### Does it run on Linux?
Yes. CI builds `em624-linux-x64`. Install the udev rule (`scripts/install_udev.sh`) so the vendor HID interface opens without root. Under WSLg the GUI removes `WAYLAND_DISPLAY` to force X11, because of a compositor crash.

### Do I need `em624-driver` running?
No. `em624-cli` and `em624-config` try the daemon over local IPC and fall back to direct USB. `em624-cli --direct` skips IPC.

### Can a bad profile brick the mouse?
No case is known, but this is not guaranteed. A bad profile has left buttons unresponsive; replugging and flashing a known-good profile fixed it (see [Troubleshooting](troubleshooting.md)).

### Is a flash permanent?
Unverified. Persistence across a power cycle has not been confirmed, and the current write path does not send the stock app's `0x0E` command. Read the profile back after replugging.

### Why is stage 6 locked?
Enabling stage 6 (bit 5 of byte `0x0004`) is associated with dead buttons. The tools mask it by default. The cause in the firmware is not understood.

### Does it work with other Sunplus mice?
Unknown. Only the EM624 (`1BCF:08B8`) is supported. The CLI accepts `--vid` and `--pid` overrides, but other devices may use a different protocol.

### Where are settings and fonts stored?
In `em624/` in the working directory by default. See [Installation](installation.md).
