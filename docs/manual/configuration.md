# Configuration (GUI)

Run `em624-config`. Tabs: Game Mode, Office Mode, Advanced, LED Lighting, Macro Manager, App Settings. Profile changes are staged in memory until you flash. OS pointer settings apply separately. LED changes can be sent immediately if you enable Auto-Sync LED.

> [!NOTE]
> Whether a flash survives a power cycle is not verified. Read the profile back after replugging to check. See [Troubleshooting](troubleshooting.md).

## Buttons (Game Mode / Office Mode)

The mouse keeps two button tables (Office and Gaming). Click a button, choose an action in the rebind dialog, and apply it. Actions include standard mouse buttons, DPI loop, keyboard keys with modifiers, media keys, macro binding, and fire key. Rebinds are written to both tables. See [button records and slot layout](https://github.com/AlexAn75541/em624reverse/blob/main/markdowns/BUTTON_SPEC.md).

## Advanced

- DPI stages: stage count, active stage, per-stage level (15 levels, 200 to 12000 DPI), per-stage colour.
- USB report rate (125, 250, 500, 1000 Hz). Marked `[UNFINISHED]`. Check the real rate with `em624-cli telemetry`.
- OS pointer settings (speed, acceleration, double-click, wheel lines), applied through the platform backend named on the card.
- Fire Key (modes 1 to 3, registers `0x0124..0x012C`). Marked `[UNFINISHED]`; the auxiliary burst bytecode is not verified against the stock app.

Stage 6 is locked by default. App Settings has an option to allow it. Stage 6 is associated with dead buttons, so enable it only if you can recover (see [Troubleshooting](troubleshooting.md)).

## LED Lighting

Modes: breathing, multicolor, rainbow, flow, waltz, seasons, off. Adjust speed and brightness (full or half). Auto-Sync LED is off by default; use Flash or Force Resync to send staged LED changes. The CLI accepts speeds 1–8, but values above 5 are unverified.

## Macro Manager

Edits macro entries and packs them into profile region `0x01F0..0x03EF`. See [Macros](macros.md).

## Flashing

Before writing, save a backup with `em624-cli read-profile backup.em624`. The bottom bar combines Flash and Replug USB by default; App Settings can split them. If buttons stop responding or a write reports an error, follow [recovery](troubleshooting.md).

## App Settings

Language (English, Vietnamese), theme, UI scale, window sizing, fonts, data directory, safety options, and debug logging. See [Typography](typography.md) and [Window sizing](window-sizing.md).

The CLI covers the same operations: `set-dpi`, `set-led`, `set-fire`, `set-polling`, `set-mode`, `rebind`, `macro`. See [CLI reference](cli-reference.md).
