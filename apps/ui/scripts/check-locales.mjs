#!/usr/bin/env node
// Checks the locale files and the generated files (ADR 0010). Exits 1 and lists every problem on failure.
// It fails when en-US and ru differ in message IDs or placeholders, when a plural selector lacks a CLDR form
// in ru, or when messages.gen.ts or en-XA is out of date.
import { checkLocales, parseFtl, collectMessages } from './lib/fluent.mjs';
import { EN_US_FTL, EN_XA_FTL, MESSAGES_TS, RU_FTL, readGenerated, readSource } from './lib/files.mjs';

const enSource = readSource(EN_US_FTL);
const ruSource = readSource(RU_FTL);
const problems = checkLocales({
  enSource,
  ruSource,
  genSource: readGenerated(MESSAGES_TS),
  enXaSource: readGenerated(EN_XA_FTL),
});

if (problems.length > 0) {
  for (const problem of problems) console.error(`check-locales: ${problem}`);
  console.error(`check-locales: ${problems.length} problem(s) found.`);
  process.exitCode = 1;
} else {
  const count = collectMessages(parseFtl(enSource, 'en-US/app.ftl')).messages.size;
  console.log(`check-locales: en-US and ru agree on ${count} message keys, and the generated files are up to date.`);
}
