// Generates the logo masters in docs/brand/logo/ from one set of geometry.
//
// Run it from a directory where opentype.js is installed. The module is
// resolved from the current working directory, so `node` can find it
// without a package.json in this folder:
//
//   node /path/to/docs/brand/logo/build-logo.mjs --font <geist-semibold.woff> [--out <dir>]
//
// The word "betterm" is converted to outline paths with opentype.js. No
// <text> element is written, so the SVGs render the same without the font.

import { createRequire } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(join(process.cwd(), 'package.json'));
const opentype = require('opentype.js');

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
};
const here = dirname(fileURLToPath(import.meta.url));
const fontPath = option('--font', null);
const outDir = resolve(option('--out', here));
if (!fontPath) {
  console.error('usage: node build-logo.mjs --font <geist-semibold.woff|ttf> [--out <dir>]');
  process.exit(1);
}

// Palette, taken from docs/design/tokens.json (color, dark and light themes).
const GRAPHITE = '#1C222B'; // dark surface.default: the tile
const ACCENT = '#EA8A4E'; // dark accent.default: chevron and cursor, on every background
const INK_LIGHT = '#111418'; // light text.primary: word on light backgrounds
const INK_DARK = '#E9EDF2'; // dark text.primary: word on dark backgrounds

// Mark geometry on a 1024 grid.
const TILE = 1024;
const RADIUS = 225; // about 22 percent of the side
const HALF = 70; // half the arm thickness: the chevron arm is 140 units (about 13.7 percent)
const RUN = 190; // chevron arms run at 45 degrees, RUN units from the tip in each axis
const OFF = HALF / Math.SQRT2; // offset of a butt-end corner from the arm centerline, per axis
const MITER = HALF * Math.SQRT2; // distance from the centerline tip to the miter corner
const CURSOR_GAP = 110; // space between the chevron tip and the block cursor
const CURSOR_W = 160;
// Center the group (chevron left edge to cursor right edge) horizontally.
const SPAN = RUN + OFF + MITER + CURSOR_GAP + CURSOR_W;
const TIP = { x: (TILE - SPAN) / 2 + RUN + OFF, y: TILE / 2 };

const A = { x: TIP.x - RUN, y: TIP.y - RUN };
const C = { x: TIP.x - RUN, y: TIP.y + RUN };
const chevron = [
  [A.x + OFF, A.y - OFF],
  [TIP.x + MITER, TIP.y],
  [C.x + OFF, C.y + OFF],
  [C.x - OFF, C.y - OFF],
  [TIP.x - MITER, TIP.y],
  [A.x - OFF, A.y + OFF],
];
const cursor = {
  x: TIP.x + MITER + CURSOR_GAP,
  y: A.y,
  w: CURSOR_W,
  h: C.y - A.y,
};

const n = (v) => Number(v.toFixed(2));
const tileD =
  `M${RADIUS} 0H${TILE - RADIUS}A${RADIUS} ${RADIUS} 0 0 1 ${TILE} ${RADIUS}` +
  `V${TILE - RADIUS}A${RADIUS} ${RADIUS} 0 0 1 ${TILE - RADIUS} ${TILE}` +
  `H${RADIUS}A${RADIUS} ${RADIUS} 0 0 1 0 ${TILE - RADIUS}` +
  `V${RADIUS}A${RADIUS} ${RADIUS} 0 0 1 ${RADIUS} 0Z`;
const chevronD = `M${chevron.map(([x, y]) => `${n(x)} ${n(y)}`).join('L')}Z`;
const cursorD = `M${n(cursor.x)} ${n(cursor.y)}H${n(cursor.x + cursor.w)}V${n(cursor.y + cursor.h)}H${n(cursor.x)}Z`;

// Wordmark: "betterm" in Geist SemiBold (600), outlined.
const WORD = 'betterm';
const FONT_SIZE = 720; // word height is about half the tile; see docs/brand/BRAND.md
const TRACKING = -0.01 * FONT_SIZE; // -0.01em, the display tracking in tokens.json
const GAP = 256; // tile edge to word ink

const buf = readFileSync(fontPath);
const font = opentype.parse(buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength));
const glyphs = font.stringToGlyphs(WORD);
const scale = FONT_SIZE / font.unitsPerEm;

function wordPath(originX, baselineY) {
  const path = new opentype.Path();
  let x = originX;
  glyphs.forEach((glyph, i) => {
    path.extend(glyph.getPath(x, baselineY, FONT_SIZE));
    const next = glyphs[i + 1];
    const kern = next ? font.getKerningValue(glyph, next) * scale : 0;
    x += glyph.advanceWidth * scale + kern + TRACKING;
  });
  return path;
}

// Place the word: its ink starts GAP after the tile and its ink box is
// vertically centered on the tile.
const probe = wordPath(0, 0).getBoundingBox();
const shiftX = TILE + GAP - probe.x1;
const shiftY = TILE / 2 - (probe.y1 + probe.y2) / 2;
const wordBox = wordPath(shiftX, shiftY).getBoundingBox();
const WIDTH = Math.ceil(wordBox.x2);
const wordD = wordPath(shiftX, shiftY).toPathData(2);

const head = (w, h) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">`;

// Full color: graphite tile, accent chevron and cursor, flat fills only.
const colorMark = (title) =>
  `${head(TILE, TILE)}\n` +
  `  <title>${title}</title>\n` +
  `  <rect width="${TILE}" height="${TILE}" rx="${RADIUS}" fill="${GRAPHITE}"/>\n` +
  `  <path fill="${ACCENT}" d="${chevronD}"/>\n` +
  `  <path fill="${ACCENT}" d="${cursorD}"/>\n` +
  `</svg>\n`;

// Monochrome: one currentColor silhouette. The chevron and cursor are holes
// (evenodd), so the tile shows through them.
const monoTileD = `${tileD} ${chevronD} ${cursorD}`;
const monoMark = (title) =>
  `${head(TILE, TILE)}\n` +
  `  <title>${title}</title>\n` +
  `  <path fill="currentColor" fill-rule="evenodd" d="${monoTileD}"/>\n` +
  `</svg>\n`;

const colorWord = (title, ink) =>
  `${head(WIDTH, TILE)}\n` +
  `  <title>${title}</title>\n` +
  `  <rect width="${TILE}" height="${TILE}" rx="${RADIUS}" fill="${GRAPHITE}"/>\n` +
  `  <path fill="${ACCENT}" d="${chevronD}"/>\n` +
  `  <path fill="${ACCENT}" d="${cursorD}"/>\n` +
  `  <path fill="${ink}" d="${wordD}"/>\n` +
  `</svg>\n`;

const monoWord = (title) =>
  `${head(WIDTH, TILE)}\n` +
  `  <title>${title}</title>\n` +
  `  <path fill="currentColor" fill-rule="evenodd" d="${monoTileD}"/>\n` +
  `  <path fill="currentColor" d="${wordD}"/>\n` +
  `</svg>\n`;

const files = {
  'mark.svg': colorMark('betterm'),
  'mark-mono.svg': monoMark('betterm'),
  'wordmark.svg': colorWord('betterm', INK_LIGHT),
  'wordmark-dark.svg': colorWord('betterm', INK_DARK),
  'wordmark-mono.svg': monoWord('betterm'),
};
for (const [name, content] of Object.entries(files)) {
  writeFileSync(join(outDir, name), content);
  console.log(`wrote ${join(outDir, name)} (${content.length} bytes)`);
}

const chevronHeight = (C.y + OFF) - (A.y - OFF);
console.log(
  JSON.stringify({
    tileRadius: RADIUS,
    chevronOuterHeight: n(chevronHeight),
    chevronOuterWidth: n(TIP.x + MITER - (A.x - OFF)),
    cursor: { x: n(cursor.x), y: n(cursor.y), w: cursor.w, h: n(cursor.h) },
    wordmarkViewBox: `0 0 ${WIDTH} ${TILE}`,
    wordInk: { x1: n(wordBox.x1), y1: n(wordBox.y1), x2: n(wordBox.x2), y2: n(wordBox.y2) },
  }, null, 2),
);
