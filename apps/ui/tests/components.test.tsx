// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi, HostView, SessionEvent, SyncStatusView } from '../src/api/types';
import { AddHostDialog } from '../src/components/AddHostDialog';
import { CommandPalette } from '../src/components/CommandPalette';
import { ConfirmDialog } from '../src/components/ConfirmDialog';
import { HostKeyDialog } from '../src/components/HostKeyDialog';
import { EmptySession, PlannedScreen } from '../src/components/Panels';
import { Sidebar } from '../src/components/Sidebar';
import { StatusBar } from '../src/components/StatusBar';
import { SyncSettings } from '../src/components/SyncSettings';
import { TabBar } from '../src/components/TabBar';
import { TerminalPane } from '../src/components/TerminalPane';
import { SessionIO } from '../src/state/sessionIO';
import type { PaletteItem } from '../src/state/palette';
import { DEMO_HOSTS, tab } from './helpers/fixtures';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

import { stubInstances } from './helpers/xterm-stub';

afterEach(() => {
  cleanup();
  stubInstances.length = 0;
});

const backend = (): BettermApi => createMockBackend({ latencyMs: 0 });

describe('Sidebar', () => {
  function renderSidebar(overrides: Partial<Parameters<typeof Sidebar>[0]> = {}) {
    const props = {
      hosts: DEMO_HOSTS,
      activeHostId: null,
      hostStatus: () => 'offline' as const,
      query: '',
      onQueryChange: vi.fn(),
      view: 'sessions' as const,
      onSelectView: vi.fn(),
      onConnect: vi.fn(),
      onQuickConnect: vi.fn(),
      onNewHost: vi.fn(),
      onImport: vi.fn(),
      onEdit: vi.fn(),
      onRemove: vi.fn(),
      onOpenPalette: vi.fn(),
      ...overrides,
    };
    render(withProviders(backend(), <Sidebar {...props} />));
    return props;
  }

  it('groups hosts and lists the ungrouped ones last', () => {
    renderSidebar();
    expect(screen.getByRole('button', { name: /Production/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Home lab/ })).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Ungrouped' })).toBeTruthy();
    expect(screen.getByText('build-01')).toBeTruthy();
  });

  it('connects a host when its row is chosen', () => {
    const props = renderSidebar();
    fireEvent.click(screen.getByText('pi-nas'));
    expect(props.onConnect).toHaveBeenCalledWith(expect.objectContaining({ name: 'pi-nas' }));
  });

  it('reports a search with no matches and clears it on request', () => {
    const props = renderSidebar({ query: 'zzz' });
    expect(screen.getByText('No hosts match "zzz".')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Clear search' }));
    expect(props.onQueryChange).toHaveBeenCalledWith('');
  });

  it('marks the planned entries as Planned (M1) and reports the choice', () => {
    const props = renderSidebar();
    const keychain = screen.getByRole('button', { name: /Keychain/ });
    expect(within(keychain).getByText('Planned (M1)')).toBeTruthy();
    fireEvent.click(keychain);
    expect(props.onSelectView).toHaveBeenCalledWith('keychain');
  });

  it('marks the current view and shows each host status as text', () => {
    renderSidebar({ view: 'known-hosts', hostStatus: (id) => (id === 'demo-pi-nas' ? 'connected' : 'offline') });
    expect(screen.getByRole('button', { name: /Known hosts/ }).getAttribute('aria-current')).toBe('page');
    expect(screen.getByText('Connected')).toBeTruthy();
  });
});

describe('TabBar', () => {
  const tabs = [
    tab({ id: 't1', hostName: 'api-01', status: 'connected', sessionId: 's1' }),
    tab({ id: 't2', hostName: 'pi-nas', status: 'blocked', errorCode: 'host-key-changed' }),
  ];

  it('shows each tab with its state as text and marks the active tab', () => {
    render(
      withProviders(
        backend(),
        <TabBar tabs={tabs} activeId="t1" onActivate={vi.fn()} onClose={vi.fn()} onNewTab={vi.fn()} onQuickConnect={vi.fn()} />,
      ),
    );
    expect(screen.getByRole('tab', { name: /api-01/ }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByText('Blocked: host key changed')).toBeTruthy();
  });

  it('moves to the next tab with the arrow key', () => {
    const onActivate = vi.fn();
    render(
      withProviders(
        backend(),
        <TabBar tabs={tabs} activeId="t1" onActivate={onActivate} onClose={vi.fn()} onNewTab={vi.fn()} onQuickConnect={vi.fn()} />,
      ),
    );
    fireEvent.keyDown(screen.getByRole('tablist'), { key: 'ArrowRight' });
    expect(onActivate).toHaveBeenCalledWith('t2');
  });

  it('closes a tab through its named close button', () => {
    const onClose = vi.fn();
    render(
      withProviders(
        backend(),
        <TabBar tabs={tabs} activeId="t1" onActivate={vi.fn()} onClose={onClose} onNewTab={vi.fn()} onQuickConnect={vi.fn()} />,
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: 'Close api-01' }));
    expect(onClose).toHaveBeenCalledWith('t1');
  });
});

describe('HostKeyDialog', () => {
  it('asks to trust an unknown key, with Cancel as the default focus', () => {
    const onTrust = vi.fn();
    const onClose = vi.fn();
    render(
      withProviders(
        backend(),
        <HostKeyDialog
          mode="unknown"
          host="pi-nas"
          address="192.168.1.20:22"
          fingerprint="SHA256:mock-demo-pi-nas"
          onTrust={onTrust}
          onClose={onClose}
        />,
      ),
    );
    const dialog = screen.getByRole('dialog', { name: 'Verify the host key for pi-nas.' });
    expect(within(dialog).getByText('SHA256:mock-demo-pi-nas')).toBeTruthy();
    expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Cancel' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Trust and connect' }));
    expect(onTrust).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('blocks a changed key with no trust action', () => {
    const onClose = vi.fn();
    render(
      withProviders(
        backend(),
        <HostKeyDialog mode="changed" host="router" address="10.0.0.1:22" fingerprint="SHA256:presented" onClose={onClose} />,
      ),
    );
    const dialog = screen.getByRole('dialog', { name: 'Host key changed for router.' });
    expect(within(dialog).queryByRole('button', { name: 'Trust and connect' })).toBeNull();
    expect(within(dialog).getByText('SHA256:presented')).toBeTruthy();
    expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Close' }));
  });
});

describe('HostKeyDialog review action', () => {
  it('opens Known hosts from a changed key, and offers no review when the caller gives none', () => {
    const onReview = vi.fn();
    const { unmount } = render(
      withProviders(
        backend(),
        <HostKeyDialog mode="changed" host="router" address="10.0.0.1:22" fingerprint="SHA256:x" onReview={onReview} onClose={() => {}} />,
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: 'Review known host' }));
    expect(onReview).toHaveBeenCalledTimes(1);
    unmount();
    render(
      withProviders(
        backend(),
        <HostKeyDialog mode="changed" host="router" address="10.0.0.1:22" fingerprint="SHA256:x" onClose={() => {}} />,
      ),
    );
    expect(screen.queryByRole('button', { name: 'Review known host' })).toBeNull();
  });
});

describe('ConfirmDialog', () => {
  it('names the item and keeps the danger action an outline', () => {
    const onConfirm = vi.fn();
    render(
      withProviders(
        backend(),
        <ConfirmDialog
          id="remove"
          title="Remove pi-nas?"
          body="Betterm forgets this host."
          cancelLabel="Cancel"
          confirmLabel="Remove host"
          onCancel={vi.fn()}
          onConfirm={onConfirm}
        />,
      ),
    );
    const confirm = screen.getByRole('button', { name: 'Remove host' });
    expect(confirm.className).toContain('btn-danger');
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Cancel' }));
    fireEvent.click(confirm);
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe('AddHostDialog', () => {
  // The Password radio shares its label text with the password field, so the field is found by its type.
  const passwordField = () => document.querySelector<HTMLInputElement>('input[type="password"]');

  function renderForm(api: BettermApi = backend(), onCreated = vi.fn(), onClose = vi.fn()) {
    render(
      withProviders(
        api,
        <AddHostDialog presetName="" groups={['Production']} onCreated={onCreated} onClose={onClose} />,
      ),
    );
    return { onCreated, onClose };
  }

  it('shows the required-field messages on submit and sends nothing', () => {
    const api = backend();
    const addHost = vi.spyOn(api, 'addHost');
    renderForm(api);
    fireEvent.click(screen.getByRole('button', { name: 'Save host' }));
    expect(screen.getByText('Enter a label for this host.')).toBeTruthy();
    expect(screen.getByText('Enter a host name or an IP address.')).toBeTruthy();
    expect(screen.getByText('Enter a username.')).toBeTruthy();
    expect(addHost).not.toHaveBeenCalled();
  });

  it('validates a field when it loses focus', () => {
    renderForm();
    const port = screen.getByLabelText('Port');
    fireEvent.change(port, { target: { value: '0' } });
    fireEvent.blur(port);
    expect(screen.getByText('Use a number from 1 to 65535.')).toBeTruthy();
    expect(port.getAttribute('aria-invalid')).toBe('true');
    fireEvent.change(port, { target: { value: '2222' } });
    expect(screen.queryByText('Use a number from 1 to 65535.')).toBeNull();
  });

  it('creates the host through the backend and reports it', async () => {
    const { onCreated } = renderForm();
    fireEvent.change(screen.getByLabelText('Label'), { target: { value: 'lab-box' } });
    fireEvent.change(screen.getByLabelText('Address'), { target: { value: '10.0.9.9' } });
    fireEvent.change(screen.getByLabelText('Username'), { target: { value: 'ops' } });
    fireEvent.change(passwordField() as HTMLInputElement, { target: { value: 'throwaway-test-value' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save host' }));
    await vi.waitFor(() => expect(onCreated).toHaveBeenCalledWith(expect.objectContaining({ name: 'lab-box' })));
    const created = onCreated.mock.calls[0]?.[0] as HostView;
    expect(JSON.stringify(created)).not.toContain('throwaway-test-value');
  });

  it('opens with focus on the first field, not on the close button', () => {
    renderForm();
    expect(document.activeElement).toBe(screen.getByLabelText('Label'));
  });

  it('asks before it discards a dirty form, and Keep editing returns to it', () => {
    renderForm();
    fireEvent.change(screen.getByLabelText('Label'), { target: { value: 'half done' } });
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    expect(screen.getByRole('heading', { name: 'Discard changes?' })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Keep editing' }));
    fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }));
    expect((screen.getByLabelText('Label') as HTMLInputElement).value).toBe('half done');
  });

  it('closes at once when nothing was entered', () => {
    const { onClose } = renderForm();
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('adds a tag on Enter and removes it by its named button', () => {
    renderForm();
    const draft = screen.getByLabelText('Tags');
    fireEvent.change(draft, { target: { value: 'web' } });
    fireEvent.keyDown(draft, { key: 'Enter' });
    expect(screen.getByText('web')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Remove tag web' }));
    expect(screen.queryByText('web')).toBeNull();
  });

  it('asks for a private key when key authentication is chosen', () => {
    renderForm();
    fireEvent.click(screen.getByRole('radio', { name: 'Private key' }));
    expect(screen.getByLabelText('Private key text')).toBeTruthy();
    expect(document.querySelector('input[id$="-password"]')).toBeNull();
  });
});

describe('CommandPalette', () => {
  const items: PaletteItem[] = [
    { kind: 'host', id: 'h-api', hostId: 'demo-api-01', title: 'api-01', subtitle: 'deploy@10.0.4.11' },
    { kind: 'host', id: 'h-pi', hostId: 'demo-pi-nas', title: 'pi-nas', subtitle: 'admin@192.168.1.20' },
    { kind: 'action', id: 'new-host', action: 'new-host', title: 'New host' },
    { kind: 'action', id: 'settings', action: 'settings', title: 'Settings' },
  ];

  function renderPalette(onRun = vi.fn(), onClose = vi.fn()) {
    render(withProviders(backend(), <CommandPalette items={items} onRun={onRun} onClose={onClose} />));
    return { onRun, onClose, input: screen.getByRole('combobox') as HTMLInputElement };
  }

  it('filters the list as the user types and runs the active item on Enter', () => {
    const { onRun, input } = renderPalette();
    fireEvent.change(input, { target: { value: 'nas' } });
    const options = screen.getAllByRole('option');
    expect(options).toHaveLength(1);
    expect(options[0]?.textContent).toContain('pi-nas');
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onRun).toHaveBeenCalledWith(expect.objectContaining({ kind: 'host', hostId: 'demo-pi-nas' }), false);
  });

  it('moves the selection with the arrow keys and runs in a new tab on Shift Enter', () => {
    const { onRun, input } = renderPalette();
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    expect(screen.getAllByRole('option')[1]?.getAttribute('aria-selected')).toBe('true');
    fireEvent.keyDown(input, { key: 'Enter', shiftKey: true });
    expect(onRun).toHaveBeenCalledWith(expect.objectContaining({ title: 'pi-nas' }), true);
  });

  it('closes on Escape', () => {
    const { onClose, input } = renderPalette();
    fireEvent.keyDown(input, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('offers a row that creates a host with the typed name when nothing matches', () => {
    const { onRun, input } = renderPalette();
    fireEvent.change(input, { target: { value: 'xyz' } });
    expect(screen.getByText('No matches for "xyz".')).toBeTruthy();
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onRun).toHaveBeenCalledWith(expect.objectContaining({ action: 'new-host', presetName: 'xyz' }), false);
  });

  it('keeps focus in the palette with Tab and restores it to the previous element on close', () => {
    const outside = document.createElement('button');
    outside.textContent = 'outside';
    document.body.appendChild(outside);
    outside.focus();
    const { input } = renderPalette();
    expect(document.activeElement).toBe(input);
    fireEvent.keyDown(input, { key: 'Tab' });
    expect(document.activeElement).toBe(input);
    cleanup();
    expect(document.activeElement).toBe(outside);
    outside.remove();
  });
});

describe('StatusBar', () => {
  it('reads No session when no tab is active', () => {
    render(withProviders(backend(), <StatusBar tab={null} />));
    expect(screen.getByText('No session')).toBeTruthy();
  });

  it('shows the state, the host name and the session time of the active tab', () => {
    const connectedAt = Date.now() - 3_723_000;
    render(
      withProviders(
        backend(),
        <StatusBar tab={tab({ status: 'connected', sessionId: 's1', connectedAt, hostName: 'api-01' })} />,
      ),
    );
    const bar = screen.getByLabelText('Session status');
    expect(within(bar).getByText('Connected')).toBeTruthy();
    expect(within(bar).getByText('api-01')).toBeTruthy();
    expect(within(bar).getByText('01:02:03')).toBeTruthy();
  });
});

describe('Panels', () => {
  it('shows a planned screen as Planned (M1), not as an error', () => {
    render(withProviders(backend(), <PlannedScreen view="keychain" />));
    expect(screen.getByRole('heading', { name: 'Keychain' })).toBeTruthy();
    expect(screen.getByText('Planned (M1)')).toBeTruthy();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('offers a new tab from the empty session state', () => {
    const onNewTab = vi.fn();
    render(withProviders(backend(), <EmptySession onNewTab={onNewTab} />));
    expect(screen.getByText('No session open.')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'New tab' }));
    expect(onNewTab).toHaveBeenCalledTimes(1);
  });
});

describe('TerminalPane', () => {
  const pane = (overrides: Partial<Parameters<typeof TerminalPane>[0]> = {}) => {
    const props = {
      tab: tab({ status: 'connected', sessionId: 's1' }),
      address: 'deploy@10.0.4.11',
      active: true,
      modalOpen: false,
      io: new SessionIO(),
      onInput: vi.fn(),
      onSize: vi.fn(),
      onReconnect: vi.fn(),
      onReviewKnownHosts: vi.fn(),
      onClose: vi.fn(),
      sftpOpen: false,
      sftpAvailable: true,
      onToggleSftp: vi.fn(),
      ...overrides,
    };
    render(withProviders(backend(), <TerminalPane {...props} />));
    return props;
  };

  it('sends keystrokes to the session only while it is connected', () => {
    const props = pane();
    stubInstances.at(-1)?.emitData('ls\r');
    expect(props.onInput).toHaveBeenCalledWith('s1', 'ls\r');
  });

  it('ignores keystrokes while the tab is still connecting', () => {
    const props = pane({ tab: tab({ status: 'connecting' }) });
    stubInstances.at(-1)?.emitData('ls\r');
    expect(props.onInput).not.toHaveBeenCalled();
    expect(screen.getByRole('status').textContent).toBe('Connecting to api-01…');
  });

  it('replays output that arrived before the terminal attached', () => {
    const io = new SessionIO();
    io.push('s1', new TextEncoder().encode('hello'));
    pane({ io });
    const written = stubInstances.at(-1)?.written ?? [];
    expect(new TextDecoder().decode(written[0])).toBe('hello');
  });

  it('reports its size after it fits', () => {
    const props = pane();
    expect(props.onSize).toHaveBeenCalledWith('t1', 100, 30);
  });

  it('offers Reconnect after the remote host closed the connection', () => {
    const props = pane({ tab: tab({ status: 'closed', sessionId: null }) });
    expect(screen.getByText(/The remote host closed the connection/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Reconnect' }));
    expect(props.onReconnect).toHaveBeenCalledWith('t1');
  });

  it('names the failure and offers Retry for an authentication error', () => {
    pane({ tab: tab({ status: 'error', errorCode: 'auth-failed' }) });
    expect(screen.getByRole('alert').textContent).toContain('The server rejected the saved credentials for api-01.');
    expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
  });

  it('offers Review known host on a blocked tab, and the button calls the caller', () => {
    const onReviewKnownHosts = vi.fn();
    pane({ tab: tab({ status: 'blocked', errorCode: 'host-key-changed' }), onReviewKnownHosts });
    fireEvent.click(screen.getByRole('button', { name: 'Review known host' }));
    expect(onReviewKnownHosts).toHaveBeenCalledTimes(1);
  });

  it('shows a changed key as a blocked tab with no output and no retry', () => {
    pane({ tab: tab({ status: 'blocked', errorCode: 'host-key-changed' }) });
    expect(screen.getByRole('alert').textContent).toContain('The host key for api-01 changed.');
    expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
  });

  it('is hidden while another tab is shown', () => {
    pane({ active: false });
    const section = screen.getByLabelText('Terminal, api-01', { selector: 'section' });
    expect(section.hasAttribute('hidden')).toBe(true);
  });

  it('keeps focus out of the terminal while a dialog or the palette is open', () => {
    pane({ modalOpen: true });
    expect(stubInstances.at(-1)?.focused).toBe(false);
  });

  it('gives the terminal focus when its tab is shown with no dialog open', () => {
    pane({ modalOpen: false });
    expect(stubInstances.at(-1)?.focused).toBe(true);
  });

  it('receives session events through the output buffer, not through the component', () => {
    const io = new SessionIO();
    pane({ io });
    const event: SessionEvent = { sessionId: 's1', kind: 'output', dataB64: 'aGk=' };
    io.push(event.sessionId, new Uint8Array([104, 105]));
    expect(new TextDecoder().decode(stubInstances.at(-1)?.written.at(-1))).toBe('hi');
  });
});

describe('SyncSettings', () => {
  it('says the saved folder could not be read, and retries, instead of saying no folder is set', async () => {
    let reads = 0;
    const api: BettermApi = {
      ...backend(),
      getSyncFolder: async () => {
        reads += 1;
        if (reads === 1) throw new Error('read failed');
        return '/srv/sync';
      },
    };
    render(withProviders(api, <SyncSettings />));
    expect(await screen.findByText('Betterm could not read the saved sync folder.')).toBeTruthy();
    expect(screen.queryByText('No sync folder is set on this device.')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(await screen.findByText('/srv/sync')).toBeTruthy();
    expect(reads).toBe(2);
  });

  it('shows each automatic pass as it arrives, and the reason a pass failed', async () => {
    let emit: ((status: SyncStatusView) => void) | undefined;
    const api: BettermApi = {
      ...backend(),
      getSyncFolder: async () => '/srv/sync',
      onSyncStatus: (handler) => {
        emit = handler;
        return () => undefined;
      },
    };
    render(withProviders(api, <SyncSettings />));
    expect(
      await screen.findByText('Automatic sync has not run yet. It runs while the vault is open and a sync folder is set.'),
    ).toBeTruthy();

    const pass = { recordsPushed: 2, recordsPulled: 1, recordsRefused: 0, recordsPending: 0, headerSelected: true };
    act(() => emit?.({ pass, error: null }));
    expect(await screen.findByText('Automatic sync: sent 2, received 1, refused 0, waiting 0.')).toBeTruthy();
    expect(screen.queryByText(/has not run yet/)).toBeNull();

    act(() => emit?.({ pass: null, error: { code: 'unreachable', detail: null } }));
    expect(
      await screen.findByText(
        /The last automatic sync did not finish\. The folder cannot be read or written right now\./,
      ),
    ).toBeTruthy();
    expect(screen.queryByText(/Automatic sync: sent/)).toBeNull();
  });

  it('shows the pass that ran while the screen was closed', async () => {
    const api: BettermApi = {
      ...backend(),
      getSyncFolder: async () => '/srv/sync',
      getSyncStatus: async () => ({
        pass: { recordsPushed: 0, recordsPulled: 3, recordsRefused: 1, recordsPending: 0, headerSelected: true },
        error: null,
      }),
    };
    render(withProviders(api, <SyncSettings />));
    expect(await screen.findByText('Automatic sync: sent 0, received 3, refused 1, waiting 0.')).toBeTruthy();
  });
});
