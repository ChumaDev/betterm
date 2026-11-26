#!/usr/bin/env node
// Checks the in-app icon set in src/icons (docs/brand/icons-ui.md). Exits 1 and lists every problem on failure.
// It fails when an icon has a viewBox other than "0 0 24 24", a stroke-width other than 1.5, a fill other than
// none (status-dot is the only icon allowed a fill, and only currentColor), a stroke other than none or
// currentColor, an element or attribute that can carry text, scripts, styles or links, or when index.ts does not
// import exactly the .svg files in the folder.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ICON_DIR = join(dirname(fileURLToPath(import.meta.url)), '..', 'src', 'icons');
const FILL_EXEMPT = new Set(['status-dot']);
const ALLOWED_ELEMENTS = new Set(['path', 'circle', 'rect', 'line', 'polyline', 'polygon', 'ellipse']);
const FORBIDDEN_ELEMENT = /<(text|tspan|image|script|style|foreignObject|use|a|textPath)[\s/>]/i;

const problems = [];

function attributes(tag) {
  const found = [];
  for (const match of tag.matchAll(/\s([a-zA-Z:-]+)="([^"]*)"/g)) found.push({ name: match[1], value: match[2] });
  return found;
}

const files = readdirSync(ICON_DIR)
  .filter((f) => f.endsWith('.svg'))
  .sort();
if (files.length === 0) problems.push(`no .svg files found in ${ICON_DIR}`);

for (const file of files) {
  const name = file.slice(0, -'.svg'.length);
  const svg = readFileSync(join(ICON_DIR, file), 'utf8');
  const root = svg.match(/<svg\b[^>]*>/);
  if (!root) {
    problems.push(`${file}: no root <svg> element`);
    continue;
  }
  const rootAttrs = new Map(attributes(root[0]).map((a) => [a.name, a.value]));
  const body = svg.slice(root.index + root[0].length);

  if (rootAttrs.get('viewBox') !== '0 0 24 24') {
    problems.push(`${file}: viewBox is "${rootAttrs.get('viewBox') ?? ''}", must be "0 0 24 24"`);
  }
  if (rootAttrs.get('fill') !== 'none') {
    problems.push(`${file}: root fill is "${rootAttrs.get('fill') ?? ''}", must be "none"`);
  }
  if (rootAttrs.get('stroke') !== 'currentColor') {
    problems.push(`${file}: root stroke is "${rootAttrs.get('stroke') ?? ''}", must be "currentColor"`);
  }
  if (rootAttrs.get('stroke-width') !== '1.5') {
    problems.push(`${file}: root stroke-width is "${rootAttrs.get('stroke-width') ?? ''}", must be "1.5"`);
  }

  for (const { name: attr, value } of attributes(body)) {
    if (attr === 'fill') {
      if (FILL_EXEMPT.has(name)) {
        if (value !== 'currentColor' && value !== 'none') {
          problems.push(`${file}: fill "${value}" on a fill-exempt icon, must be "currentColor"`);
        }
      } else if (value !== 'none') {
        problems.push(`${file}: fill "${value}", must be "none" (only status-dot may fill)`);
      }
    } else if (attr === 'stroke') {
      if (value !== 'none' && value !== 'currentColor') {
        problems.push(`${file}: stroke "${value}", must be "none" or "currentColor"`);
      }
    } else if (attr === 'stroke-width') {
      if (value !== '1.5') problems.push(`${file}: stroke-width "${value}", must be "1.5"`);
    } else if (attr === 'style' || attr === 'href' || attr.toLowerCase().startsWith('on')) {
      problems.push(`${file}: attribute "${attr}" is not allowed`);
    }
  }

  if (FORBIDDEN_ELEMENT.test(svg)) {
    problems.push(`${file}: contains a text, script, style, image, link or use element`);
  }
  for (const tag of body.matchAll(/<([a-zA-Z][\w-]*)/g)) {
    if (!ALLOWED_ELEMENTS.has(tag[1])) problems.push(`${file}: element <${tag[1]}> is not allowed`);
  }
  // Each icon is one set of shapes. Nested svg roots or defs would break the single-viewBox rule.
  if ((svg.match(/<svg\b/g) ?? []).length !== 1) problems.push(`${file}: must contain exactly one <svg> element`);
}

// index.ts must import every icon file and nothing else.
let indexSource = '';
try {
  indexSource = readFileSync(join(ICON_DIR, 'index.ts'), 'utf8');
} catch {
  problems.push('index.ts is missing');
}
const imported = new Set([...indexSource.matchAll(/import\s+\w+\s+from\s+'\.\/([a-z0-9-]+)\.svg\?raw';/g)].map((m) => m[1]));
const onDisk = new Set(files.map((f) => f.slice(0, -'.svg'.length)));
for (const name of onDisk) {
  if (!imported.has(name)) problems.push(`index.ts does not import ${name}.svg?raw`);
}
for (const name of imported) {
  if (!onDisk.has(name)) problems.push(`index.ts imports ${name}.svg?raw, which does not exist`);
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`check-icons: ${problem}`);
  console.error(`check-icons: ${problems.length} problem(s) found.`);
  process.exitCode = 1;
} else {
  console.log(`check-icons: ${files.length} icons pass the grid, stroke, fill and markup rules, and index.ts matches the files.`);
}
