// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke, listen } = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));

import { CoreErrorException } from '../src/api/errors';
import { createTauriBackend } from '../src/api/client';

describe('Tauri backend: vault commands', () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it('calls the five vault commands by their Rust names, with camelCase arguments', async () => {
    const api = createTauriBackend();

    invoke.mockResolvedValueOnce('locked');
    expect(await api.vaultStatus()).toBe('locked');
    expect(invoke).toHaveBeenLastCalledWith('vault_status', undefined);

    invoke.mockResolvedValueOnce({ code: 'ABCD' });
    expect(await api.createVault('correct horse battery')).toEqual({ code: 'ABCD' });
    expect(invoke).toHaveBeenLastCalledWith('create_vault', { password: 'correct horse battery' });

    invoke.mockResolvedValueOnce(undefined);
    await api.unlockVault('correct horse battery');
    expect(invoke).toHaveBeenLastCalledWith('unlock_vault', { password: 'correct horse battery' });

    await api.lockVault();
    expect(invoke).toHaveBeenLastCalledWith('lock_vault', undefined);

    await api.restoreVault('ABCD-EFGH', 'new correct horse');
    expect(invoke).toHaveBeenLastCalledWith('restore_vault', {
      recoveryCode: 'ABCD-EFGH',
      newPassword: 'new correct horse',
    });
  });

  it('turns a vault failure from the core into a CoreErrorException with its code', async () => {
    const api = createTauriBackend();
    invoke.mockRejectedValueOnce({ code: 'recovery-invalid', detail: null });
    const error = await api.restoreVault('ABCD', 'new').then(
      () => null,
      (thrown: unknown) => thrown,
    );
    expect(error).toBeInstanceOf(CoreErrorException);
    expect((error as CoreErrorException).code).toBe('recovery-invalid');
  });
});
