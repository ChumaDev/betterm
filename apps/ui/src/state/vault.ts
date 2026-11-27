// The vault rules the create, unlock and restore screens share (docs/DESIGN.md sections 5.2 to 5.4). They are pure, so the
// tests read them directly. The screens call them before any request, so a password that is too short or a recovery
// code with a typing error never reaches the backend. The recovery code checksum is checked by the core, not here.
import type { VaultStatus } from '../api/types';

/** The shortest master password the create and restore screens accept. It is counted in characters, not bytes. */
export const MIN_PASSWORD_CHARS = 12;

/** Characters in a recovery code without its hyphens: 35 bytes in Base32 without padding (ADR 0006). */
export const RECOVERY_CODE_LENGTH = 56;

/** The screen that opens for a vault status: no vault shows Create, a locked vault shows Unlock, an unlocked vault the app. */
export type FirstScreen = 'create' | 'unlock' | 'app';

export function firstScreenFor(status: VaultStatus): FirstScreen {
  switch (status) {
    case 'absent':
      return 'create';
    case 'locked':
      return 'unlock';
    case 'unlocked':
      return 'app';
  }
}

export type PasswordProblem = 'too-short' | 'mismatch';

/**
 * Checks a new master password and its confirmation. It returns the first rule that fails, or null when both pass. The
 * length counts code points, so a character made of two code units counts once.
 */
export function checkNewPassword(password: string, confirmation: string): PasswordProblem | null {
  if (Array.from(password).length < MIN_PASSWORD_CHARS) return 'too-short';
  if (password !== confirmation) return 'mismatch';
  return null;
}

/** Turns a recovery code as typed into its canonical form: upper case, with no hyphens and no spaces. */
export function normalizeRecoveryCode(input: string): string {
  return input.replace(/[\s-]/g, '').toUpperCase();
}

export type RecoveryCodeProblem = 'required' | 'typing';

const BASE32_BODY = /^[A-Z2-7]+$/;

/**
 * Checks the form of a recovery code before any request. It checks that the code is present, that it has the right
 * length and that every character is in the Base32 alphabet (A to Z and 2 to 7). It does not check the checksum.
 */
export function checkRecoveryCodeForm(input: string): RecoveryCodeProblem | null {
  const code = normalizeRecoveryCode(input);
  if (code === '') return 'required';
  if (code.length !== RECOVERY_CODE_LENGTH || !BASE32_BODY.test(code)) return 'typing';
  return null;
}

/** Groups a recovery code in fours with hyphens, for display. The input may be in any form. */
export function formatRecoveryCode(code: string): string {
  return normalizeRecoveryCode(code).match(/.{1,4}/g)?.join('-') ?? '';
}
