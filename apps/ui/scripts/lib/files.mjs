// File locations for the Fluent tooling. Paths are resolved from this file, so the scripts run from any directory.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

export const UI_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
export const EN_US_FTL = resolve(UI_ROOT, 'src/locales/en-US/app.ftl');
export const RU_FTL = resolve(UI_ROOT, 'src/locales/ru/app.ftl');
export const EN_XA_FTL = resolve(UI_ROOT, 'src/locales/en-XA/app.ftl');
export const MESSAGES_TS = resolve(UI_ROOT, 'src/i18n/messages.gen.ts');

/** Reads a source file. A missing source is an error. */
export function readSource(path) {
  return readFileSync(path, 'utf8');
}

/** Reads a generated file. A missing file reads as empty, so the comparison reports it as out of date. */
export function readGenerated(path) {
  return existsSync(path) ? readFileSync(path, 'utf8') : '';
}

/** The path shown in messages, relative to apps/ui with forward slashes. */
export function displayPath(path) {
  return relative(UI_ROOT, path).split(sep).join('/');
}
