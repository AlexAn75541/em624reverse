# Migrating from the stock EM624 app

The stock utility is `EM624 Mouse.exe` (window title "SPCP665x 005A Gaming Mouse"). This project replaces it with `em624-cli` and `em624-config`. Both are unofficial.

## Differences observed

| | Stock app | This project |
|---|---|---|
| Platform | Windows, 32-bit Delphi | Windows and Linux, Rust |
| Stage 6 | Can enable it (byte `0x0004` bit 5), associated with dead buttons | Masked by default; GUI option to allow it |
| Register `0x03F9` | Stock profiles may carry bit `0x80` (button lockout) | Cleared when converting or applying |
| Live read | None | `probe`, `read-profile` |

Flash persistence is unverified in both cases when using this project. See [Troubleshooting](../docs/manual/troubleshooting.md).

## Convert stock profiles

Stock profiles are 2048-byte `.bin` files. Convert to `.em624`:

```bash
em624-cli convert-profile my_profile.bin -o my_profile.em624 --buttons standard
em624-cli convert-all exampleProfiles --buttons standard
```

`convert-all` writes `.em624` files next to the inputs and does not modify `.bin` files. `--buttons` is `standard` (default mouse actions) or `keep` (keep the profile's bindings, with stage 6 masked and checksums recomputed).

`scripts/convert_profile.py` does a similar conversion without Rust. By default it overwrites the input and writes a `.bin.bak` backup; use `-o` to write elsewhere. Do not point it at `exampleProfiles/*.bin`.

## Apply a profile

```bash
em624-cli apply-profile my_profile.em624                      # default: --buttons keep
em624-cli apply-profile my_profile.em624 --buttons standard
```

`--buttons` accepts `keep`, `standard`, or `daily`.

## Inspect and back up

```bash
em624-cli probe                    # live state
em624-cli read-profile backup.bin  # dump the mouse's 2048-byte profile
em624-cli inspect-profile my_profile.em624
```

## Recovery

If clicks stop working after a flash, unplug the mouse for 5 seconds, then run `em624-cli apply-profile exampleProfiles/DailyUse.em624 --buttons standard`. As a last resort use Default and Apply in the stock app.
