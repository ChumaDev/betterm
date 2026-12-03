// @vitest-environment jsdom
// The Known hosts screen (docs/DESIGN.md section 5.13): the table with its status, the reset that needs the host name
// typed out (section 5.8), the remove confirmation, the empty state while the vault is locked, the notice for a key that
// is already gone, and the sidebar item that opens the screen.
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../src/App';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi, KnownHostView } from '../src/api/types';
import { KnownHostsScreen } from '../src/components/KnownHostsScreen';
import { withProviders } from './helpers/providers';

afterEach(() => {
  cleanup();
});

/** The address the table shows for a record, such as 10.0.4.11:22. */
function addressOf(record: KnownHostView): string {
  return `${record.hostname}:${record.port}`;
}

/** The first current record of the demo data. The demo data stores at least one. */
async function currentRecord(api: BettermApi): Promise<KnownHostView> {
  const record = (await api.listKnownHosts()).find((known) => known.replacedAt === null);
  if (!record) throw new Error('the demo data stores a current key');
  return record;
}

describe('Known hosts screen', () => {
  it('lists the stored keys with their status, and a current key offers a reset', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const current = (await api.listKnownHosts()).filter((record) => record.replacedAt === null);
    render(withProviders(api, <KnownHostsScreen />));
    const table = await screen.findByRole('table', { name: 'Known hosts' });
    for (const record of current) {
      expect(within(table).getByText(addressOf(record))).toBeTruthy();
      expect(within(table).getByRole('button', { name: `Reset saved key for ${record.hostname}` })).toBeTruthy();
    }
    expect(within(table).getAllByText('Current').length).toBe(current.length);
  });

  it('resets a key only once the host name is typed, and keeps the old key on record as replaced', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const record = await currentRecord(api);
    render(withProviders(api, <KnownHostsScreen />));

    fireEvent.click(await screen.findByRole('button', { name: `Reset saved key for ${record.hostname}` }));
    const dialog = await screen.findByRole('dialog');
    const confirm = within(dialog).getByRole('button', { name: 'Reset saved key' }) as HTMLButtonElement;
    const input = within(dialog).getByRole('textbox');
    expect(confirm.disabled).toBe(true);
    fireEvent.change(input, { target: { value: 'not-this-host' } });
    expect(confirm.disabled).toBe(true);
    fireEvent.change(input, { target: { value: `  ${record.hostname.toUpperCase()} ` } });
    expect(confirm.disabled).toBe(false);
    fireEvent.click(confirm);

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(await screen.findByText(/^Replaced /)).toBeTruthy();
    expect(screen.getByText(addressOf(record))).toBeTruthy();
    expect(screen.queryByRole('button', { name: `Reset saved key for ${record.hostname}` })).toBeNull();
    const stored = (await api.listKnownHosts()).find((known) => known.id === record.id);
    expect(stored?.replacedAt).not.toBeNull();
  });

  it('removes a record after the confirmation names the host', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const record = await currentRecord(api);
    render(withProviders(api, <KnownHostsScreen />));

    fireEvent.click(await screen.findByRole('button', { name: `Remove saved key for ${record.hostname}` }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText(`Remove the saved key for ${record.hostname}?`)).toBeTruthy();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Remove' }));

    await waitFor(() => expect(screen.queryByText(addressOf(record))).toBeNull());
    expect((await api.listKnownHosts()).some((known) => known.id === record.id)).toBe(false);
  });

  it('shows the empty state while the vault is locked, because the core lists nothing then', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'locked' });
    render(withProviders(api, <KnownHostsScreen />));
    expect(await screen.findByText('No known hosts yet')).toBeTruthy();
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('says the saved key is gone when the reset finds no current key, and closes the dialog', async () => {
    const base = createMockBackend({ latencyMs: 0 });
    const api: BettermApi = {
      ...base,
      resetKnownHost: async () => {
        throw new CoreErrorException('not-found', null);
      },
    };
    const record = await currentRecord(api);
    render(withProviders(api, <KnownHostsScreen />));

    fireEvent.click(await screen.findByRole('button', { name: `Reset saved key for ${record.hostname}` }));
    const dialog = await screen.findByRole('dialog');
    fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: record.hostname } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Reset saved key' }));

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toBe('That saved key no longer exists. The list has been refreshed.');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('opens from the sidebar item', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    render(withProviders(api, <App />));
    fireEvent.click(await screen.findByRole('button', { name: 'Known hosts' }));
    expect(await screen.findByRole('table', { name: 'Known hosts' })).toBeTruthy();
  });
});

describe('Known hosts confirmation and the app shortcuts', () => {
  it('tells the app while a confirmation is open, and clears it when the confirmation closes', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'unlocked' });
    const onModalChange = vi.fn();
    render(withProviders(api, <KnownHostsScreen onModalChange={onModalChange} />));
    const record = await currentRecord(api);

    fireEvent.click(await screen.findByRole('button', { name: `Reset saved key for ${record.hostname}` }));
    expect(onModalChange).toHaveBeenLastCalledWith(true);

    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    expect(onModalChange).toHaveBeenLastCalledWith(false);
  });
});
