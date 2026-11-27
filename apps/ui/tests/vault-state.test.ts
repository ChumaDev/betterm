import { describe, expect, it } from 'vitest';
import {
  MIN_PASSWORD_CHARS,
  RECOVERY_CODE_LENGTH,
  checkNewPassword,
  checkRecoveryCodeForm,
  firstScreenFor,
  formatRecoveryCode,
  normalizeRecoveryCode,
} from '../src/state/vault';

// A code of the right shape: 56 Base32 characters (ADR 0006). It is not a real code.
const CODE = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567ABCDEFGHIJKLMNOPQRSTUVWX';

describe('first screen by vault status', () => {
  it('shows Create for an absent vault, Unlock for a locked one, and the app for an unlocked one', () => {
    expect(firstScreenFor('absent')).toBe('create');
    expect(firstScreenFor('locked')).toBe('unlock');
    expect(firstScreenFor('unlocked')).toBe('app');
  });
});

describe('new master password', () => {
  it('requires 12 characters and no more than that to pass', () => {
    expect(MIN_PASSWORD_CHARS).toBe(12);
    expect(checkNewPassword('', '')).toBe('too-short');
    expect(checkNewPassword('a'.repeat(11), 'a'.repeat(11))).toBe('too-short');
    expect(checkNewPassword('a'.repeat(12), 'a'.repeat(12))).toBeNull();
  });

  it('counts characters, not UTF-16 code units, so one emoji counts once', () => {
    expect(checkNewPassword('😀'.repeat(11), '😀'.repeat(11))).toBe('too-short');
    expect(checkNewPassword('😀'.repeat(12), '😀'.repeat(12))).toBeNull();
  });

  it('reports a mismatch only once the length is right', () => {
    expect(checkNewPassword('correct', 'correct')).toBe('too-short');
    expect(checkNewPassword('correct horse', 'correct horse')).toBeNull();
    expect(checkNewPassword('correct horse 1', 'correct horse 2')).toBe('mismatch');
    expect(checkNewPassword('correct horse 1', '')).toBe('mismatch');
  });

  it('does not trim the password, so a trailing space counts', () => {
    expect(checkNewPassword('a'.repeat(11) + ' ', 'a'.repeat(11) + ' ')).toBeNull();
    expect(checkNewPassword('a'.repeat(11) + ' ', 'a'.repeat(11))).toBe('mismatch');
  });
});

describe('recovery code normalization', () => {
  it('upper-cases the code and drops hyphens and spaces', () => {
    expect(normalizeRecoveryCode('abcd-efgh ijkl\tmnop')).toBe('ABCDEFGHIJKLMNOP');
    expect(normalizeRecoveryCode(' - ')).toBe('');
  });

  it('accepts the code with or without hyphens and in any case', () => {
    expect(checkRecoveryCodeForm(CODE)).toBeNull();
    expect(checkRecoveryCodeForm(formatRecoveryCode(CODE))).toBeNull();
    expect(checkRecoveryCodeForm(formatRecoveryCode(CODE).toLowerCase())).toBeNull();
    expect(normalizeRecoveryCode(formatRecoveryCode(CODE).toLowerCase())).toBe(CODE);
  });

  it('reports a missing code before any request', () => {
    expect(checkRecoveryCodeForm('')).toBe('required');
    expect(checkRecoveryCodeForm('  -  ')).toBe('required');
  });

  it('reports a typing error for the wrong length or for a character outside the alphabet', () => {
    expect(RECOVERY_CODE_LENGTH).toBe(56);
    expect(checkRecoveryCodeForm('ABCD')).toBe('typing');
    expect(checkRecoveryCodeForm(CODE.slice(0, 55))).toBe('typing');
    expect(checkRecoveryCodeForm(CODE + 'A')).toBe('typing');
    // 0, 1, 8 and 9 are not in the Base32 alphabet, so each one is a typo.
    for (const bad of ['0', '1', '8', '9']) {
      expect(checkRecoveryCodeForm(CODE.slice(0, -1) + bad), bad).toBe('typing');
    }
  });

  it('groups the code in fours with hyphens for display, and does not double the hyphens', () => {
    const shown = formatRecoveryCode(CODE);
    expect(shown.split('-')).toHaveLength(14);
    expect(shown.split('-').every((group) => group.length === 4)).toBe(true);
    expect(formatRecoveryCode(shown)).toBe(shown);
    expect(formatRecoveryCode('')).toBe('');
  });
});
