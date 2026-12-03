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

/** The recovery code as the core compares it: no hyphens or spaces, and upper case. */
export function canonicalRecoveryCode(code: string): string {
  return code.replace(/[\s-]/g, '').toUpperCase();
}
