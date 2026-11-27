#!/usr/bin/env node
// Generates src/styles/tokens.css from docs/design/tokens.json (docs/DESIGN.md section 7).
//   node scripts/gen-tokens.mjs           writes the file
//   node scripts/gen-tokens.mjs --check   fails when the committed file differs from what tokens.json produces
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderTokensCss } from './lib/tokens.mjs';

const UI_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const TOKENS_JSON = resolve(UI_ROOT, '..', '..', 'docs', 'design', 'tokens.json');
const TOKENS_CSS = resolve(UI_ROOT, 'src', 'styles', 'tokens.css');
const displayPath = (path) => relative(UI_ROOT, path).split(sep).join('/');

const checkOnly = process.argv.slice(2).includes('--check');

try {
  const expected = renderTokensCss(readFileSync(TOKENS_JSON, 'utf8'));
  const committed = existsSync(TOKENS_CSS) ? readFileSync(TOKENS_CSS, 'utf8') : '';
  if (checkOnly) {
    if (committed !== expected) {
      console.error(`gen-tokens: ${displayPath(TOKENS_CSS)} is out of date. Run pnpm gen:tokens and commit the result.`);
      process.exitCode = 1;
    } else {
      console.log(`gen-tokens: ${displayPath(TOKENS_CSS)} matches docs/design/tokens.json.`);
    }
  } else {
    writeFileSync(TOKENS_CSS, expected);
    console.log(`gen-tokens: wrote ${displayPath(TOKENS_CSS)}`);
  }
} catch (error) {
  console.error(`gen-tokens: ${error.message}`);
  process.exitCode = 1;
}
