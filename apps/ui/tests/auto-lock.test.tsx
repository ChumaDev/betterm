// @vitest-environment jsdom
// Auto-lock in the webview (docs/DESIGN.md section 5.15): a lock from the shell returns to the unlock screen, and input is
// reported to the shell, at most once per interval, only while the app shell is open.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi } from '../src/api/types';
import { VaultGate } from '../src/components/VaultGate';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
});

const UNLOCK_INTRO = 'Enter your master password to unlock the vault.';

describe('auto-lock in the webview', () => {
  it('a lock from the shell returns to the unlock screen', async () => {
    const base = createMockBackend({ latencyMs: 0 });
    let fireLocked: (() => void) | undefined;
    const api: BettermApi = {
      ...base,
      onVaultLocked: (handler) => {
        fireLocked = handler;
        return () => undefined;
      },
    };
    render(withProviders(api, <VaultGate />));
    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(fireLocked).toBeDefined();

    act(() => fireLocked?.());
    expect(await screen.findByText(UNLOCK_INTRO)).toBeTruthy();
  });

  it('input reaches the shell, and a burst inside one interval is reported once', async () => {
    const base = createMockBackend({ latencyMs: 0 });
    const reportActivity = vi.fn(async () => undefined);
    const api: BettermApi = { ...base, reportActivity };
    render(withProviders(api, <VaultGate />));
    await screen.findByText('api-01');

    fireEvent.keyDown(window, { key: 'a' });
    fireEvent.keyDown(window, { key: 'b' });
    fireEvent.pointerDown(window);
    expect(reportActivity).toHaveBeenCalledTimes(1);
  });

  it('nothing is reported once the unlock screen is shown', async () => {
    const base = createMockBackend({ latencyMs: 0 });
    let fireLocked: (() => void) | undefined;
    const reportActivity = vi.fn(async () => undefined);
    const api: BettermApi = {
      ...base,
      reportActivity,
      onVaultLocked: (handler) => {
        fireLocked = handler;
        return () => undefined;
      },
    };
    render(withProviders(api, <VaultGate />));
    await screen.findByText('api-01');
    act(() => fireLocked?.());
    await screen.findByText(UNLOCK_INTRO);

    fireEvent.keyDown(window, { key: 'x' });
    expect(reportActivity).not.toHaveBeenCalled();
  });
});
