// Tests for scripts/check-csp.mjs. Run with `node --test scripts/`. The first test reads the shipped configuration, so it
// fails when the real policy stops passing.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { checkCsp } from './check-csp.mjs';

const SHIPPED = [
  "default-src 'self'",
  "script-src 'self'",
  "style-src 'self' 'unsafe-inline'",
  "object-src 'none'",
  "base-uri 'none'",
  "frame-src 'none'",
  "form-action 'none'",
  "img-src 'self' data:",
  'connect-src ipc: http://ipc.localhost',
].join('; ');

test('the shipped production policy passes', () => {
  const configPath = fileURLToPath(new URL('../apps/desktop/src-tauri/tauri.conf.json', import.meta.url));
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  assert.deepEqual(checkCsp(config.app.security.csp), []);
});

test('the reference policy passes', () => {
  assert.deepEqual(checkCsp(SHIPPED), []);
});

test('unsafe-eval in script-src fails', () => {
  const policy = SHIPPED.replace("script-src 'self'", "script-src 'self' 'unsafe-eval'");
  assert.match(checkCsp(policy).join('\n'), /script-src allows 'unsafe-eval'/);
});

test('a remote origin in script-src fails', () => {
  const policy = SHIPPED.replace("script-src 'self'", 'script-src https://cdn.example.com');
  assert.match(checkCsp(policy).join('\n'), /script-src allows https:\/\/cdn\.example\.com/);
});

test('a remote origin in connect-src fails', () => {
  const policy = SHIPPED.replace('connect-src ipc:', 'connect-src https://api.example.com ipc:');
  assert.match(checkCsp(policy).join('\n'), /connect-src allows https:\/\/api\.example\.com/);
});

test('a missing directive fails', () => {
  const policy = SHIPPED.replace('; frame-src \'none\'', '');
  assert.match(checkCsp(policy).join('\n'), /frame-src is missing/);
});

test('an unexpected directive fails', () => {
  assert.match(checkCsp(`${SHIPPED}; worker-src 'self'`).join('\n'), /unexpected directive worker-src/);
});

test('a directive that appears twice fails, because the browser reads the first one', () => {
  assert.match(checkCsp(`${SHIPPED}; script-src 'self'`).join('\n'), /script-src appears twice/);
});

test('object-src other than none fails', () => {
  const policy = SHIPPED.replace("object-src 'none'", "object-src 'self'");
  assert.match(checkCsp(policy).join('\n'), /object-src allows 'self'/);
});
