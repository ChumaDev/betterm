import { describe, expect, it } from 'vitest';
import { failureText } from '../src/i18n/failure';
import { loadLocalizer } from '../src/i18n/loader';

const NEW_CODES: Array<[string, string]> = [
  ['vault-locked', 'The vault is locked. Unlock it to continue.'],
  ['vault-absent', 'No vault exists yet. Create one to continue.'],
  ['vault-exists', 'A vault already exists. Unlock it instead.'],
  ['wrong-password', 'Could not unlock with this password.'],
  ['recovery-invalid', 'That recovery code does not match this vault.'],
  [
    'vault-integrity',
    'Betterm could not verify this vault, so it did not open it. Nothing was changed. Check the vault folder, then try again.',
  ],
  [
    'vault-fork',
    'Two versions of this item differ. Betterm kept both and changed nothing. Review the conflicts to choose one.',
  ],
  [
    'fork-changed',
    'The versions changed while you were reviewing them. Nothing was changed. Review the current versions, then choose again.',
  ],
  ['vault-io', 'Betterm could not read or write the vault. Check that its folder is available, then try again.'],
];

describe('failure text for the vault codes (en-US)', () => {
  it.each(NEW_CODES)('maps %s to its sentence', async (code, sentence) => {
    const { t } = await loadLocalizer(['en-US']);
    expect(failureText(t, code, '')).toBe(sentence);
  });

  it('gives every new code its own sentence, and never the generic one', async () => {
    const { t } = await loadLocalizer(['en-US']);
    const generic = failureText(t, 'ui-unknown', '');
    const sentences = NEW_CODES.map(([code]) => failureText(t, code, ''));
    expect(new Set(sentences).size).toBe(NEW_CODES.length);
    for (const sentence of sentences) expect(sentence).not.toBe(generic);
  });

  it('keeps a code the UI does not know on the generic sentence', async () => {
    const { t } = await loadLocalizer(['en-US']);
    expect(failureText(t, 'some-future-code', '')).toBe('Betterm could not complete this action. Try again.');
  });
});

describe('failure text for the vault codes (ru)', () => {
  it('uses the formal Russian sentence for a wrong password and for a recovery code that does not match', async () => {
    const { t } = await loadLocalizer(['ru']);
    expect(failureText(t, 'wrong-password', '')).toBe('Не удалось разблокировать с этим паролем.');
    expect(failureText(t, 'recovery-invalid', '')).toBe('Этот код восстановления не совпадает с этим хранилищем.');
  });
});
