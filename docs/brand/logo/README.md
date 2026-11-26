# Logo masters

This folder holds the master SVG files for the Betterm logo. The usage rules are in [`docs/brand/BRAND.md`](../BRAND.md).

## Files

| File | Use |
|---|---|
| `mark.svg` | App mark, full color. Rounded graphite tile with an accent chevron and block cursor. 1024 x 1024 viewBox. |
| `mark-mono.svg` | Monochrome mark in one `currentColor`. The chevron and cursor are holes. For the menu bar and the system tray. |
| `wordmark.svg` | Mark and the word "betterm" for light backgrounds. The word is `#111418`. |
| `wordmark-dark.svg` | Mark and the word "betterm" for dark backgrounds. The word is `#E9EDF2`. |
| `wordmark-mono.svg` | Monochrome mark and word in one `currentColor`. |
| `build-logo.mjs` | Generates all five SVG files from one set of geometry and the font file. |

No file contains a `<text>` element or a font reference. The word is outline path data.

## Geometry

All coordinates use a 1024-unit grid.

- Tile: 1024 x 1024, corner radius 225 (about 22 percent of the side).
- Chevron: a miter-joined polygon with butt ends. The arms run at 45 degrees and are 140 units thick (about 13.7 percent of the side). The outer height is 479 units, and the outer width is 338 units. The tip is placed so the whole group is centered horizontally.
- Block cursor: 160 x 380 units, vertically centered. It sits 110 units to the right of the chevron tip.
- Tile color `#1C222B`, chevron and cursor `#EA8A4E`. Both come from `docs/design/tokens.json`.

The chevron is a polygon, not a stroke, so the monochrome file can cut it out with an `evenodd` fill rule. No mask or filter is used.

## Wordmark method

1. **Font.** Geist SemiBold (weight 600), taken from the npm package `@fontsource/geist` version 5.3.0, file `files/geist-latin-600-normal.woff`. The file is WOFF 1.0. The package license is SIL Open Font License 1.1. Its copyright line declares no Reserved Font Name. The outlines are used only to draw the logo, and the font file is not modified or redistributed.
2. **Parsing.** `opentype.js` 2.0.0 reads the WOFF 1.0 file directly. No WOFF2 decompression step is needed.
3. **Layout.** Each glyph is placed by its advance width, plus the pair kerning from the font, plus a tracking of -0.01 em (`-0.01 x 720` units). The word is set at 720 units on the font's 1000-unit em.
4. **Position.** The ink starts 256 units to the right of the tile edge. The ink box is centered vertically on the tile. It is 520 units tall, about 51 percent of the tile height. The viewBox height is 1024, and its width is the right edge of the ink (3866 units).
5. **Output.** `opentype.js` writes the outline path data with two decimal places. The script writes that data as `<path>` elements.

## Regenerate

The script resolves `opentype.js` from the current working directory. Run it from a directory where the packages are installed:

```sh
mkdir -p <scratch-dir> && cd <scratch-dir>
npm i opentype.js@2.0.0 @fontsource/geist@5.3.0
node /path/to/docs/brand/logo/build-logo.mjs \
  --font <scratch-dir>/node_modules/@fontsource/geist/files/geist-latin-600-normal.woff \
  --out /path/to/docs/brand/logo
```

The script prints the measured chevron, cursor and ink values. Edit the constants at the top of the script to change the geometry, then run it again. Do not edit the SVG files by hand, or they will drift from the script.

## Checks run on these files

These are the checks that were run for this version. Anything not listed here was not checked.

- All five SVG files parse as XML (`xmllint --noout`).
- Each file was rasterized with `sharp` 0.35.5 at 16, 32, 64, 256 and 1024 px. For the wordmark, the size is the width. Sizes that `sharp` cannot render directly (density below 1) were rasterized at 2048 px and downsampled with Lanczos-3.
- The 16 px and 32 px renders were enlarged with nearest-neighbour scaling and checked by eye. The checks covered the full-color mark on dark and light, the monochrome mark on light and dark, and a grayscale version of the full-color mark. The chevron and cursor were distinguishable in each case. The gap between them is about 1.7 px at 16 px, so it is narrow at that size.
- The wordmark was viewed at 1024 px wide, in full color on light, in dark on dark, and in monochrome.
- The files were loaded in Chromium 1.63 (Playwright). They rendered as `<img>` at 16, 32, 64 and 96 px width, and inline. The inline monochrome mark took the CSS `color` value, and the page logged no console errors.
- Contrast ratios were computed with the WCAG 2.x formula. The values are recorded in `docs/brand/BRAND.md`.

Not checked: rendering in the macOS menu bar or the Windows and Linux system trays at their real scale and background, app icon masks on iOS, Android or desktop launchers, print, and any other device. The minimum sizes in `BRAND.md` are based on the renders above, not on tests in those environments.
