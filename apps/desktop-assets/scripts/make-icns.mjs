#!/usr/bin/env node
// Builds a macOS .icns file directly from PNG data. Uses only Node built-ins.
//
// Build:   node apps/desktop-assets/scripts/make-icns.mjs <png-dir> <out.icns>
// Verify:  node apps/desktop-assets/scripts/make-icns.mjs --verify <file.icns>
//
// Container layout (all integers big-endian):
//   file header:  4-byte ASCII "icns", uint32 total file length (header included)
//   each chunk:   4-byte ASCII OSType, uint32 chunk length (8-byte chunk header
//                 included), then the payload
//
// Every payload written here is a PNG file. <png-dir> must contain
// betterm-<px>.png for each pixel size used in TYPES.

import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

// OSType, pixel size of the PNG payload. The "note" column is the logical size.
export const TYPES = [
  { type: 'ic04', px: 16, note: '16 pt' },
  { type: 'ic05', px: 32, note: '32 pt' },
  { type: 'ic07', px: 128, note: '128 pt' },
  { type: 'ic08', px: 256, note: '256 pt' },
  { type: 'ic09', px: 512, note: '512 pt' },
  { type: 'ic10', px: 1024, note: '512 pt at 2x' },
  { type: 'ic11', px: 32, note: '16 pt at 2x' },
  { type: 'ic12', px: 64, note: '32 pt at 2x' },
  { type: 'ic13', px: 256, note: '128 pt at 2x' },
  { type: 'ic14', px: 512, note: '256 pt at 2x' },
];

const PNG_SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

// Returns the pixel size from the IHDR chunk. Throws if the buffer is not a PNG.
export function pngSize(buf) {
  if (buf.length < 24 || !buf.subarray(0, 8).equals(PNG_SIGNATURE)) {
    throw new Error('payload is not a PNG');
  }
  if (buf.toString('ascii', 12, 16) !== 'IHDR') {
    throw new Error('PNG does not start with an IHDR chunk');
  }
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}

// pngByPx: Map<number, Buffer>, one square PNG per pixel size.
export function buildIcns(pngByPx) {
  const chunks = TYPES.map(({ type, px }) => {
    const data = pngByPx.get(px);
    if (!data) throw new Error(`no ${px} px PNG for ${type}`);
    const { width, height } = pngSize(data);
    if (width !== px || height !== px) {
      throw new Error(`${type} expects ${px} x ${px}, got ${width} x ${height}`);
    }
    const head = Buffer.alloc(8);
    head.write(type, 0, 4, 'ascii');
    head.writeUInt32BE(8 + data.length, 4);
    return Buffer.concat([head, data]);
  });
  const body = Buffer.concat(chunks);
  const fileHead = Buffer.alloc(8);
  fileHead.write('icns', 0, 4, 'ascii');
  fileHead.writeUInt32BE(8 + body.length, 4);
  return Buffer.concat([fileHead, body]);
}

// Walks an .icns buffer and checks that the header and chunk lengths add up.
// Returns [{ type, offset, length, data }]. Throws on any inconsistency.
export function readChunks(buf) {
  if (buf.length < 8) throw new Error('file shorter than the 8-byte header');
  const magic = buf.toString('ascii', 0, 4);
  if (magic !== 'icns') throw new Error(`bad magic "${magic}", expected "icns"`);
  const declared = buf.readUInt32BE(4);
  if (declared !== buf.length) {
    throw new Error(`header says ${declared} bytes, file has ${buf.length}`);
  }
  const chunks = [];
  let offset = 8;
  while (offset < buf.length) {
    if (offset + 8 > buf.length) throw new Error(`truncated chunk header at ${offset}`);
    const type = buf.toString('ascii', offset, offset + 4);
    const length = buf.readUInt32BE(offset + 4);
    if (length < 8) throw new Error(`chunk ${type} at ${offset} has length ${length}`);
    if (offset + length > buf.length) {
      throw new Error(`chunk ${type} at ${offset} runs past the end of the file`);
    }
    chunks.push({ type, offset, length, data: buf.subarray(offset + 8, offset + length) });
    offset += length;
  }
  if (offset !== buf.length) throw new Error(`chunks end at ${offset}, file is ${buf.length}`);
  return chunks;
}

function verify(file) {
  const buf = readFileSync(file);
  const chunks = readChunks(buf);
  const expected = new Map(TYPES.map((t) => [t.type, t]));
  const seen = new Set();
  let failures = 0;
  console.log(`${file}: ${buf.length} bytes, header OK, ${chunks.length} chunks`);
  for (const c of chunks) {
    const want = expected.get(c.type);
    if (!want) {
      console.log(`  ${c.type}  unknown OSType`);
      failures += 1;
      continue;
    }
    seen.add(c.type);
    const { width, height } = pngSize(c.data);
    const ok = width === want.px && height === want.px;
    if (!ok) failures += 1;
    console.log(
      `  ${c.type}  offset ${String(c.offset).padStart(7)}  length ${String(c.length).padStart(7)}  ` +
        `png ${width}x${height}  expected ${want.px}x${want.px}  ${ok ? 'OK' : 'MISMATCH'}`,
    );
  }
  for (const t of TYPES) {
    if (!seen.has(t.type)) {
      console.log(`  ${t.type}  missing`);
      failures += 1;
    }
  }
  if (failures > 0) {
    console.error(`${failures} problem(s) found`);
    process.exit(1);
  }
  console.log('all chunks match the expected sizes');
}

function build(pngDir, outFile) {
  const dir = resolve(pngDir);
  const sizes = [...new Set(TYPES.map((t) => t.px))];
  const pngByPx = new Map();
  for (const px of sizes) {
    pngByPx.set(px, readFileSync(join(dir, `betterm-${px}.png`)));
  }
  const icns = buildIcns(pngByPx);
  writeFileSync(resolve(outFile), icns);
  console.log(`wrote ${resolve(outFile)} (${icns.length} bytes)`);
  verify(resolve(outFile));
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (isMain) {
  const args = process.argv.slice(2);
  if (args[0] === '--verify' && args.length === 2) {
    verify(resolve(args[1]));
  } else if (args.length === 2) {
    build(args[0], args[1]);
  } else {
    console.error('usage: make-icns.mjs <png-dir> <out.icns>\n       make-icns.mjs --verify <file.icns>');
    process.exit(2);
  }
}
