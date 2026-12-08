# Typography

The GUI uses a bundled default font (Dosis-Bold) with icon fallbacks. You can switch to a downloaded font in the App Settings typography card.

## Sources

- Google Fonts, by family name.
- Fontshare, by name.
- A direct `.ttf` / `.otf` URL.

Named sources use only these hosts: `fonts.googleapis.com`, `api.fontshare.com`, `cdn.fontshare.com`. The GUI makes no other network requests for this feature.

## Use

1. Open App Settings and find the typography card.
2. Enter a font name or pick a quick preset (Inter, Roboto, Montserrat, Space Grotesk, JetBrains Mono, Outfit).
3. Verify the font. The download runs in a background thread and the file header is checked for a valid font signature.
4. Apply the font. It is cached as `.fonts/<name>.ttf` under the data directory (`em624/` by default). Later launches read the cached copy.
5. Reset to return to the default font.

If verification fails, check the spelling and the network connection.

> [!NOTE]
> The first use of each font needs network access. Glyph coverage of arbitrary fonts is not checked.
