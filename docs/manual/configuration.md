# Configuration (GUI)

Run `em624-config`. Tabs: Game Mode, Office Mode, Advanced, LED Lighting, Macro Manager, App Settings. Changes edit an in-memory 2048-byte profile. Nothing reaches the mouse until you flash.

> [!NOTE]
> Whether a flash survives a power cycle is not verified. Read the profile back after replugging to check. See [Troubleshooting](troubleshooting.md).

## Buttons (Game Mode / Office Mode)

The mouse keeps two button tables (Office and Gaming). Click a button, choose an action in the rebind dialog, and apply it. Actions include standard mouse buttons, DPI loop, keyboard keys with modifiers, media keys, macro binding, and fire key. Rebinds are written to both tables. Slot layout: `markdowns/BUTTON_SPEC.md` in the repository.

## Advanced

- DPI stages: stage count, active stage, per-stage level (14 steps, 200 to 10000 DPI), per-stage colour.
- USB report rate (125, 250, 500, 1000 Hz). Marked `[UNFINISHED]`. Check the real rate with `em624-cli telemetry`.
- OS pointer settings (speed, acceleration, double-click, wheel lines), applied through the platform backend named on the card.
- Fire Key (modes 1 to 3, registers `0x0124..0x012C`). Marked `[UNFINISHED]`; the auxiliary burst bytecode is not verified against the stock app.

Stage 6 is locked by default. App Settings has an option to allow it. Stage 6 is associated with dead buttons, so enable it only if you can recover (see [Troubleshooting](troubleshooting.md)).

## LED Lighting

Modes: breathing, multicolor, rainbow, flow, waltz, seasons, off. Speed and brightness (full or half) are adjustable. The CLI accepts speed 1 to 8; the profile notes list 1 to 5, so values above 5 are unverified.

## Macro Manager

Edits macro entries and packs them into profile region `0x01F0..0x03EF`. See [Macros](macros.md).

## Flashing

The bottom bar has the flash action and `Replug USB`. By default they are one combined button (`hybrid_flash_replug`); App Settings can split them.

## App Settings

Language (English, Vietnamese), theme, UI scale, window sizing, fonts, data directory, safety options, and debug logging. See [Typography](typography.md) and [Window sizing](window-sizing.md).

The CLI covers the same operations: `set-dpi`, `set-led`, `set-fire`, `set-polling`, `set-mode`, `rebind`, `macro`. See [CLI reference](cli-reference.md).
