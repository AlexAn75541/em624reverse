# Troubleshooting and recovery

This is an unofficial reverse-engineered tool. Flashing a profile can leave the mouse in a bad state. The steps below worked in testing but are not guaranteed.

## Cursor moves in the wrong direction or axes are swapped

The sensor is mounted rotated 180 degrees. Byte `0x0006` of the profile sets the sensor orientation, and the project enforces `0x7F`. A profile with `0x00` there rotates motion by 90 degrees.

Fix with the CLI:

```bash
em624-cli fix-orientation
```

Alternative: flash a known-good profile, e.g. `em624-cli apply-profile exampleProfiles/DailyUse.em624`.

## Cursor moves but clicks do nothing

Known causes (partly understood):

- A profile checksum is wrong. The MCU checks several sectors with `(sum ^ 0x5A) & 0xFF` (see [Memory map](memory-map.md)). With a bad sector the sensor still tracks but buttons stop.
- Stage 6 enabled (bit 5 of byte `0x0004`). The mechanism is not understood.
- A stock profile with `0x03F9` bit `0x80` set. The CLI and `scripts/convert_profile.py` clear it.

Recovery:

1. Unplug the mouse, wait 5 seconds, plug it in.
2. Flash a clean profile:
   ```bash
   em624-cli apply-profile exampleProfiles/DailyUse.em624 --buttons standard
   ```
   `--buttons standard` resets both button tables to default mouse actions and recomputes checksums.
3. If that fails, run the stock `EM624 Mouse.exe`, click Default, then Apply.

## USB write errors

A Windows error `0x0000001F` or Linux `-EPIPE` during a write does not tell you whether the write worked. The stock app sends `0x0E` after a full-profile stream; the current Rust path does not (see [protocol](protocol.md#stock-and-rust-write-paths)). After an error, replug the mouse and read the profile back:

```bash
em624-cli read-profile readback.em624
```

Compare it with what you intended to write. Persistence after a power cycle is unverified.

## Device not found or permission denied (Linux)

Install the udev rule and replug:

```bash
sudo bash scripts/install_udev.sh
```

Then check with `em624-cli list`. See [Installation](installation.md).

## Polling rate or Fire Key does not seem to apply

Both features are marked `[UNFINISHED]` in the GUI. For polling rate, use `Replug USB` after flashing and measure with `em624-cli telemetry`. For Fire Key, test the bound button separately; the polling measurement cannot verify burst behavior.

## Debug logs

Run with `-v` / `--verbose` (CLI and driver) or enable debug mode in App Settings. Logs go to `em624/.logs/debug.log`. View them with `em624-cli log-viewer`.
