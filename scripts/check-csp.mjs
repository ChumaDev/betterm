#!/usr/bin/env node
// Checks the production Content-Security-Policy of the desktop shell in apps/desktop/src-tauri/tauri.conf.json.
// The check is an allow-list: every directive must be one this file names, and every source must be in that directive's
// allowed set. A remote origin, unsafe-eval, or an unexpected directive therefore fails. The development policy is not
// shipped, so it is not checked here.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/** The allowed sources of each directive. Every directive listed here must be present in the policy. */
export const ALLOWED = new Map([
  ['default-src', ["'self'"]],
  ['script-src', ["'self'"]],
  ['style-src', ["'self'", "'unsafe-inline'"]],
  ['img-src', ["'self'", 'data:']],
  ['connect-src', ['ipc:', 'http://ipc.localhost']],
  ['object-src', ["'none'"]],
  ['base-uri', ["'none'"]],
  ['frame-src', ["'none'"]],
  ['form-action', ["'none'"]],
]);

/**
 * Splits a policy into directives. Returns the map, or the name of the first directive that appears twice, because a
 * duplicate is ambiguous to a browser.
 */
export function parseCsp(policy) {
  const directives = new Map();
  for (const part of policy.split(';')) {
    const [name, ...sources] = part.trim().split(/\s+/).filter(Boolean);
    if (name === undefined) continue;
    if (directives.has(name)) return { duplicate: name };
    directives.set(name, sources);
  }
  return { directives };
}

/** The problems with a policy, as short messages. An empty list means the policy passes. */
export function checkCsp(policy) {
  const parsed = parseCsp(policy);
  if (parsed.duplicate !== undefined) return [`directive ${parsed.duplicate} appears twice`];
  const problems = [];
  for (const name of directiveNames(parsed.directives)) {
    if (!ALLOWED.has(name)) problems.push(`unexpected directive ${name}`);
  }
  for (const [name, allowed] of ALLOWED) {
    const sources = parsed.directives.get(name);
    if (sources === undefined) {
      problems.push(`${name} is missing`);
      continue;
    }
    for (const source of sources) {
      if (!allowed.includes(source)) problems.push(`${name} allows ${source}`);
    }
  }
  return problems;
}

function directiveNames(directives) {
  return [...directives.keys()];
}

function main() {
  const configPath = fileURLToPath(new URL('../apps/desktop/src-tauri/tauri.conf.json', import.meta.url));
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  const policy = config?.app?.security?.csp;
  if (typeof policy !== 'string') {
    console.error('check-csp: tauri.conf.json has no production csp string');
    process.exit(1);
  }
  const problems = checkCsp(policy);
  if (problems.length > 0) {
    console.error('check-csp: the production policy fails:');
    for (const problem of problems) console.error(`  - ${problem}`);
    process.exit(1);
  }
  console.log('check-csp: the production policy passes the allow-list (docs/THREAT_MODEL.md, webview rules).');
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main();
}
