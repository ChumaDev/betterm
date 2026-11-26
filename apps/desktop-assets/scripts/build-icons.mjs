#!/usr/bin/env node
// Renders every desktop and web icon from docs/brand/logo/mark.svg and
// docs/brand/logo/mark-mono.svg. Writes outputs under apps/desktop-assets/
// and apps/ui/public/.
//
// Run from the repository root:
//   BETTERM_ICON_DEPS=/tmp/claude-0/betterm-brand node apps/desktop-assets/scripts/build-icons.mjs
//
// BETTERM_ICON_DEPS is a directory whose node_modules contains sharp and
// png-to-ico. It defaults to the current directory. Those packages are not
// listed in the repository, so they are installed outside it.

import { createRequire } from 'node:module';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { buildIcns, readChunks } from './make-icns.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
const LOGO = join(ROOT, 'docs', 'brand', 'logo');
const DESKTOP = join(ROOT, 'apps', 'desktop-assets');
const UI_PUBLIC = join(ROOT, 'apps', 'ui', 'public');
const DEPS = resolve(process.env.BETTERM_ICON_DEPS || process.cwd());

const req = createRequire(join(DEPS, 'package.json'));
const sharp = req('sharp');
const { default: pngToIco } = await import(pathToFileURL(req.resolve('png-to-ico')).href);

const ACCENT = '#EA8A4E';
const GRAPHITE = '#1C222B';
const APP_SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024];
const ICO_SIZES = [16, 24, 32, 48, 64, 128, 256];
const HICOLOR_SIZES = [16, 24, 32, 48, 64, 128, 256, 512];
const TRAY_SIZES = [16, 24, 32];

// The SVG is 1024 user units wide. A density of 144 rasterizes it at 2048 px,
// and each output is then downscaled from that master with Lanczos 3.
const RASTER_DENSITY = 144;

const readText = (path) => readFileSync(path, 'utf8');

async function render(svg, px, { background } = {}) {
  let pipe = sharp(Buffer.from(svg), { density: RASTER_DENSITY }).resize(px, px, {
    kernel: 'lanczos3',
    fit: 'fill',
  });
  if (background) pipe = pipe.flatten({ background });
  return pipe.png({ compressionLevel: 9 }).toBuffer();
}

// Single-color output. The renderer's unpremultiplied RGB is least precise at
// low alpha, so the rendered coverage is kept as alpha and RGB is set to the
// exact color for every pixel.
async function renderSolid(svg, px, hex) {
  const { data, info } = await sharp(Buffer.from(svg), { density: RASTER_DENSITY })
    .resize(px, px, { kernel: 'lanczos3', fit: 'fill' })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  for (let i = 0; i < data.length; i += 4) {
    data[i] = r;
    data[i + 1] = g;
    data[i + 2] = b;
  }
  return sharp(data, { raw: { width: info.width, height: info.height, channels: 4 } })
    .png({ compressionLevel: 9 })
    .toBuffer();
}

const written = [];
function emit(rel, data, note) {
  const abs = join(ROOT, rel);
  mkdirSync(dirname(abs), { recursive: true });
  writeFileSync(abs, data);
  written.push({ rel, bytes: data.length, note });
}

function copy(fromAbs, rel, note) {
  const abs = join(ROOT, rel);
  mkdirSync(dirname(abs), { recursive: true });
  copyFileSync(fromAbs, abs);
  written.push({ rel, bytes: readFileSync(abs).length, note });
}

const markSvg = readText(join(LOGO, 'mark.svg'));
const monoSvg = readText(join(LOGO, 'mark-mono.svg'));
// The mono file uses currentColor. Its fill is replaced with a fixed color so
// the rendered alpha does not depend on the renderer's default. The color
// itself is set afterwards by renderSolid.
const monoFixed = monoSvg.replaceAll('currentColor', '#000000');

// 1. App PNG set, from the full-color mark.
const appPng = new Map();
for (const px of APP_SIZES) {
  const buf = await render(markSvg, px);
  appPng.set(px, buf);
  emit(`apps/desktop-assets/png/betterm-${px}.png`, buf, `app icon ${px} px`);
}

// 2. Windows .ico, seven sizes, from the app PNG set.
const ico = await pngToIco(ICO_SIZES.map((px) => appPng.get(px)));
emit('apps/desktop-assets/win/betterm.ico', ico, 'Windows icon, sizes 16 to 256');

// 3. macOS .icns, built from the same PNG set.
const icns = buildIcns(appPng);
emit('apps/desktop-assets/mac/betterm.icns', icns, 'macOS app icon container');
const icnsChunks = readChunks(icns);
if (icnsChunks.length !== 10) throw new Error(`expected 10 icns chunks, got ${icnsChunks.length}`);

// 4. macOS menu bar template images, black on transparent.
emit(
  'apps/desktop-assets/mac/betterm-template.png',
  await renderSolid(monoFixed, 16, '#000000'),
  'menu bar template, 16 px',
);
emit(
  'apps/desktop-assets/mac/betterm-template@2x.png',
  await renderSolid(monoFixed, 32, '#000000'),
  'menu bar template, 16 pt at 2x',
);

// 5. Tray icons for Linux and Windows, mono mark in the accent color.
for (const px of TRAY_SIZES) {
  emit(
    `apps/desktop-assets/tray/betterm-tray-${px}.png`,
    await renderSolid(monoFixed, px, ACCENT),
    `tray icon ${px} px, accent on transparent`,
  );
}

// 6. Linux hicolor theme: scalable SVG and PNGs.
copy(
  join(LOGO, 'mark.svg'),
  'apps/desktop-assets/linux/hicolor/scalable/apps/betterm.svg',
  'hicolor scalable app icon',
);
for (const px of HICOLOR_SIZES) {
  emit(
    `apps/desktop-assets/linux/hicolor/${px}x${px}/apps/betterm.png`,
    appPng.get(px),
    `hicolor ${px}x${px} app icon`,
  );
}

// 7. Web favicons and manifest icons, in apps/ui/public.
copy(join(LOGO, 'mark.svg'), 'apps/ui/public/favicon.svg', 'favicon, SVG');
emit('apps/ui/public/favicon-16.png', appPng.get(16), 'favicon 16 px');
emit('apps/ui/public/favicon-32.png', appPng.get(32), 'favicon 32 px');
// iOS applies its own corner mask and shows transparent corners as black, so
// the touch icon is flattened onto the tile color.
emit(
  'apps/ui/public/apple-touch-icon.png',
  await render(markSvg, 180, { background: GRAPHITE }),
  'apple touch icon 180 px, opaque',
);
emit('apps/ui/public/icon-192.png', await render(markSvg, 192), 'web manifest icon 192 px');
emit('apps/ui/public/icon-512.png', appPng.get(512), 'web manifest icon 512 px');

for (const row of written) {
  console.log(`${row.rel}  ${row.bytes} bytes  (${row.note})`);
}
console.log(`${written.length} files written under ${ROOT}`);
