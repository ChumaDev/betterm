// Checks the mock applies to a host input and a recovery code, as the core does (DESIGN 5.2 and 7).
import { CoreErrorException } from '../errors';
import type { HostAuthInput, HostInput, HostView } from '../types';

export function cloneView(view: HostView): HostView {
  return { ...view, tags: [...view.tags] };
}

export function invalid(): never {
  throw new CoreErrorException('invalid-input', null);
}

export function isValidHostname(hostname: string): boolean {
  return hostname.length > 0 && !/\s/.test(hostname);
}

export function normalizeGroup(group: string | null): string | null {
  return group && group.trim() !== '' ? group.trim() : null;
}

export function normalizeTags(tags: readonly string[]): string[] {
  return tags.map((tag) => tag.trim()).filter((tag) => tag !== '');
}

/** Checks every field except the credential, which the caller checks separately. */
export function validateFields(input: HostInput): void {
  if (input.name.trim() === '') invalid();
  if (!isValidHostname(input.hostname)) invalid();
  if (!Number.isInteger(input.port) || input.port < 1 || input.port > 65535) invalid();
  if (input.username.trim() === '') invalid();
}

export function validateSecret(auth: HostAuthInput): void {
  if (auth.kind === 'password' && auth.password === '') invalid();
  if (auth.kind === 'key' && !auth.keyPem.includes('PRIVATE KEY')) invalid();
}

/** True for a UUID in its hyphenated form, which is how the core writes every id. */
export function isUuid(text: string): boolean {
  return /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(text);
}

const HYPHENATED = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SIMPLE = /^[0-9a-f]{32}$/;

/**
 * The lower-case hyphenated form of an id in a form the core parses: hyphenated, simple (32 digits), `urn:uuid:` followed by
 * the hyphenated form, or braces around the hyphenated form. Any other text gives null, which the core reads as not found.
 */
export function canonicalUuid(text: string): string | null {
  const lower = text.toLowerCase();
  if (lower.startsWith('urn:uuid:') || (lower.startsWith('{') && lower.endsWith('}'))) {
    const inner = lower.startsWith('{') ? lower.slice(1, -1) : lower.slice('urn:uuid:'.length);
    return HYPHENATED.test(inner) ? inner : null;
  }
  if (SIMPLE.test(lower)) {
    return `${lower.slice(0, 8)}-${lower.slice(8, 12)}-${lower.slice(12, 16)}-${lower.slice(16, 20)}-${lower.slice(20)}`;
  }
  return HYPHENATED.test(lower) ? lower : null;
}

/** The recovery code as the core compares it: no hyphens or spaces, and upper case. */
export function canonicalRecoveryCode(code: string): string {
  return code.replace(/[\s-]/g, '').toUpperCase();
}
