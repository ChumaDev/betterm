// @vitest-environment jsdom
// The import result (the count and each skipped alias with its reason) and the copy for each new failure code.
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../src/App';
import { createMockBackend } from '../src/api/mock';
import type { ImportResult } from '../src/api/types';
import { ImportResultDialog } from '../src/components/ImportResultDialog';
import { failureText, skipReasonText } from '../src/i18n/failure';
import { loadLocalizer } from '../src/i18n/loader';
import { withProviders } from './helpers/providers';
import { DEMO_HOSTS } from './helpers/fixtures';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
});

const twoHosts: ImportResult['imported'] = [
  { ...DEMO_HOSTS[0]!, id: 'x1', name: 'staging-web', group: null, authKind: 'key', tags: [] },
  { ...DEMO_HOSTS[0]!, id: 'x2', name: 'db-replica', group: null, authKind: 'key', tags: [] },
];

describe('import result', () => {
  it('says how many hosts were added and lists each skipped alias with its reason in words', () => {
    const result: ImportResult = {
      imported: twoHosts,
      skipped: [
        { alias: 'legacy-bastion', reason: 'passphrase-protected-key' },
        { alias: 'nameless', reason: 'no-hostname' },
      ],
    };
    render(withProviders(createMockBackend({ latencyMs: 0 }), <ImportResultDialog result={result} onClose={vi.fn()} />));
    expect(screen.getByRole('dialog', { name: 'Import from SSH config' })).toBeTruthy();
    expect(screen.getByText('Added 2 hosts.')).toBeTruthy();
    expect(screen.getByText('legacy-bastion')).toBeTruthy();
    expect(screen.getByText('Its key is protected by a passphrase. Add this host by hand.')).toBeTruthy();
    expect(screen.getByText('nameless')).toBeTruthy();
    expect(screen.getByText('This entry has no host name.')).toBeTruthy();
  });

  it('says that nothing was added when no host is new, and shows no skipped list when nothing was skipped', () => {
    render(
      withProviders(
        createMockBackend({ latencyMs: 0 }),
        <ImportResultDialog result={{ imported: [], skipped: [] }} onClose={vi.fn()} />,
      ),
    );
    expect(screen.getByText('No new hosts were added.')).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Skipped entries' })).toBeNull();
  });

  it('imports from the SSH config through the New host menu, lists the new hosts, and closes', async () => {
    render(withProviders(createMockBackend({ latencyMs: 0 }), <App />));
    await screen.findByText('api-01');
    fireEvent.click(screen.getByRole('button', { name: 'More ways to add a host' }));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Import from SSH config' }));

    const dialog = await screen.findByRole('dialog', { name: 'Import from SSH config' });
    expect(within(dialog).getByText('Added 2 hosts.')).toBeTruthy();
    expect(within(dialog).getByText('legacy-bastion')).toBeTruthy();
    expect(screen.getByText('staging-web')).toBeTruthy();
    expect(screen.getByText('db-replica')).toBeTruthy();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.getByText('staging-web')).toBeTruthy();
  });
});

describe('failure copy for the new codes', () => {
  it('names what happened and the next step, in English, for each SFTP code', async () => {
    const i18n = await loadLocalizer(['en-US']);
    expect(failureText(i18n.t, 'sftp-failed', 'api-01')).toBe(
      'The file operation did not finish on the server. Check the folder, then try again.',
    );
    expect(failureText(i18n.t, 'path-exists', 'api-01')).toBe(
      'An item with this name already exists here. Choose another name.',
    );
    expect(failureText(i18n.t, 'permission-denied', 'api-01')).toBe(
      'The server does not allow this for your account. Choose another folder.',
    );
    expect(failureText(i18n.t, 'sftp-closed', 'api-01')).toBe(
      'The file connection is closed. Open the panel again to reconnect.',
    );
    expect(failureText(i18n.t, 'invalid-path', 'api-01')).toBe(
      'That name or path is not valid. Remove any slash from the name, then try again.',
    );
  });

  it('gives each import skip reason its own sentence, and a generic one for an unknown reason', async () => {
    const i18n = await loadLocalizer(['en-US']);
    const sentences = [
      'no-hostname',
      'passphrase-protected-key',
      'key-unreadable',
      'include-not-supported',
      'match-not-supported',
    ].map((reason) => skipReasonText(i18n.t, reason));
    expect(new Set(sentences).size).toBe(5);
    expect(sentences.every((sentence) => sentence.endsWith('.'))).toBe(true);
    expect(skipReasonText(i18n.t, 'something-new')).toBe('This entry was skipped.');
  });

  it('uses the formal form of address in Russian for the new copy', async () => {
    const i18n = await loadLocalizer(['ru']);
    expect(failureText(i18n.t, 'sftp-failed', '')).toContain('Проверьте папку');
    expect(failureText(i18n.t, 'sftp-closed', '')).toContain('Откройте панель');
    expect(skipReasonText(i18n.t, 'passphrase-protected-key')).toContain('Добавьте этот хост');
  });
});
