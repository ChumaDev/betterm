// @vitest-environment jsdom
// Tests for the window chrome added with the keyboard map: the menus, the New host split button, the host row actions,
// the Quick connect and host picker dialogs, the terminal header and the status bar.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMockBackend } from '../src/api/mock';
import { HostPickerDialog } from '../src/components/HostPickerDialog';
import { Menu, MenuButton, type MenuItem } from '../src/components/Menu';
import { QuickConnectDialog } from '../src/components/QuickConnectDialog';
import { Sidebar } from '../src/components/Sidebar';
import { StatusBar } from '../src/components/StatusBar';
import { TerminalPane } from '../src/components/TerminalPane';
import { SessionIO } from '../src/state/sessionIO';
import { DEMO_HOSTS, tab } from './helpers/fixtures';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

import { stubInstances } from './helpers/xterm-stub';

afterEach(() => {
  cleanup();
  stubInstances.length = 0;
});

const backend = () => createMockBackend({ latencyMs: 0 });

describe('Menu', () => {
  const items = (onRun = vi.fn()): MenuItem[] => [
    { id: 'alpha', label: 'Alpha', onSelect: onRun },
    { id: 'beta', label: 'Beta', disabled: true, tag: 'Planned (M1)', onSelect: vi.fn() },
    { id: 'gamma', label: 'Gamma', shortcut: 'Ctrl K', onSelect: vi.fn() },
  ];

  function renderMenu(onRun = vi.fn()) {
    render(
      withProviders(
        backend(),
        <MenuButton icon="more" label="More options" menuLabel="Options" items={items(onRun)} />,
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: 'More options' }));
    return { onRun, menu: screen.getByRole('menu', { name: 'Options' }) };
  }

  it('focuses the first enabled item, moves with the arrow keys and skips the disabled one', () => {
    renderMenu();
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Alpha' }));
    fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: /Gamma/ }));
    fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Alpha' }));
  });

  it('shows a disabled item with its tag and never runs it', () => {
    const { onRun } = renderMenu();
    const beta = screen.getByRole('menuitem', { name: /Beta/ });
    expect(beta.hasAttribute('disabled')).toBe(true);
    expect(within(beta).getByText('Planned (M1)')).toBeTruthy();
    fireEvent.click(beta);
    expect(onRun).not.toHaveBeenCalled();
  });

  it('runs the item on click and closes the menu', () => {
    const { onRun } = renderMenu();
    fireEvent.click(screen.getByRole('menuitem', { name: 'Alpha' }));
    expect(onRun).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('closes on Escape and returns focus to the button that opened it', () => {
    renderMenu();
    fireEvent.keyDown(document.activeElement as Element, { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'More options' }));
  });

  it('closes on a press outside it', () => {
    renderMenu();
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('opens at a point for a context menu', () => {
    const onClose = vi.fn();
    render(withProviders(backend(), <Menu label="Context" items={items()} placement={{ top: 40, left: 60 }} onClose={onClose} />));
    const menu = screen.getByRole('menu', { name: 'Context' });
    expect(menu.style.top).toBe('40px');
    expect(menu.style.left).toBe('60px');
    fireEvent.keyDown(menu, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledWith(true);
  });
});

describe('Sidebar hosts area', () => {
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

  it('opens the add-host form from the primary part of the New host split button', () => {
    const props = renderSidebar();
    fireEvent.click(screen.getByRole('button', { name: 'New host' }));
    expect(props.onNewHost).toHaveBeenCalledTimes(1);
  });

  it('offers Import from SSH config as an enabled entry, and New group as a disabled Planned (M1) entry', () => {
    const props = renderSidebar();
    fireEvent.click(screen.getByRole('button', { name: 'More ways to add a host' }));
    const menu = screen.getByRole('menu', { name: 'More ways to add a host' });
    const importEntry = within(menu).getByRole('menuitem', { name: /Import from SSH config/ });
    expect(importEntry.hasAttribute('disabled')).toBe(false);
    fireEvent.click(importEntry);
    expect(props.onImport).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: 'More ways to add a host' }));
    const group = within(screen.getByRole('menu', { name: 'More ways to add a host' })).getByRole('menuitem', {
      name: /New group/,
    });
    expect(group.hasAttribute('disabled')).toBe(true);
    expect(within(group).getByText('Planned (M1)')).toBeTruthy();
    expect(within(screen.getByRole('menu', { name: 'More ways to add a host' })).getByRole('menuitem', { name: /New host/ })).toBeTruthy();
  });

  it('starts Quick connect from a host row more button', () => {
    const props = renderSidebar();
    fireEvent.click(screen.getByRole('button', { name: 'Actions for pi-nas' }));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Quick connect' }));
    expect(props.onQuickConnect).toHaveBeenCalledTimes(1);
  });

  it('offers the same actions from a right click on the row, and removes a host from there', () => {
    const props = renderSidebar();
    const row = screen.getByText('pi-nas').closest('li');
    if (!row) throw new Error('the host row is missing');
    fireEvent.contextMenu(row);
    const menu = screen.getByRole('menu', { name: 'Actions for pi-nas' });
    fireEvent.click(within(menu).getByRole('menuitem', { name: 'Remove host' }));
    expect(props.onRemove).toHaveBeenCalledWith(expect.objectContaining({ name: 'pi-nas' }));
  });
});

describe('QuickConnectDialog', () => {
  function renderQuick(onConnect = vi.fn(), initial = '') {
    render(withProviders(backend(), <QuickConnectDialog initial={initial} onConnect={onConnect} onClose={vi.fn()} />));
    return { onConnect, field: screen.getByLabelText('Address') as HTMLInputElement };
  }

  it('says that it does not save the host, and focuses the address field', () => {
    const { field } = renderQuick();
    expect(screen.getByText(/Quick connect does not save the host/)).toBeTruthy();
    expect(document.activeElement).toBe(field);
  });

  it('passes a valid address up as a target with the default port', () => {
    const { onConnect, field } = renderQuick();
    fireEvent.change(field, { target: { value: 'deploy@10.0.4.11' } });
    fireEvent.click(screen.getByRole('button', { name: 'Connect' }));
    expect(onConnect).toHaveBeenCalledWith({ username: 'deploy', hostname: '10.0.4.11', port: 22 }, '');
  });

  it('passes the optional password up with the target, for this connection only', () => {
    const { onConnect, field } = renderQuick();
    fireEvent.change(field, { target: { value: 'deploy@10.0.4.11' } });
    const password = screen.getByLabelText('Password (optional)') as HTMLInputElement;
    expect(password.type).toBe('password');
    fireEvent.change(password, { target: { value: 'hunter2' } });
    fireEvent.click(screen.getByRole('button', { name: 'Connect' }));
    expect(onConnect).toHaveBeenCalledWith({ username: 'deploy', hostname: '10.0.4.11', port: 22 }, 'hunter2');
  });

  it('shows the reason for an address that does not match the format, and connects nothing', () => {
    const { onConnect, field } = renderQuick();
    fireEvent.change(field, { target: { value: 'no-user-here' } });
    fireEvent.click(screen.getByRole('button', { name: 'Connect' }));
    expect(screen.getByText('Enter the address as user@host, or as user@host:port.')).toBeTruthy();
    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect(onConnect).not.toHaveBeenCalled();
  });

  it('refuses a port out of range with its own message', () => {
    const { onConnect } = renderQuick(vi.fn(), 'ops@build.lan:70000');
    fireEvent.click(screen.getByRole('button', { name: 'Connect' }));
    expect(screen.getByText('Use a number from 1 to 65535 after the colon.')).toBeTruthy();
    expect(onConnect).not.toHaveBeenCalled();
  });
});

describe('HostPickerDialog', () => {
  it('opens the chosen host, with the first host focused', () => {
    const onPick = vi.fn();
    render(
      withProviders(
        backend(),
        <HostPickerDialog hosts={DEMO_HOSTS} onPick={onPick} onNewHost={vi.fn()} onClose={vi.fn()} />,
      ),
    );
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /api-01/ }));
    fireEvent.click(screen.getByRole('button', { name: /pi-nas/ }));
    expect(onPick).toHaveBeenCalledWith(expect.objectContaining({ name: 'pi-nas' }));
  });

  it('offers to add a host when there are none', () => {
    const onNewHost = vi.fn();
    render(withProviders(backend(), <HostPickerDialog hosts={[]} onPick={vi.fn()} onNewHost={onNewHost} onClose={vi.fn()} />));
    expect(screen.getByText('No hosts yet. Add a host first, then open it in a tab.')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'New host' }));
    expect(onNewHost).toHaveBeenCalledTimes(1);
  });
});

describe('TerminalPane header', () => {
  const pane = (overrides: Partial<Parameters<typeof TerminalPane>[0]> = {}) => {
    const props = {
      tab: tab({ status: 'connected', sessionId: 's1', hostName: 'api-01' }),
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

  it('shows the host name and the address on the left of the header', () => {
    pane();
    expect(screen.getByText('api-01')).toBeTruthy();
    expect(screen.getByText('deploy@10.0.4.11')).toBeTruthy();
  });

  it('keeps the search button Planned (M2) and makes the SFTP toggle live', () => {
    const props = pane();
    const search = screen.getByRole('button', { name: 'Search output' });
    const sftp = screen.getByRole('button', { name: 'SFTP panel' });
    expect(search.hasAttribute('disabled')).toBe(true);
    expect(search.getAttribute('title')).toBe('Search output (Planned (M2))');
    expect(sftp.hasAttribute('disabled')).toBe(false);
    expect(sftp.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(sftp);
    expect(props.onToggleSftp).toHaveBeenCalledWith('t1');
  });

  it('closes the tab from the more menu', () => {
    const props = pane();
    fireEvent.click(screen.getByRole('button', { name: 'More actions' }));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Close tab' }));
    expect(props.onClose).toHaveBeenCalledWith('t1');
  });
});

describe('StatusBar extras', () => {
  it('shows the terminal size and the encoding, and a dash for latency until M2', () => {
    render(withProviders(backend(), <StatusBar tab={tab({ status: 'connected', sessionId: 's1', size: { cols: 100, rows: 30 } })} />));
    expect(screen.getByText('100 × 30')).toBeTruthy();
    expect(screen.getByText('UTF-8')).toBeTruthy();
    expect(screen.getByText('—')).toBeTruthy();
  });

  it('shows a dash for the size until the pane has measured itself', () => {
    render(withProviders(backend(), <StatusBar tab={tab({ status: 'connecting' })} />));
    expect(screen.getByText('—', { selector: '.st.mono' })).toBeTruthy();
  });
});
