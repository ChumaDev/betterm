import { describe, expect, it } from 'vitest';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend, MOCK_VAULT_PASSWORD } from '../src/api/mock';

async function codeOf(promise: Promise<unknown>): Promise<string | null> {
  try {
    await promise;
    return null;
  } catch (thrown) {
    return thrown instanceof CoreErrorException ? thrown.code : 'other';
  }
}

describe('sync methods of the mock backend', () => {
  it('has no sync folder until one is set, and keeps the one it is given', async () => {
    const api = createMockBackend({ vault: 'unlocked' });
    expect(await api.getSyncFolder()).toBeNull();
    await api.setSyncFolder('/shared/betterm');
    expect(await api.getSyncFolder()).toBe('/shared/betterm');
  });

  it('refuses a blank folder path with invalid-input', async () => {
    const api = createMockBackend({ vault: 'unlocked' });
    expect(await codeOf(api.setSyncFolder('   '))).toBe('invalid-input');
  });

  it('cannot run a pass without a folder, and runs one with a folder set', async () => {
    const api = createMockBackend({ vault: 'unlocked' });
    expect(await codeOf(api.syncNow())).toBe('unreachable');
    await api.setSyncFolder('/shared/betterm');
    const pass = await api.syncNow();
    expect(pass).toEqual({
      recordsPushed: 0,
      recordsPulled: 0,
      recordsRefused: 0,
      recordsPending: 0,
      headerSelected: true,
    });
  });

  it('needs an unlocked vault for a pass', async () => {
    const api = createMockBackend({ vault: 'locked' });
    await api.setSyncFolder('/shared/betterm');
    expect(await codeOf(api.syncNow())).toBe('vault-locked');
  });

  it('cannot restore without a folder, and does not restore from one in the browser', async () => {
    const api = createMockBackend({ vault: 'unlocked' });
    expect(await codeOf(api.restoreFromSyncFolder('ABCD-EFGH', MOCK_VAULT_PASSWORD))).toBe('unreachable');
    await api.setSyncFolder('/shared/betterm');
    expect(await codeOf(api.restoreFromSyncFolder('ABCD-EFGH', MOCK_VAULT_PASSWORD))).toBe('not-implemented');
  });

  it('does not join from a folder in the browser, and a join needs no vault', async () => {
    const api = createMockBackend({ vault: 'absent' });
    expect(await codeOf(api.joinFromSyncFolder('ABCD-EFGH', MOCK_VAULT_PASSWORD))).toBe('not-implemented');
  });
});
