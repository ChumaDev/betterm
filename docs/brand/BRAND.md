# Betterm brand

Status: draft 0.1. The logo masters exist and the checks listed in [`logo/README.md`](logo/README.md) were run. The logo has not been checked on the target platforms yet (menu bar, system tray, app icon launchers). Colors come from `docs/design/tokens.json` (version 0.1.0-draft).

## Logo

The logo is a rounded app mark with a terminal prompt. A chevron (`>`) in the accent color is followed by a block cursor. The wordmark is the mark plus the lowercase word "betterm" in Geist SemiBold.

| File | Use |
|---|---|
| [`logo/mark.svg`](logo/mark.svg) | App mark, full color. Use on any background. |
| [`logo/mark-mono.svg`](logo/mark-mono.svg) | Monochrome mark for the menu bar and the system tray. One color, set with CSS `color`. |
| [`logo/wordmark.svg`](logo/wordmark.svg) | Mark and word for light backgrounds. |
| [`logo/wordmark-dark.svg`](logo/wordmark-dark.svg) | Mark and word for dark backgrounds. |
| [`logo/wordmark-mono.svg`](logo/wordmark-mono.svg) | Monochrome mark and word, one color. |

The word is outline paths, not live text, so the files render the same on systems without Geist. Build method and geometry are in [`logo/README.md`](logo/README.md).

### Construction

- The tile is a square with a corner radius of about 22 percent of its side.
- The chevron is a prompt arrow with arms at 45 degrees and a thick, even stroke. It is drawn as a flat shape.
- The block cursor sits to the right of the chevron tip. It is 380 units tall, the distance between the two arm ends, and it has the same accent color as the chevron.
- The cursor matches the terminal cursor token (`terminal.cursor`): `#EA8A4E` on dark and `#A94A17` on light.

## Clear space

Keep an empty margin around the logo equal to **one chevron height** on all four sides. In the master files, the chevron is 479 units tall on a 1024-unit mark, so the clear space is about 47 percent of the mark's height.

Examples:

- Mark at 64 px: clear space is about 30 px on each side.
- Mark at 256 px: clear space is about 120 px on each side.

Nothing else may enter this margin: no text, no edge of the layout, no other logo.

## Minimum sizes

- **Mark:** 16 px on its side. The mono mark has the same minimum.
- **Wordmark:** 96 px wide, including the mark. At that width the word is about 25 px tall.

The mark's chevron and cursor were checked at 16 px and 32 px in renders. Do not scale the mark below 16 px.

## Color usage

### Full color

The full-color mark uses two colors on every background:

- Tile: `#1C222B` (dark `surface.default`).
- Chevron and cursor: `#EA8A4E` (dark `accent.default`).

Do not use the light-theme accent `#A94A17` inside the tile. The contrast is 2.80:1, which is too low for the chevron to read.

### On dark backgrounds

Use `mark.svg` or `wordmark-dark.svg`. The word is `#E9EDF2` (dark `text.primary`).

On the dark background `#0A0C0F`, the tile edge is faint (1.22:1). The chevron and cursor carry the shape, so the mark stays readable. Do not rely on the tile edge alone to show the shape.

### On light backgrounds

Use `mark.svg` or `wordmark.svg`. The word is `#111418` (light `text.primary`). The tile is clearly visible on the light background (14.12:1 on `#EEF1F5`).

### Monochrome

Use `mark-mono.svg` or `wordmark-mono.svg` only where the logo must be one color: the menu bar, a system tray, or a template image. Set the color with CSS `color`:

- On light backgrounds, use `#111418`.
- On dark backgrounds, use `#E9EDF2`.

The chevron and cursor are holes in the tile, so they show the background behind the icon. Do not add a second color to the mono files.

### Contrast

Measured with the WCAG 2.x formula. Each ratio is for the pair listed.

| Pair | Ratio | Where it applies |
|---|---|---|
| `#EA8A4E` on `#1C222B` | 6.28:1 | Chevron and cursor on the tile |
| `#A94A17` on `#1C222B` | 2.80:1 | Not allowed: do not put the light accent in the tile |
| `#1C222B` on `#0A0C0F` | 1.22:1 | Tile edge on the dark background, faint by design |
| `#1C222B` on `#EEF1F5` | 14.12:1 | Tile edge on the light background |
| `#E9EDF2` on `#0A0C0F` | 16.65:1 | Word on dark |
| `#111418` on `#FFFFFF` | 18.47:1 | Word on white |
| `#111418` on `#EEF1F5` | 16.30:1 | Mono on light |
| `#EA8A4E` on `#0A0C0F` | 7.69:1 | Accent on dark |
| `#A94A17` on `#FFFFFF` | 5.71:1 | Accent on white |
| `#A94A17` on `#EEF1F5` | 5.04:1 | Accent on light |

### Legibility without color

The full-color mark was converted to grayscale and checked at 16 px and 32 px. The chevron and cursor stay lighter than the tile, so the shape reads without hue. The mono file keeps the same silhouette, so the mark still works where only one color is available.

## What not to do

- Do not add gradients to the tile, the chevron, the cursor, or the word.
- Do not draw an outline or stroke-only version of the mark or the word. Do not add a border around either.
- Do not rotate, skew, mirror, or tilt the mark or the word.
- Do not add drop shadows, glows, bevels, or other effects.
- Do not change the colors. Use only the tokens in this document.
- Do not replace the chevron or the cursor with another glyph. Do not remove the cursor or change its proportions.
- Do not set the word in another typeface, and do not retype it as live text in the logo.
- Do not stretch, squash, or change the proportions of any logo file.
- Do not stack or rearrange the wordmark. A new layout needs a new master file.
- Do not place the logo below its minimum size, or inside its clear space.
- Do not use the light accent `#A94A17` as the tile color or inside the tile.

## Palette tokens

Values are copied from `docs/design/tokens.json`. The logo uses the first group. The rest are for interface use and are listed here so the brand has one reference.

| Token | Dark | Light | Used for |
|---|---|---|---|
| `color.surface.default` | `#1C222B` | `#FFFFFF` | Tile (dark value) |
| `color.accent.default` | `#EA8A4E` | `#A94A17` | Chevron and cursor (dark value); light value for UI only |
| `color.text.primary` | `#E9EDF2` | `#111418` | Wordmark (dark value on dark; light value on light) |
| `color.text.secondary` | `#AEB7C4` | `#3F4A5A` | Interface only |
| `color.text.muted` | `#8C97A6` | `#5B6676` | Interface only |
| `color.bg.0` | `#0A0C0F` | `#E6E9EE` | Dark and light page backgrounds |
| `color.bg.1` | `#0F1217` | `#EEF1F5` | Dark and light page backgrounds |
| `color.bg.2` | `#13171D` | `#FFFFFF` | Dark and light page backgrounds |
| `color.bg.3` | `#1A1F27` | `#F4F6F9` | Interface only |
| `color.accent.hover` | `#F29B63` | `#8F3D12` | Interface only |
| `color.accent.subtle` | `#2E1F17` | `#FBEDE4` | Interface only |
| `color.focus` | `#F2A06A` | `#A94A17` | Focus rings, interface only |
| `color.terminal.cursor` | `#EA8A4E` | `#A94A17` | Terminal cursor, matches the mark's cursor |

## Typography

- Interface text: Geist. Source: `@fontsource/geist`, SIL Open Font License 1.1.
- Terminal and code: Geist Mono. Source: `@fontsource/geist-mono`, SIL Open Font License 1.1.
- Wordmark: Geist SemiBold (600), outlined. See [`logo/README.md`](logo/README.md).

The brand decision replaces Inter and JetBrains Mono. Any file outside this folder that still names the old fonts, such as `docs/DESIGN.md` or `docs/design/mockup.html`, needs the same change. This folder does not edit them.
