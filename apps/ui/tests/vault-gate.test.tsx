// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend, MOCK_RECOVERY_CODE, MOCK_VAULT_PASSWORD } from '../src/api/mock';
import type { BettermApi } from '../src/api/types';
import { VaultGate } from '../src/components/VaultGate';
import { formatRecoveryCode } from '../src/state/vault';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  Reflect.deleteProperty(navigator, 'clipboard');
});

function renderGate(api: BettermApi): BettermApi {
  render(withProviders(api, <VaultGate />));
  return api;
}

const SHELL_MARK = 'No session open.';

function passwordField(label: string): HTMLInputElement {
  return screen.getByLabelText(label) as HTMLInputElement;
}

describe('first screen by vault status', () => {
  it('opens Create when no vault exists, and not the app shell', async () => {
    renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    expect(await screen.findByRole('heading', { name: 'Create your vault' })).toBeTruthy();
    expect(screen.queryByText(SHELL_MARK)).toBeNull();
  });

  it('opens Unlock when the vault is locked, and does not mount the app shell', async () => {
    renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    expect(await screen.findByRole('heading', { name: 'Locked vault' })).toBeTruthy();
    expect(screen.queryByText('api-01')).toBeNull();
    expect(screen.queryByText(SHELL_MARK)).toBeNull();
  });

  it('opens the app when the vault is unlocked', async () => {
    renderGate(createMockBackend({ latencyMs: 0 }));
    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(screen.getByText(SHELL_MARK)).toBeTruthy();
  });

  it('shows the failure and a retry when the status cannot be read, then recovers on retry', async () => {
    const base = createMockBackend({ latencyMs: 0, vault: 'unlocked' });
    const vaultStatus = vi
      .fn<BettermApi['vaultStatus']>()
      .mockRejectedValueOnce(new CoreErrorException('vault-io', null))
      .mockResolvedValue('unlocked');
    renderGate({ ...base, vaultStatus });

    const alert = await screen.findByRole('alert');
    expect(within(alert).getByText(/could not read or write the vault/i)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(vaultStatus).toHaveBeenCalledTimes(2);
  });
});

describe('create vault', () => {
  it('checks the password length and the confirmation before it sends anything', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    const createVault = vi.spyOn(api, 'createVault');
    await screen.findByRole('heading', { name: 'Create your vault' });

    fireEvent.change(passwordField('Master password'), { target: { value: 'short' } });
    fireEvent.blur(passwordField('Master password'));
    expect(screen.getByText('Use at least 12 characters for the master password.')).toBeTruthy();

    fireEvent.change(passwordField('Master password'), { target: { value: 'correct horse 1' } });
    fireEvent.change(passwordField('Confirm master password'), { target: { value: 'correct horse 2' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create vault' }));

    expect(screen.getByText('The two passwords do not match.')).toBeTruthy();
    expect(createVault).not.toHaveBeenCalled();
  });

  it('shows the recovery code once, requires the checkbox, and drops the code on continue', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    const createVault = vi.spyOn(api, 'createVault');
    await screen.findByRole('heading', { name: 'Create your vault' });

    fireEvent.change(passwordField('Master password'), { target: { value: 'correct horse battery' } });
    fireEvent.change(passwordField('Confirm master password'), { target: { value: 'correct horse battery' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create vault' }));

    expect(await screen.findByRole('heading', { name: 'Save your recovery code' })).toBeTruthy();
    expect(createVault).toHaveBeenCalledWith('correct horse battery');
    const shown = formatRecoveryCode(MOCK_RECOVERY_CODE);
    const box = document.querySelector('.recovery-code');
    expect(box?.textContent).toBe(shown);
    expect(box?.textContent?.split('-')).toHaveLength(14);

    fireEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(screen.getByText('Confirm that you stored the recovery code before you continue.')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Save your recovery code' })).toBeTruthy();
    expect(screen.queryByText(SHELL_MARK)).toBeNull();

    fireEvent.click(screen.getByLabelText('I stored the recovery code'));
    fireEvent.click(screen.getByRole('button', { name: 'Continue' }));

    expect(await screen.findByText(SHELL_MARK)).toBeTruthy();
    expect(document.body.textContent).not.toContain(shown);
    expect(document.body.textContent).not.toContain(MOCK_RECOVERY_CODE);
  });

  it('never stores the recovery code in browser storage', async () => {
    renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    await screen.findByRole('heading', { name: 'Create your vault' });
    fireEvent.change(passwordField('Master password'), { target: { value: 'correct horse battery' } });
    fireEvent.change(passwordField('Confirm master password'), { target: { value: 'correct horse battery' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create vault' }));
    await screen.findByRole('heading', { name: 'Save your recovery code' });

    for (const store of [localStorage, sessionStorage]) {
      for (let index = 0; index < store.length; index += 1) {
        const key = store.key(index) ?? '';
        expect(store.getItem(key) ?? '').not.toContain('MOCKMOCK');
      }
    }
  });

  it('copies the code and reports the result', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    await screen.findByRole('heading', { name: 'Create your vault' });
    fireEvent.change(passwordField('Master password'), { target: { value: 'correct horse battery' } });
    fireEvent.change(passwordField('Confirm master password'), { target: { value: 'correct horse battery' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create vault' }));
    await screen.findByRole('heading', { name: 'Save your recovery code' });

    fireEvent.click(screen.getByRole('button', { name: 'Copy' }));
    await waitFor(() => expect(screen.getByText('Recovery code copied.')).toBeTruthy());
    expect(writeText).toHaveBeenCalledWith(formatRecoveryCode(MOCK_RECOVERY_CODE));
  });

  it('says so when the clipboard refuses the code', async () => {
    const writeText = vi.fn().mockRejectedValue(new Error('denied'));
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    await screen.findByRole('heading', { name: 'Create your vault' });
    fireEvent.change(passwordField('Master password'), { target: { value: 'correct horse battery' } });
    fireEvent.change(passwordField('Confirm master password'), { target: { value: 'correct horse battery' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create vault' }));
    await screen.findByRole('heading', { name: 'Save your recovery code' });

    fireEvent.click(screen.getByRole('button', { name: 'Copy' }));
    expect(await screen.findByText('Could not copy the code. Select it and copy it by hand.')).toBeTruthy();
  });
});

describe('unlock', () => {
  it('shows the wrong-password message, keeps the text, and returns focus to the field', async () => {
    renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    await screen.findByRole('heading', { name: 'Locked vault' });
    const field = passwordField('Master password');
    fireEvent.change(field, { target: { value: 'wrong guess' } });
    fireEvent.click(screen.getByRole('button', { name: 'Unlock' }));

    expect(await screen.findByText('Could not unlock with this password.')).toBeTruthy();
    expect(passwordField('Master password').value).toBe('wrong guess');
    expect(document.activeElement).toBe(field);
    expect(screen.queryByText('api-01')).toBeNull();
  });

  it('asks for the password when the field is empty, and does not send a request', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    const unlockVault = vi.spyOn(api, 'unlockVault');
    await screen.findByRole('heading', { name: 'Locked vault' });
    fireEvent.click(screen.getByRole('button', { name: 'Unlock' }));
    expect(screen.getByText('Enter the master password.')).toBeTruthy();
    expect(unlockVault).not.toHaveBeenCalled();
  });

  it('opens the app with the right password', async () => {
    renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    await screen.findByRole('heading', { name: 'Locked vault' });
    fireEvent.change(passwordField('Master password'), { target: { value: MOCK_VAULT_PASSWORD } });
    fireEvent.click(screen.getByRole('button', { name: 'Unlock' }));
    expect(await screen.findByText('api-01')).toBeTruthy();
  });

  it('opens the restore screen from the recovery code link', async () => {
    renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    await screen.findByRole('heading', { name: 'Locked vault' });
    fireEvent.click(screen.getByRole('button', { name: 'Restore with recovery code' }));
    expect(await screen.findByRole('heading', { name: 'Restore with recovery code' })).toBeTruthy();
    expect(screen.getByLabelText('Recovery code')).toBeTruthy();
  });
});

describe('restore with a recovery code', () => {
  async function openRestore(api: BettermApi) {
    await screen.findByRole('heading', { name: 'Locked vault' });
    fireEvent.click(screen.getByRole('button', { name: 'Restore with recovery code' }));
    await screen.findByRole('heading', { name: 'Restore with recovery code' });
    const restoreVault = vi.spyOn(api, 'restoreVault');
    return restoreVault;
  }

  function fillRestore(code: string, password: string, confirmation: string) {
    fireEvent.change(screen.getByLabelText('Recovery code'), { target: { value: code } });
    fireEvent.change(screen.getByLabelText('New master password'), { target: { value: password } });
    fireEvent.change(screen.getByLabelText('Confirm new master password'), { target: { value: confirmation } });
    fireEvent.click(screen.getByRole('button', { name: 'Restore vault' }));
  }

  it('reports a typing error in the code before any request', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    const restoreVault = await openRestore(api);
    fillRestore('0000-AAAA', 'new correct horse', 'new correct horse');
    expect(screen.getByText('This recovery code has a typing error. Check each group.')).toBeTruthy();
    expect(restoreVault).not.toHaveBeenCalled();
  });

  it('shows the recovery-invalid message when the code does not match the vault', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    const restoreVault = await openRestore(api);
    fillRestore('A'.repeat(56), 'new correct horse', 'new correct horse');

    expect(await screen.findByText('That recovery code does not match this vault.')).toBeTruthy();
    expect(restoreVault).toHaveBeenCalledTimes(1);
    expect(screen.getByLabelText('Recovery code').getAttribute('aria-invalid')).toBe('true');
    expect(screen.queryByText('api-01')).toBeNull();
  });

  it('restores with the code typed in any form, and opens the app', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    const restoreVault = await openRestore(api);
    fillRestore(formatRecoveryCode(MOCK_RECOVERY_CODE).toLowerCase(), 'new correct horse', 'new correct horse');

    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(restoreVault).toHaveBeenCalledWith(MOCK_RECOVERY_CODE, 'new correct horse');
  });

  it('checks the new password before it sends a request', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    const restoreVault = await openRestore(api);
    fillRestore(formatRecoveryCode(MOCK_RECOVERY_CODE), 'short', 'short');
    expect(screen.getByText('Use at least 12 characters for the master password.')).toBeTruthy();
    expect(restoreVault).not.toHaveBeenCalled();
  });
});

describe('a vault that changed under a screen', () => {
  it('moves Create to Unlock when the vault turns out to exist already', async () => {
    const base = createMockBackend({ latencyMs: 0, vault: 'absent' });
    const createVault = vi.fn<BettermApi['createVault']>().mockRejectedValue(new CoreErrorException('vault-exists', null));
    const vaultStatus = vi
      .fn<BettermApi['vaultStatus']>()
      .mockResolvedValueOnce('absent')
      .mockResolvedValue('locked');
    renderGate({ ...base, createVault, vaultStatus });

    await screen.findByRole('heading', { name: 'Create your vault' });
    fireEvent.change(passwordField('Master password'), { target: { value: 'correct horse battery' } });
    fireEvent.change(passwordField('Confirm master password'), { target: { value: 'correct horse battery' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create vault' }));

    expect(await screen.findByRole('heading', { name: 'Locked vault' })).toBeTruthy();
    expect(vaultStatus).toHaveBeenCalledTimes(2);
  });

  it('moves Unlock to Create when the vault is gone', async () => {
    const base = createMockBackend({ latencyMs: 0, vault: 'locked' });
    const unlockVault = vi.fn<BettermApi['unlockVault']>().mockRejectedValue(new CoreErrorException('vault-absent', null));
    const vaultStatus = vi
      .fn<BettermApi['vaultStatus']>()
      .mockResolvedValueOnce('locked')
      .mockResolvedValue('absent');
    renderGate({ ...base, unlockVault, vaultStatus });

    await screen.findByRole('heading', { name: 'Locked vault' });
    fireEvent.change(passwordField('Master password'), { target: { value: MOCK_VAULT_PASSWORD } });
    fireEvent.click(screen.getByRole('button', { name: 'Unlock' }));

    expect(await screen.findByRole('heading', { name: 'Create your vault' })).toBeTruthy();
  });
});

describe('lock', () => {
  it('locks with Ctrl Shift L, clears the app state, and returns to Unlock', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0 }));
    const lockVault = vi.spyOn(api, 'lockVault');
    await screen.findByText('api-01');

    fireEvent.keyDown(document.body, { key: 'L', ctrlKey: true, shiftKey: true });

    expect(await screen.findByRole('heading', { name: 'Locked vault' })).toBeTruthy();
    expect(lockVault).toHaveBeenCalledTimes(1);
    expect(screen.queryByText('api-01')).toBeNull();
  });

  it('locks from the sidebar footer button', async () => {
    renderGate(createMockBackend({ latencyMs: 0 }));
    await screen.findByText('api-01');
    fireEvent.click(screen.getByRole('button', { name: /Lock vault/ }));
    expect(await screen.findByRole('heading', { name: 'Locked vault' })).toBeTruthy();
  });

  it('closes an open session first, so no connection outlives the cleared state', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0 }));
    const sessionClose = vi.spyOn(api, 'sessionClose');
    fireEvent.click(await screen.findByText('build-01'));
    const bar = screen.getByLabelText('Session status');
    await waitFor(() => expect(within(bar).getByText('Connected')).toBeTruthy());

    fireEvent.keyDown(document.body, { key: 'L', ctrlKey: true, shiftKey: true });
    await screen.findByRole('heading', { name: 'Locked vault' });
    expect(sessionClose).toHaveBeenCalledTimes(1);

    fireEvent.change(passwordField('Master password'), { target: { value: MOCK_VAULT_PASSWORD } });
    fireEvent.click(screen.getByRole('button', { name: 'Unlock' }));
    expect(await screen.findByText(SHELL_MARK)).toBeTruthy();
  });

  it('stays on the app and says why when the backend refuses the lock', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0 }));
    vi.spyOn(api, 'lockVault').mockRejectedValueOnce(new CoreErrorException('vault-io', null));
    await screen.findByText('api-01');

    fireEvent.keyDown(document.body, { key: 'L', ctrlKey: true, shiftKey: true });

    expect(await screen.findByText(/could not read or write the vault/i)).toBeTruthy();
    expect(screen.getByText('api-01')).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Locked vault' })).toBeNull();
  });
});

describe('join an existing vault from the sync folder', () => {
  it('opens from the create screen, asks for the folder first, and sends nothing when it is empty', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    const joinFromSyncFolder = vi.spyOn(api, 'joinFromSyncFolder');
    const setSyncFolder = vi.spyOn(api, 'setSyncFolder');
    await screen.findByRole('heading', { name: 'Create your vault' });

    fireEvent.click(screen.getByRole('button', { name: 'Join an existing vault' }));
    await screen.findByRole('heading', { name: 'Join from the folder' });
    fireEvent.click(screen.getByRole('button', { name: 'Join' }));

    expect(screen.getByText('Enter the path to the sync folder.')).toBeTruthy();
    expect(setSyncFolder).not.toHaveBeenCalled();
    expect(joinFromSyncFolder).not.toHaveBeenCalled();
  });

  it('saves the folder on the device, then joins with the recovery code and the new password', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'absent' }));
    const setSyncFolder = vi.spyOn(api, 'setSyncFolder');
    const joinFromSyncFolder = vi.spyOn(api, 'joinFromSyncFolder').mockResolvedValue(undefined);
    await screen.findByRole('heading', { name: 'Create your vault' });
    fireEvent.click(screen.getByRole('button', { name: 'Join an existing vault' }));
    await screen.findByRole('heading', { name: 'Join from the folder' });

    fireEvent.change(screen.getByLabelText('Sync folder'), { target: { value: '/mnt/sync/betterm' } });
    fireEvent.change(screen.getByLabelText('Recovery code'), { target: { value: MOCK_RECOVERY_CODE } });
    fireEvent.change(passwordField('New master password'), { target: { value: 'correct horse 3' } });
    fireEvent.change(passwordField('Confirm new master password'), { target: { value: 'correct horse 3' } });
    fireEvent.click(screen.getByRole('button', { name: 'Join' }));

    await waitFor(() => expect(joinFromSyncFolder).toHaveBeenCalledTimes(1));
    expect(setSyncFolder).toHaveBeenCalledWith('/mnt/sync/betterm');
    expect(joinFromSyncFolder).toHaveBeenCalledWith(expect.any(String), 'correct horse 3');
    expect(setSyncFolder.mock.invocationCallOrder[0]).toBeLessThan(joinFromSyncFolder.mock.invocationCallOrder[0] ?? 0);
  });
});

describe('restore from the sync folder, reached while the vault is locked', () => {
  it('opens from Restore with recovery code, saves the folder, and restores through it', async () => {
    const api = renderGate(createMockBackend({ latencyMs: 0, vault: 'locked' }));
    const setSyncFolder = vi.spyOn(api, 'setSyncFolder');
    const restoreFromSyncFolder = vi.spyOn(api, 'restoreFromSyncFolder').mockResolvedValue(undefined);
    fireEvent.click(await screen.findByRole('button', { name: 'Restore with recovery code' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Restore from the sync folder instead' }));
    await screen.findByRole('heading', { name: 'Restore from the folder' });

    fireEvent.change(screen.getByLabelText('Sync folder'), { target: { value: '/mnt/sync/betterm' } });
    fireEvent.change(screen.getByLabelText('Recovery code'), { target: { value: MOCK_RECOVERY_CODE } });
    fireEvent.change(passwordField('New master password'), { target: { value: 'correct horse 4' } });
    fireEvent.change(passwordField('Confirm new master password'), { target: { value: 'correct horse 4' } });
    fireEvent.click(screen.getByRole('button', { name: 'Restore' }));

    await waitFor(() => expect(restoreFromSyncFolder).toHaveBeenCalledTimes(1));
    expect(setSyncFolder).toHaveBeenCalledWith('/mnt/sync/betterm');
    expect(restoreFromSyncFolder).toHaveBeenCalledWith(expect.any(String), 'correct horse 4');
    expect(setSyncFolder.mock.invocationCallOrder[0]).toBeLessThan(restoreFromSyncFolder.mock.invocationCallOrder[0] ?? 0);
  });
});
