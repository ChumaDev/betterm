// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../src/App';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi, HostInput } from '../src/api/types';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
});

function renderApp(api: BettermApi = createMockBackend({ latencyMs: 0 })) {
  render(withProviders(api, <App />));
  return api;
}

describe('App', () => {
  it('lists the demo hosts and shows the empty session state', async () => {
    renderApp();
    expect(await screen.findByText('api-01')).toBeTruthy();
    expect(screen.getByText('pi-nas')).toBeTruthy();
    expect(screen.getByText('No session open.')).toBeTruthy();
  });

  it('asks to trust an unknown host key, then connects once the user trusts it', async () => {
    renderApp();
    fireEvent.click(await screen.findByText('pi-nas'));

    const prompt = await screen.findByRole('dialog', { name: 'Verify the host key for pi-nas.' });
    expect(within(prompt).getByText('SHA256:mock-demo-pi-nas')).toBeTruthy();
    fireEvent.click(within(prompt).getByRole('button', { name: 'Trust and connect' }));

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const bar = screen.getByLabelText('Session status');
    await waitFor(() => expect(within(bar).getByText('Connected')).toBeTruthy());
    expect(screen.getByRole('tab', { name: /pi-nas/ }).getAttribute('aria-selected')).toBe('true');
  });

  it('closes the tab when the user cancels the host-key prompt', async () => {
    renderApp();
    fireEvent.click(await screen.findByText('pi-nas'));
    const prompt = await screen.findByRole('dialog', { name: 'Verify the host key for pi-nas.' });
    fireEvent.click(within(prompt).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('tab', { name: /pi-nas/ })).toBeNull());
    expect(screen.getByText('No session open.')).toBeTruthy();
  });

  it('blocks a changed host key with no trust action and marks the tab blocked', async () => {
    renderApp(createMockBackend({ latencyMs: 0, changedKeyHostIds: ['demo-api-01'] }));
    fireEvent.click(await screen.findByText('api-01'));

    const block = await screen.findByRole('dialog', { name: 'Host key changed for api-01.' });
    expect(within(block).queryByRole('button', { name: 'Trust and connect' })).toBeNull();
    fireEvent.click(within(block).getByRole('button', { name: 'Close' }));

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.getByText('Blocked: host key changed')).toBeTruthy();
  });

  it('opens the command palette with Ctrl K and connects a host from it', async () => {
    renderApp();
    await screen.findByText('build-01');
    fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });

    const palette = await screen.findByRole('dialog', { name: 'Command palette' });
    const input = within(palette).getByRole('combobox');
    fireEvent.change(input, { target: { value: 'build' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    expect(await screen.findByRole('tab', { name: /build-01/ })).toBeTruthy();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('opens the Add host panel from the keyboard and reports the new host in the list', async () => {
    renderApp();
    await screen.findByText('api-01');
    fireEvent.keyDown(document.body, { key: 'N', ctrlKey: true, shiftKey: true });

    const panel = await screen.findByRole('dialog', { name: 'New host' });
    fireEvent.change(within(panel).getByLabelText('Label'), { target: { value: 'lab-box' } });
    fireEvent.change(within(panel).getByLabelText('Address'), { target: { value: '10.0.9.9' } });
    fireEvent.change(within(panel).getByLabelText('Username'), { target: { value: 'ops' } });
    const password = panel.querySelector<HTMLInputElement>('input[type="password"]');
    if (!password) throw new Error('the password field is missing');
    fireEvent.change(password, { target: { value: 'throwaway-test-value' } });
    fireEvent.click(within(panel).getByRole('button', { name: 'Save host' }));

    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'New host' })).toBeNull());
    expect(screen.getByText('lab-box')).toBeTruthy();
  });

  it('shows a planned screen for Keychain, not an error', async () => {
    renderApp();
    fireEvent.click(await screen.findByRole('button', { name: /Keychain/ }));
    expect(screen.getByRole('heading', { name: 'Keychain' })).toBeTruthy();
    expect(document.querySelector('.panel-empty .tag')?.textContent).toBe('Planned (M1)');
    expect(screen.queryByRole('alert')).toBeNull();
  });
  it('opens the host picker for a new tab with Ctrl Shift T and opens the chosen host', async () => {
    renderApp();
    await screen.findByText('api-01');
    fireEvent.keyDown(document.body, { key: 'T', ctrlKey: true, shiftKey: true });

    const picker = await screen.findByRole('dialog', { name: 'Choose a host' });
    fireEvent.click(within(picker).getByRole('button', { name: /build-01/ }));
    expect(await screen.findByRole('tab', { name: /build-01/ })).toBeTruthy();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('shows the vault failure instead of an empty host list when the hosts cannot be read', async () => {
    const backend = createMockBackend({ latencyMs: 0 });
    const api: BettermApi = {
      ...backend,
      listHosts: () => Promise.reject(new CoreErrorException('vault-fork', null)),
    };
    renderApp(api);
    const alert = await screen.findByRole('alert');
    expect(within(alert).getByText(/Two versions of this item differ/)).toBeTruthy();
    expect(screen.queryByText('api-01')).toBeNull();
  });

  it('lists Quick connect in the palette and stages a target that is discarded once the connection opens', async () => {
    const backend = createMockBackend({ latencyMs: 0 });
    const discardQuickConnect = vi.fn(backend.discardQuickConnect);
    const addHost = vi.fn(backend.addHost);
    // The mock refuses an empty password, which the core accepts. The stand-in below gives the mock a value to stage, so
    // the test can reach the trust prompt and then the connection. The spy sees the input the App sent, which is asserted.
    const stageQuickConnect = vi.fn((input: HostInput) =>
      backend.stageQuickConnect({ ...input, auth: { kind: 'password', password: 'stand-in' } }),
    );
    const api: BettermApi = { ...backend, addHost, stageQuickConnect, discardQuickConnect };
    renderApp(api);
    await screen.findByText('build-01');
    fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
    const palette = await screen.findByRole('dialog', { name: 'Command palette' });
    const input = within(palette).getByRole('combobox');
    fireEvent.change(input, { target: { value: 'quick' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    const dialog = await screen.findByRole('dialog', { name: 'Quick connect' });
    expect(within(dialog).getByText(/Quick connect does not save the host/)).toBeTruthy();
    fireEvent.change(within(dialog).getByLabelText('Address'), { target: { value: 'deploy@10.0.4.11' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Connect' }));

    await waitFor(() => expect(stageQuickConnect).toHaveBeenCalledTimes(1));
    // The target is staged, not saved: the vault's host call is never used.
    expect(addHost).not.toHaveBeenCalled();
    expect(stageQuickConnect.mock.calls[0]?.[0]).toMatchObject({
      name: 'deploy@10.0.4.11',
      hostname: '10.0.4.11',
      port: 22,
      username: 'deploy',
      auth: { kind: 'password', password: '' },
    });
    const prompt = await screen.findByRole('dialog', { name: 'Verify the host key for deploy@10.0.4.11.' });
    expect(discardQuickConnect).not.toHaveBeenCalled();
    fireEvent.click(within(prompt).getByRole('button', { name: 'Trust and connect' }));

    const bar = screen.getByLabelText('Session status');
    await waitFor(() => expect(within(bar).getByText('Connected')).toBeTruthy());
    await waitFor(() => expect(discardQuickConnect).toHaveBeenCalledTimes(1));
    const staged = await stageQuickConnect.mock.results[0]?.value;
    expect(discardQuickConnect).toHaveBeenCalledWith(staged?.id);
  });
});
