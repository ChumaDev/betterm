# Desktop and web icons

Status: draft 0.1. Generated from the logo masters in `docs/brand/logo/`. Read-back checks passed (see Checks). Not yet checked in the macOS, Windows or Linux shells or in a browser tab (see Not checked).

## Sources

| Source | Use |
|---|---|
| `docs/brand/logo/mark.svg` | Full-color app mark. Every app, Linux and web icon is rendered from this file. |
| `docs/brand/logo/mark-mono.svg` | One-color mark with the chevron and cursor cut out. Rendered for the menu bar template and the tray. |

Colors come from `docs/design/tokens.json` (dark theme). The tile is `#1C222B` (`surface.default`). The accent is `#EA8A4E` (`accent.default`). The template images are black (`#000000`).

## Build

Run from the repository root:

```sh
BETTERM_ICON_DEPS=/tmp/claude-0/betterm-brand node apps/desktop-assets/scripts/build-icons.mjs
```

`BETTERM_ICON_DEPS` names a directory whose `node_modules` holds `sharp` (0.35.5) and `png-to-ico` (3.0.2). They are not repository dependencies. Without the variable, the script looks in the current directory. Node 22 is required. The script writes 31 files and exits with 0 on success.

The Apple icon container is built by `apps/desktop-assets/scripts/make-icns.mjs`. It has no dependencies. To read back the chunk table of the result:

```sh
node apps/desktop-assets/scripts/make-icns.mjs --verify apps/desktop-assets/mac/betterm.icns
```

## Files

Paths are relative to the repository root. "Pixels" is the raster size. Vector files are marked "vector". "Bytes" is the file size at the time of this build.

| File | Pixels | Bytes | Purpose |
|---|---|---|---|
| `apps/desktop-assets/png/betterm-16.png` | 16 x 16 | 280 | App icon set, full color. Source for the 16 px entries in other files. |
| `apps/desktop-assets/png/betterm-24.png` | 24 x 24 | 382 | App icon set. |
| `apps/desktop-assets/png/betterm-32.png` | 32 x 32 | 420 | App icon set. |
| `apps/desktop-assets/png/betterm-48.png` | 48 x 48 | 611 | App icon set. |
| `apps/desktop-assets/png/betterm-64.png` | 64 x 64 | 758 | App icon set. |
| `apps/desktop-assets/png/betterm-128.png` | 128 x 128 | 1447 | App icon set. |
| `apps/desktop-assets/png/betterm-256.png` | 256 x 256 | 3093 | App icon set. |
| `apps/desktop-assets/png/betterm-512.png` | 512 x 512 | 6860 | App icon set. |
| `apps/desktop-assets/png/betterm-1024.png` | 1024 x 1024 | 16404 | App icon master. Input for `betterm.icns`. |
| `apps/desktop-assets/win/betterm.ico` | 16, 24, 32, 48, 64, 128, 256 (7 entries) | 372526 | Windows icon for the executable, shortcuts and taskbar. |
| `apps/desktop-assets/mac/betterm.icns` | 16 to 1024 (10 entries) | 39723 | macOS app icon container. |
| `apps/desktop-assets/mac/betterm-template.png` | 16 x 16 | 217 | macOS menu bar template image. Black on transparent. The system tints it. |
| `apps/desktop-assets/mac/betterm-template@2x.png` | 32 x 32 | 334 | Same template, 2x for Retina displays. |
| `apps/desktop-assets/tray/betterm-tray-16.png` | 16 x 16 | 225 | Linux and Windows tray icon. Accent on transparent. |
| `apps/desktop-assets/tray/betterm-tray-24.png` | 24 x 24 | 298 | Tray icon, accent on transparent. |
| `apps/desktop-assets/tray/betterm-tray-32.png` | 32 x 32 | 342 | Tray icon, accent on transparent. |
| `apps/desktop-assets/linux/hicolor/scalable/apps/betterm.svg` | vector | 350 | Linux icon theme, scalable. Byte copy of `mark.svg`. |
| `apps/desktop-assets/linux/hicolor/16x16/apps/betterm.png` | 16 x 16 | 280 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/24x24/apps/betterm.png` | 24 x 24 | 382 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/32x32/apps/betterm.png` | 32 x 32 | 420 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/48x48/apps/betterm.png` | 48 x 48 | 611 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/64x64/apps/betterm.png` | 64 x 64 | 758 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/128x128/apps/betterm.png` | 128 x 128 | 1447 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/256x256/apps/betterm.png` | 256 x 256 | 3093 | Linux icon theme, fixed size. |
| `apps/desktop-assets/linux/hicolor/512x512/apps/betterm.png` | 512 x 512 | 6860 | Linux icon theme, fixed size. |
| `apps/desktop-assets/scripts/build-icons.mjs` | n/a | 6334 | Renders every raster and copies the SVG files. Calls `make-icns.mjs`. |
| `apps/desktop-assets/scripts/make-icns.mjs` | n/a | 5917 | Builds the `.icns` container from PNG data and checks its chunk table. |
| `apps/ui/public/favicon.svg` | vector | 350 | Web favicon. Byte copy of `mark.svg`. |
| `apps/ui/public/favicon-16.png` | 16 x 16 | 280 | Web favicon fallback. |
| `apps/ui/public/favicon-32.png` | 32 x 32 | 420 | Web favicon fallback. |
| `apps/ui/public/apple-touch-icon.png` | 180 x 180 | 1386 | iOS home screen icon. Opaque, RGB only. |
| `apps/ui/public/icon-192.png` | 192 x 192 | 2334 | Web app manifest icon. |
| `apps/ui/public/icon-512.png` | 512 x 512 | 6860 | Web app manifest icon, large. Same bytes as `png/betterm-512.png`. |

The manifest file and the `<link>` tags that use these icons are not in this set. They belong to the web app.

## Method and decisions

- **Rendering.** The SVG is rasterized at 2048 px (sharp density 144) and reduced to each size with Lanczos 3. No hinting is applied. At 16 px the chevron and the cursor are reduced without any pixel-level adjustment.
- **Single-color files** (template and tray). The renderer's alpha is kept as coverage, and RGB is set to the exact color for every pixel. In a first pass, the unpremultiplied RGB from the renderer was off by up to 117 levels on edge pixels of the 32 px tray image, so it was not used.
- **Apple touch icon.** The tile is flattened onto `#1C222B` and saved without an alpha channel. iOS applies its own corner mask, so transparent corners in this file would show through.
- **Windows `.ico`.** png-to-ico 3.0.2 stores every entry as an uncompressed 32-bit BMP, including the 256 px entry. That is why the file is 372 KB. A PNG-encoded 256 px entry would be much smaller, but this library version does not write one.
- **macOS `.icns`.** Every entry is a PNG payload. The `ic04` and `ic05` entries are PNG too. The container follows the layout in `make-icns.mjs`: a file header with the magic `icns` and the total length, then chunks with a 4-character type and a length that includes the 8-byte chunk header.
- **Linux.** No 22 px size is generated. Add it if a target theme needs it.

## Open questions

- **Full-bleed tile.** The tile fills the whole 1024 px canvas (corner radius 225). Platform icon templates, including Apple's for macOS, usually leave a transparent margin around the tile. This set follows the brief and does not add one. Decide before a release build.
- **Tray colors.** The brief puts the mono mark in the accent color for the Linux and Windows trays. The tray icon is a filled tile with cut-out glyph, so it is heavier than a line icon. Review it on the real taskbars in both themes.
- **Menu bar template.** Template images depend on the system's tint. Check the result in the macOS menu bar in light and dark mode.

## Checks

These checks were run on this build:

- One build run exited with 0 and wrote 31 files.
- Sharp metadata for all 27 PNG files matches the size in each file name. The template files are 16 and 32 px, and the tray files are 16, 24 and 32 px. The apple touch icon is 180 px.
- `apple-touch-icon.png` has 3 channels and no alpha. Its corner pixel is `#1C222B`.
- `betterm.ico` starts with the ICO header (reserved 0, type 1, count 7). The entries are 16, 24, 32, 48, 64, 128 and 256 px, in that order. All entries are square, and the last entry ends at the end of the file.
- `betterm.icns` has the header `icns`. Its declared length, 39723 bytes, equals the file size. It has 10 chunks, in the order ic04, ic05, ic07, ic08, ic09, ic10, ic11, ic12, ic13, ic14. The chunk lengths add up to the file length. Each PNG's IHDR size matches the size its type expects.
- Every pixel with alpha above 0 in the template files has RGB `0,0,0`. Both transparent and opaque pixels are present.
- Every pixel with alpha above 0 in the tray files has RGB `#EA8A4E`.
- `favicon.svg` and the Linux scalable SVG are byte-identical to `mark.svg`. The hicolor PNGs and `icon-512.png` are byte-identical to the app PNGs of the same size.
- Contact sheets were checked by eye. The 16, 24 and 32 px renders were enlarged 8x with nearest-neighbor scaling, in full color and in grayscale. In both, the chevron and cursor can be told apart at 16 px. The gap between them is about 1.7 px at that size, as the logo README notes.

## Not checked

- macOS: Finder, Dock, the menu bar at real scale and background, and `iconutil` or other tools reading the `.icns`.
- Windows: Explorer, the taskbar and the tray at 100 to 200 percent scaling.
- Linux desktop environments: icon theme cache and tray rendering.
- Browser tabs and installed web apps, and iOS or Android home screens.
