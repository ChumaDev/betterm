#!/usr/bin/env node
// Generates src/i18n/messages.gen.ts from en-US (ADR 0010).
//   node scripts/gen-messages.mjs           writes the file
//   node scripts/gen-messages.mjs --check   fails when the committed file differs from what en-US produces
import { writeFileSync } from 'node:fs';
import { renderMessagesModule } from './lib/fluent.mjs';
import { EN_US_FTL, MESSAGES_TS, displayPath, readGenerated, readSource } from './lib/files.mjs';

const checkOnly = process.argv.slice(2).includes('--check');

try {
  const expected = renderMessagesModule(readSource(EN_US_FTL));
  if (checkOnly) {
    if (readGenerated(MESSAGES_TS) !== expected) {
      console.error(
        `gen-messages: ${displayPath(MESSAGES_TS)} is out of date. Run pnpm gen:messages and commit the result.`,
      );
      process.exitCode = 1;
    } else {
      console.log(`gen-messages: ${displayPath(MESSAGES_TS)} is up to date.`);
    }
  } else {
    writeFileSync(MESSAGES_TS, expected);
    console.log(`gen-messages: wrote ${displayPath(MESSAGES_TS)}`);
  }
} catch (error) {
  console.error(`gen-messages: ${error.message}`);
  process.exitCode = 1;
}
