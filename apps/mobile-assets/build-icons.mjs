// Generates the mobile icon set (Android and iOS) from the logo masters in
// docs/brand/logo/. Run it from a directory where sharp is installed. The
// module is resolved from the current working directory:
//
//   node /path/to/apps/mobile-assets/build-icons.mjs [--out <dir>] [--logo <dir>]
//
// Every shape comes from mark.svg and mark-mono.svg, so do not edit the
// generated files by hand. The script also reads the rendered PNGs back and
// fails if a file breaks the rules in docs/brand/icons-mobile.md.

import { createRequire } from 'node:module';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(join(process.cwd(), 'package.json'));
const sharp = require('sharp');

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
};
const here = dirname(fileURLToPath(import.meta.url));
const outDir = resolve(option('--out', here));
const logoDir = resolve(option('--logo', join(here, '..', '..', 'docs', 'brand', 'logo')));

// Tile color: dark surface.default in docs/design/tokens.json.
const GRAPHITE = '#1C222B';
// The themed icon is recolored by the launcher. Only its alpha channel is used.
const THEMED_INK = '#000000';

// The logo masters use a 1024-unit grid with the mark centered on 512.
const GRID = 1024;
const CENTER = 512;

// Android adaptive icon: 108 dp canvas, 432 px at xxxhdpi (4 px per dp).
// The safe zone is a 66 dp circle centered on the canvas (radius 33 dp).
const CANVAS_DP = 108;
const SAFE_RADIUS_DP = 33;
const PX_PER_DP = 4;
// Chevron and cursor scale: about 30.5 dp from the center to the farthest point.
const FOREGROUND_SCALE = 0.085;
// Side of the monochrome tile: about 30.8 dp from the center to its farthest corner.
const THEMED_TILE_DP = 50;

const LEGACY_SIZES = [
  ['mipmap-mdpi', 48],
  ['mipmap-hdpi', 72],
  ['mipmap-xhdpi', 96],
  ['mipmap-xxhdpi', 144],
  ['mipmap-xxxhdpi', 192],
];

const ADAPTIVE_XML = `<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@mipmap/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
    <monochrome android:drawable="@mipmap/ic_launcher_monochrome" />
</adaptive-icon>
`;

const APPICONSET_JSON = `{
  "images" : [
    {
      "filename" : "appicon-1024.png",
      "idiom" : "universal",
      "platform" : "ios",
      "size" : "1024x1024"
    }
  ],
  "info" : {
    "author" : "xcode",
    "version" : 1
  }
}
`;

// Reads each <path> with its fill and d attributes (fill first, then d, as in the masters).
function readPaths(svgText) {
  return [...svgText.matchAll(/<path\b[^>]*?\sfill="([^"]+)"[^>]*?\sd="([^"]+)"/g)].map((m) => ({
    fill: m[1],
    d: m[2],
  }));
}

// Parses an absolute M, L, H, V, Z path into point lists. Other commands are rejected.
function polygons(d) {
  const out = [];
  let cur = null;
  let x = 0;
  let y = 0;
  let startX = 0;
  let startY = 0;
  for (const [, cmd, body] of d.matchAll(/([A-Za-z])([^A-Za-z]*)/g)) {
    const v = body.trim() === '' ? [] : body.trim().split(/[\s,]+/).map(Number);
    switch (cmd) {
      case 'M':
        x = v[0];
        y = v[1];
        startX = x;
        startY = y;
        cur = [[x, y]];
        out.push(cur);
        break;
      case 'L':
        x = v[0];
        y = v[1];
        cur.push([x, y]);
        break;
      case 'H':
        x = v[0];
        cur.push([x, y]);
        break;
      case 'V':
        y = v[0];
        cur.push([x, y]);
        break;
      case 'Z':
        cur = null;
        x = startX;
        y = startY;
        break;
      default:
        throw new Error(`unsupported path command "${cmd}" in a logo master`);
    }
  }
  return out;
}

const fmt = (v) => String(Number(v.toFixed(2)));
const polyD = (poly, map) => `M${poly.map((p) => map(p).map(fmt).join(' ')).join('L')}Z`;

const markText = readFileSync(join(logoDir, 'mark.svg'), 'utf8');
const monoText = readFileSync(join(logoDir, 'mark-mono.svg'), 'utf8');

const markPaths = readPaths(markText);
if (markPaths.length !== 2) throw new Error('mark.svg must hold the chevron and the cursor');
const chevronFill = markPaths[0].fill;
const cursorFill = markPaths[1].fill;
const [chevron] = polygons(markPaths[0].d);
const [cursor] = polygons(markPaths[1].d);
if (!chevron || !cursor) throw new Error('chevron and cursor must each be one closed polygon');

const monoPaths = readPaths(monoText);
if (monoPaths.length !== 1) throw new Error('mark-mono.svg must hold one silhouette path');
const monoD = monoPaths[0].d;

// Foreground: chevron and cursor only, centered on the 108 dp canvas.
const toForeground = ([x, y]) => [
  CANVAS_DP / 2 + FOREGROUND_SCALE * (x - CENTER),
  CANVAS_DP / 2 + FOREGROUND_SCALE * (y - CENTER),
];

const reachDp = (poly, scale) =>
  Math.max(...poly.map(([x, y]) => Math.hypot(x - CENTER, y - CENTER))) * scale;
const foregroundReach = Math.max(reachDp(chevron, FOREGROUND_SCALE), reachDp(cursor, FOREGROUND_SCALE));
if (foregroundReach > SAFE_RADIUS_DP) {
  throw new Error(`foreground reaches ${foregroundReach.toFixed(2)} dp, outside the ${SAFE_RADIUS_DP} dp safe zone`);
}

function foregroundSvg(px) {
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${px}" height="${px}" viewBox="0 0 ${CANVAS_DP} ${CANVAS_DP}">\n` +
    `  <title>betterm launcher foreground</title>\n` +
    `  <path fill="${chevronFill}" d="${polyD(chevron, toForeground)}"/>\n` +
    `  <path fill="${cursorFill}" d="${polyD(cursor, toForeground)}"/>\n` +
    `</svg>\n`
  );
}

// Monochrome: the tile with the chevron and cursor cut out, scaled into the safe zone.
// Scaling uses a transform attribute here, since this SVG is only a render input.
function themedSvg(px) {
  const k = (THEMED_TILE_DP / GRID).toFixed(6);
  const t = CANVAS_DP / 2;
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${px}" height="${px}" viewBox="0 0 ${CANVAS_DP} ${CANVAS_DP}">\n` +
    `  <path fill="${THEMED_INK}" fill-rule="evenodd" transform="translate(${t} ${t}) scale(${k}) translate(-${CENTER} -${CENTER})" d="${monoD}"/>\n` +
    `</svg>\n`
  );
}

// Full-color mark, rasterized from mark.svg. The rounded corners stay transparent
// unless flatten is set (used for the square store and iOS icons).
function markPng(size, { flatten = false } = {}) {
  let img = sharp(readFileSync(join(logoDir, 'mark.svg')), { density: 72 }).resize(size, size, {
    kernel: 'lanczos3',
  });
  if (flatten) img = img.flatten({ background: GRAPHITE });
  return img.png({ compressionLevel: 9 }).toBuffer();
}

const write = (path, data) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, data);
};

const android = join(outDir, 'android');
const res = join(android, 'res');
const ios = join(outDir, 'ios');
const appiconset = join(ios, 'AppIcon.appiconset');

// Android: adaptive layers, Play Store icon, and the monochrome layer.
write(join(android, 'foreground.svg'), foregroundSvg(CANVAS_DP));
write(join(android, 'foreground-432.png'), await sharp(Buffer.from(foregroundSvg(432))).png({ compressionLevel: 9 }).toBuffer());
write(
  join(android, 'background.png'),
  await sharp({ create: { width: 432, height: 432, channels: 3, background: GRAPHITE } })
    .png({ compressionLevel: 9 })
    .toBuffer(),
);
write(join(android, 'themed-monochrome.png'), await sharp(Buffer.from(themedSvg(432))).png({ compressionLevel: 9 }).toBuffer());
write(join(android, 'playstore-icon.png'), await markPng(512, { flatten: true }));

// Android: legacy launcher icons in the mipmap folders an app project uses.
for (const [dir, px] of LEGACY_SIZES) {
  write(join(res, dir, 'ic_launcher.png'), await markPng(px));
}
// The adaptive layers are placed at xxxhdpi, the only density the 432 px masters fill.
const xxxhdpi = join(res, 'mipmap-xxxhdpi');
mkdirSync(xxxhdpi, { recursive: true });
copyFileSync(join(android, 'foreground-432.png'), join(xxxhdpi, 'ic_launcher_foreground.png'));
copyFileSync(join(android, 'background.png'), join(xxxhdpi, 'ic_launcher_background.png'));
copyFileSync(join(android, 'themed-monochrome.png'), join(xxxhdpi, 'ic_launcher_monochrome.png'));
write(join(res, 'mipmap-anydpi-v26', 'ic_launcher.xml'), ADAPTIVE_XML);
write(join(res, 'mipmap-anydpi-v26', 'ic_launcher_round.xml'), ADAPTIVE_XML);

// iOS: one 1024 px universal icon, flattened so it has no alpha channel.
write(join(ios, 'appicon-1024.png'), await markPng(1024, { flatten: true }));
write(join(appiconset, 'Contents.json'), APPICONSET_JSON);
copyFileSync(join(ios, 'appicon-1024.png'), join(appiconset, 'appicon-1024.png'));

// Verification: read the rendered files back and check the rules.
const fail = (msg) => {
  throw new Error(msg);
};

async function pixels(path) {
  const { data, info } = await sharp(path).raw().toBuffer({ resolveWithObject: true });
  return { data, w: info.width, h: info.height, ch: info.channels };
}

const at = (img, x, y) => {
  const i = (y * img.w + x) * img.ch;
  return Array.from(img.data.subarray(i, i + img.ch));
};

// Farthest opaque pixel from the center, in dp (4 px per dp).
function opaqueReachDp(img) {
  const c = img.w / 2;
  let max = 0;
  for (let y = 0; y < img.h; y++) {
    for (let x = 0; x < img.w; x++) {
      if (at(img, x, y)[3] > 0) max = Math.max(max, Math.hypot(x + 0.5 - c, y + 0.5 - c));
    }
  }
  return max / PX_PER_DP;
}

const report = [];
async function inspect(path, label) {
  const meta = await sharp(path).metadata();
  const row = {
    file: relative(outDir, path),
    label,
    width: meta.width,
    height: meta.height,
    channels: meta.channels,
    hasAlpha: meta.hasAlpha === true,
    bytes: readFileSync(path).length,
  };
  report.push(row);
  return row;
}

const fg = await inspect(join(android, 'foreground-432.png'), 'adaptive foreground');
const fgImg = await pixels(join(android, 'foreground-432.png'));
if (fg.width !== 432 || fg.height !== 432) fail('foreground-432.png is not 432 px');
if (at(fgImg, 0, 0)[3] !== 0) fail('foreground corner is not transparent');
const fgReach = opaqueReachDp(fgImg);
if (fgReach > SAFE_RADIUS_DP) fail(`foreground reaches ${fgReach.toFixed(2)} dp, outside the safe zone`);

const bg = await inspect(join(android, 'background.png'), 'adaptive background');
if (bg.hasAlpha || bg.width !== 432) fail('background.png must be 432 px with no alpha');
const bgImg = await pixels(join(android, 'background.png'));
const graphiteRgb = [0x1c, 0x22, 0x2b];
for (let i = 0; i < bgImg.data.length; i += bgImg.ch) {
  if (bgImg.data[i] !== graphiteRgb[0] || bgImg.data[i + 1] !== graphiteRgb[1] || bgImg.data[i + 2] !== graphiteRgb[2]) {
    fail('background.png is not solid graphite');
  }
}

const mono = await inspect(join(android, 'themed-monochrome.png'), 'themed monochrome');
const monoImg = await pixels(join(android, 'themed-monochrome.png'));
if (mono.width !== 432) fail('themed-monochrome.png is not 432 px');
for (let i = 0; i < monoImg.data.length; i += monoImg.ch) {
  if (monoImg.data[i] !== 0 || monoImg.data[i + 1] !== 0 || monoImg.data[i + 2] !== 0) {
    fail('themed-monochrome.png is not a single color');
  }
}
const monoReach = opaqueReachDp(monoImg);
if (monoReach > SAFE_RADIUS_DP) fail(`themed icon reaches ${monoReach.toFixed(2)} dp, outside the safe zone`);

const store = await inspect(join(android, 'playstore-icon.png'), 'Play Store');
if (store.hasAlpha || store.width !== 512 || store.height !== 512) fail('playstore-icon.png must be 512 px with no alpha');

for (const [dir, px] of LEGACY_SIZES) {
  const p = join(res, dir, 'ic_launcher.png');
  await inspect(p, `legacy launcher ${dir}`);
  const img = await pixels(p);
  if (img.w !== px || img.h !== px) fail(`${dir}/ic_launcher.png is not ${px} px`);
  if (at(img, 0, 0)[3] !== 0) fail(`${dir}/ic_launcher.png corner is not transparent`);
}

for (const name of ['ic_launcher_foreground.png', 'ic_launcher_background.png', 'ic_launcher_monochrome.png']) {
  await inspect(join(xxxhdpi, name), `xxxhdpi ${name}`);
}

const ios1024 = await inspect(join(ios, 'appicon-1024.png'), 'iOS AppIcon');
if (ios1024.hasAlpha || ios1024.width !== 1024 || ios1024.height !== 1024) {
  fail('appicon-1024.png must be 1024 px with no alpha');
}
const iosImg = await pixels(join(ios, 'appicon-1024.png'));
if (at(iosImg, 0, 0)[0] !== 0x1c || at(iosImg, 0, 0)[1] !== 0x22 || at(iosImg, 0, 0)[2] !== 0x2b) {
  fail('appicon-1024.png corner is not graphite (flatten failed)');
}

console.log(JSON.stringify({ foregroundReachDp: Number(fgReach.toFixed(2)), themedReachDp: Number(monoReach.toFixed(2)), safeRadiusDp: SAFE_RADIUS_DP, files: report }, null, 2));
