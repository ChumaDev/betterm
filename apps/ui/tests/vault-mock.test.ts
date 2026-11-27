import { describe, expect, it } from 'vitest';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend, MOCK_RECOVERY_CODE, MOCK_VAULT_PASSWORD } from '../src/api/mock';
import { formatRecoveryCode } from '../src/state/vault';

async function expectCode(promise: Promise<unknown>, code: string): Promise<void> {
  const error = await promise.then(
    () => null,
    (thrown: unknown) => thrown,
  );
  expect(error).toBeInstanceOf(CoreErrorException);
  expect((error as CoreErrorException).code).toBe(code);
}

describe('mock vault: status and unlock', () => {
  it('starts unlocked by default, so the app shell renders at once', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    expect(await api.vaultStatus()).toBe('unlocked');
    expect((await api.listHosts()).length).toBeGreaterThan(0);
  });

  it('starts locked with the fixed test password, and refuses host operations until it opens', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'locked' });
    expect(MOCK_VAULT_PASSWORD).toBe('correct horse');
    expect(await api.vaultStatus()).toBe('locked');
    await expectCode(api.listHosts(), 'vault-locked');
    await expectCode(api.connect('demo-api-01', true, 80, 24), 'vault-locked');

    await expectCode(api.unlockVault('wrong'), 'wrong-password');
    expect(await api.vaultStatus()).toBe('locked');

    await api.unlockVault(MOCK_VAULT_PASSWORD);
    expect(await api.vaultStatus()).toBe('unlocked');
    expect((await api.listHosts()).length).toBeGreaterThan(0);
  });

  it('locks and unlocks, and a second lock does nothing', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    await api.lockVault();
    expect(await api.vaultStatus()).toBe('locked');
    await api.lockVault();
    expect(await api.vaultStatus()).toBe('locked');
    await api.unlockVault(MOCK_VAULT_PASSWORD);
    expect(await api.vaultStatus()).toBe('unlocked');
  });

  it('reports vault-absent for every operation that needs a vault that does not exist', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'absent' });
    expect(await api.vaultStatus()).toBe('absent');
    await expectCode(api.listHosts(), 'vault-absent');
    await expectCode(api.unlockVault(MOCK_VAULT_PASSWORD), 'vault-absent');
    await expectCode(api.lockVault(), 'vault-absent');
    await expectCode(api.restoreVault(MOCK_RECOVERY_CODE, 'correct horse'), 'vault-absent');
  });
});

describe('mock vault: create and restore', () => {
  it('creates the vault, returns the recovery code once, and leaves the vault unlocked', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'absent' });
    const view = await api.createVault('a new master password');
    expect(view.code).toBe(MOCK_RECOVERY_CODE);
    expect(await api.vaultStatus()).toBe('unlocked');
    await expectCode(api.createVault('another'), 'vault-exists');
  });

  it('opens with the password it was created with, and not with the fixed test password', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'absent' });
    await api.createVault('a new master password');
    await api.lockVault();
    await expectCode(api.unlockVault(MOCK_VAULT_PASSWORD), 'wrong-password');
    await api.unlockVault('a new master password');
    expect(await api.vaultStatus()).toBe('unlocked');
  });

  it('refuses an empty master password on create', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'absent' });
    await expectCode(api.createVault(''), 'invalid-input');
    expect(await api.vaultStatus()).toBe('absent');
  });

  it('restores with a recovery code that is not in canonical form, and sets the new password', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'locked' });
    await expectCode(api.restoreVault('A'.repeat(56), 'new correct horse'), 'recovery-invalid');
    expect(await api.vaultStatus()).toBe('locked');

    const typed = formatRecoveryCode(MOCK_RECOVERY_CODE).toLowerCase();
    await api.restoreVault(typed, 'new correct horse');
    expect(await api.vaultStatus()).toBe('unlocked');

    await api.lockVault();
    await expectCode(api.unlockVault(MOCK_VAULT_PASSWORD), 'wrong-password');
    await api.unlockVault('new correct horse');
    expect(await api.vaultStatus()).toBe('unlocked');
  });
});
