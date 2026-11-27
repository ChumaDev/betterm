#!/usr/bin/env node
// Enforces the crate dependency rules in ADR 0001, section Dependency rules.
//
// Reads `cargo metadata --format-version 1 --no-deps --locked` and checks that each workspace crate
// depends on exactly the internal crates allowed for it. It also checks that each crate carries the
// license that ADR 0004 assigns. Exits 1 and lists every violation on failure.
//
// Usage:
//   node scripts/check-dependency-rules.mjs
//   node scripts/check-dependency-rules.mjs --metadata <file.json>   (check a saved metadata document)

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

// Allowed internal dependencies per crate (the table in ADR 0001, section Dependency rules).
// Each set is exact: a crate must depend on every crate listed and on
// no other workspace crate. App shells are listed with their row, which is `betterm-core` only.
export const ALLOWED_DEPS = new Map([
  ['betterm-secret', []],
  ['betterm-crypto', ['betterm-secret']],
  ['betterm-sync', []],
  ['betterm-vault', ['betterm-crypto', 'betterm-sync', 'betterm-secret']],
  ['betterm-ssh', ['betterm-secret']],
  ['betterm-sftp', ['betterm-ssh', 'betterm-secret']],
  [
    'betterm-core',
    [
      'betterm-secret',
      'betterm-crypto',
      'betterm-sync',
      'betterm-vault',
      'betterm-ssh',
      'betterm-sftp',
    ],
  ],
  ['betterm-server', ['betterm-sync', 'betterm-crypto', 'betterm-secret']],
  // App shell (ADR 0001, dependency rules): the desktop shell depends on betterm-core only.
  ['betterm-desktop', ['betterm-core']],
]);

export const SERVER_CRATE = 'betterm-server';
export const SERVER_LICENSE = 'AGPL-3.0-or-later';
export const DEFAULT_LICENSE = 'MPL-2.0';

export function expectedLicense(crateName) {
  return crateName === SERVER_CRATE ? SERVER_LICENSE : DEFAULT_LICENSE;
}

/** Returns a list of human-readable violations. An empty list means the graph passes. */
export function findViolations(metadata) {
  const violations = [];
  const packages = metadata.packages ?? [];
  const names = new Set(packages.map((pkg) => pkg.name));

  for (const name of ALLOWED_DEPS.keys()) {
    if (!names.has(name)) {
      violations.push(`${name} is in the dependency table but is not a workspace crate`);
    }
  }

  for (const pkg of packages) {
    if (!ALLOWED_DEPS.has(pkg.name)) {
      violations.push(`${pkg.name} is not in the dependency table; add it with its rule in ADR 0001`);
      continue;
    }

    const allowed = new Set(ALLOWED_DEPS.get(pkg.name));
    // Every declared dependency counts, including dev and build dependencies.
    const internal = new Set(
      (pkg.dependencies ?? []).map((dep) => dep.name).filter((dep) => names.has(dep)),
    );

    for (const dep of [...internal].sort()) {
      if (!allowed.has(dep)) {
        violations.push(`${pkg.name} depends on ${dep}, which the ADR 0001 rules do not allow`);
      }
    }
    for (const dep of [...allowed].sort()) {
      if (!internal.has(dep)) {
        violations.push(`${pkg.name} must depend on ${dep} (ADR 0001) but does not`);
      }
    }

    const license = expectedLicense(pkg.name);
    if (pkg.license !== license) {
      violations.push(`${pkg.name} has license "${pkg.license ?? 'none'}", expected "${license}" (ADR 0004)`);
    }
  }

  return violations;
}

function loadMetadata(argv) {
  const flag = argv.indexOf('--metadata');
  if (flag !== -1) {
    const path = argv[flag + 1];
    if (!path) {
      throw new Error('--metadata needs a file path');
    }
    return JSON.parse(readFileSync(path, 'utf8'));
  }
  const output = execFileSync(
    'cargo',
    ['metadata', '--format-version', '1', '--no-deps', '--locked'],
    { cwd: ROOT, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'] },
  );
  return JSON.parse(output);
}

function main(argv) {
  let metadata;
  try {
    metadata = loadMetadata(argv);
  } catch (error) {
    console.error(`Dependency rule check could not read cargo metadata: ${error.message.split('\n')[0]}`);
    return 2;
  }

  const violations = findViolations(metadata);
  if (violations.length > 0) {
    console.error('Dependency rule check failed:');
    for (const violation of violations) {
      console.error(`  - ${violation}`);
    }
    return 1;
  }

  console.log(`Dependency rules OK: ${ALLOWED_DEPS.size} crates checked against ADR 0001 and ADR 0004.`);
  return 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}
