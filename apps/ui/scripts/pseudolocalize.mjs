#!/usr/bin/env node
// Writes the en-XA pseudolocale from en-US (ADR 0010). Use it to find hardcoded strings: text that is not
// accented, bracketed and longer than the rest came from outside the message lookup.
import { writeFileSync } from 'node:fs';
import { pseudolocalize } from './lib/fluent.mjs';
import { EN_US_FTL, EN_XA_FTL, displayPath, readSource } from './lib/files.mjs';

try {
  writeFileSync(EN_XA_FTL, pseudolocalize(readSource(EN_US_FTL)));
  console.log(`pseudolocalize: wrote ${displayPath(EN_XA_FTL)}`);
} catch (error) {
  console.error(`pseudolocalize: ${error.message}`);
  process.exitCode = 1;
}
