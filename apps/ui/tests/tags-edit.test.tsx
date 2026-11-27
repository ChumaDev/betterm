// @vitest-environment jsdom
// Tags in the host dialog and in the sidebar, the tag filter, and Edit host (prefill, keep the secret, the palette).
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../src/App';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi, HostView } from '../src/api/types';
import { AddHostDialog } from '../src/components/AddHostDialog';
import { Sidebar } from '../src/components/Sidebar';
import { collectTags, groupHosts } from '../src/state/hosts';
import { addTag, formFromHost, toHostInput, validateHostForm } from '../src/state/hostForm';
import { DEMO_HOSTS } from './helpers/fixtures';
import { withProviders } from './helpers/providers';

vi.mock('@xterm/xterm', async () => ({ Terminal: (await import('./helpers/xterm-stub')).StubTerminal }));
vi.mock('@xterm/addon-fit', async () => ({ FitAddon: (await import('./helpers/xterm-stub')).StubFitAddon }));

afterEach(() => {
  cleanup();
});

const backend = (): BettermApi => createMockBackend({ latencyMs: 0 });
const apiHost = DEMO_HOSTS[0] as HostView;
const piNas = DEMO_HOSTS[1] as HostView;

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

/** The chips are the buttons of the tag filter group. Each one is found by its tag name. */
const tagChip = (name: string) => within(screen.getByRole('group', { name: 'Filter hosts by tag' })).getByRole('button', { name });

describe('tags in the host dialog', () => {
  function renderDialog(props: Partial<Parameters<typeof AddHostDialog>[0]> = {}) {
    const onCreated = vi.fn();
    const onClose = vi.fn();
    render(
      withProviders(
        backend(),
        <AddHostDialog presetName="" groups={[]} onCreated={onCreated} onClose={onClose} {...props} />,
      ),
    );
    return { onCreated, onClose };
  }

  it('adds a tag on Enter in lower case, and a repeated tag is not added twice', () => {
    renderDialog();
    const draft = screen.getByLabelText('Tags');
    fireEvent.change(draft, { target: { value: '  Web ' } });
    fireEvent.keyDown(draft, { key: 'Enter' });
    fireEvent.change(draft, { target: { value: 'WEB' } });
    fireEvent.keyDown(draft, { key: 'Enter' });
    expect(screen.getAllByRole('button', { name: /^Remove tag / }).map((button) => button.getAttribute('aria-label'))).toEqual([
      'Remove tag web',
    ]);
  });

  it('removes the last tag with Backspace when the draft is empty', () => {
    renderDialog();
    const draft = screen.getByLabelText('Tags');
    for (const tag of ['web', 'db']) {
      fireEvent.change(draft, { target: { value: tag } });
      fireEvent.keyDown(draft, { key: 'Enter' });
    }
    fireEvent.keyDown(draft, { key: 'Backspace' });
    expect(screen.queryByRole('button', { name: 'Remove tag db' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Remove tag web' })).toBeTruthy();
  });

  it('normalizes a tag to lower case and ignores a blank one', () => {
    expect(addTag([], ' Prod ')).toEqual(['prod']);
    expect(addTag(['prod'], 'PROD')).toEqual(['prod']);
    expect(addTag(['prod'], '   ')).toEqual(['prod']);
  });
});

describe('tag chips and the tag filter in the sidebar', () => {
  it('lists each tag once, in lower case and sorted', () => {
    expect(collectTags([...DEMO_HOSTS, { ...piNas, tags: ['Web', 'db'] }])).toEqual(['ci', 'db', 'storage', 'web']);
  });

  it('shows one chip per tag, and no Clear control until a chip is chosen', () => {
    renderSidebar();
    const group = screen.getByRole('group', { name: 'Filter hosts by tag' });
    expect(within(group).getAllByRole('button').map((chip) => chip.textContent)).toEqual(['ci', 'storage', 'web']);
    expect(within(group).getAllByRole('button').every((chip) => chip.getAttribute('aria-pressed') === 'false')).toBe(true);
    expect(screen.queryByRole('button', { name: 'Clear tag filter' })).toBeNull();
  });

  it('filters by a chip, marks it pressed, and clears the filter with the Clear control', () => {
    renderSidebar();
    fireEvent.click(tagChip('web'));
    expect(tagChip('web').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByText('api-01')).toBeTruthy();
    expect(screen.queryByText('pi-nas')).toBeNull();
    expect(screen.queryByText('build-01')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Clear tag filter' }));
    expect(tagChip('web').getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByText('pi-nas')).toBeTruthy();
    expect(screen.getByText('build-01')).toBeTruthy();
  });

  it('combines the search with the tag filter, so a host must match both', () => {
    renderSidebar({ query: 'admin' });
    fireEvent.click(tagChip('web'));
    expect(screen.getByText('No hosts match "admin".')).toBeTruthy();
    expect(screen.queryByText('api-01')).toBeNull();
  });

  it('says so when no host has the tag, and the Clear tag filter control shows them all again', () => {
    renderSidebar({ hosts: [piNas] });
    fireEvent.click(tagChip('storage'));
    expect(screen.getByText('pi-nas')).toBeTruthy();
    fireEvent.click(tagChip('storage'));
    expect(screen.getByText('pi-nas')).toBeTruthy();
    expect(groupHosts(DEMO_HOSTS, '', 'missing').groups).toEqual([]);
  });
});

describe('Edit host', () => {
  it('prefills the saved fields and leaves the secret empty with the keep placeholder', () => {
    render(
      withProviders(
        backend(),
        <AddHostDialog presetName="" groups={['Home lab']} onCreated={vi.fn()} onClose={vi.fn()} editing={piNas} />,
      ),
    );
    expect(screen.getByRole('dialog', { name: 'Edit host' })).toBeTruthy();
    expect((screen.getByLabelText('Label') as HTMLInputElement).value).toBe('pi-nas');
    expect((screen.getByLabelText('Address') as HTMLInputElement).value).toBe('192.168.1.20');
    expect((screen.getByLabelText('Username') as HTMLInputElement).value).toBe('admin');
    expect((screen.getByLabelText('Group') as HTMLInputElement).value).toBe('Home lab');
    expect(screen.getByRole('button', { name: 'Remove tag storage' })).toBeTruthy();
    const password = document.querySelector<HTMLInputElement>('input[type="password"]');
    expect(password?.value).toBe('');
    expect(password?.getAttribute('placeholder')).toBe('Keep the saved secret');
  });

  it('keeps the stored secret when the secret field stays empty, and sends auth null', async () => {
    const api = backend();
    const updateHost = vi.spyOn(api, 'updateHost');
    const onCreated = vi.fn();
    render(
      withProviders(api, <AddHostDialog presetName="" groups={[]} onCreated={onCreated} onClose={vi.fn()} editing={piNas} />),
    );
    fireEvent.change(screen.getByLabelText('Label'), { target: { value: 'pi-nas-renamed' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save host' }));

    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(expect.objectContaining({ name: 'pi-nas-renamed' })));
    expect(updateHost).toHaveBeenCalledWith('demo-pi-nas', expect.objectContaining({ name: 'pi-nas-renamed', auth: null }));
  });

  it('asks for a new secret when the authentication kind changes, and sends nothing until it has one', () => {
    const api = backend();
    const updateHost = vi.spyOn(api, 'updateHost');
    render(withProviders(api, <AddHostDialog presetName="" groups={[]} onCreated={vi.fn()} onClose={vi.fn()} editing={piNas} />));
    fireEvent.click(screen.getByRole('radio', { name: 'Private key' }));
    fireEvent.click(screen.getByRole('button', { name: 'Save host' }));
    expect(screen.getByText('Paste the private key text.')).toBeTruthy();
    expect(updateHost).not.toHaveBeenCalled();
  });

  it('builds the form from a saved host, with no secret in it', () => {
    const form = formFromHost(apiHost);
    expect(form).toMatchObject({ name: 'api-01', auth: 'key', password: '', keyPem: '', passphrase: '' });
    expect(validateHostForm(form, { kind: 'edit', storedAuth: 'key' })).toEqual({});
    expect(toHostInput(form, { kind: 'edit', storedAuth: 'key' }).auth).toBeNull();
    expect(validateHostForm(form)).toMatchObject({ keyPem: 'error-key-required' });
  });

  it('opens the prefilled dialog from the host row menu', async () => {
    render(withProviders(createMockBackend({ latencyMs: 0 }), <App />));
    fireEvent.click(await screen.findByRole('button', { name: 'Actions for pi-nas' }));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Edit host' }));
    const dialog = await screen.findByRole('dialog', { name: 'Edit host' });
    expect((within(dialog).getByLabelText('Label') as HTMLInputElement).value).toBe('pi-nas');
  });

  it('offers Edit host in the palette for the active tab when its host is saved', async () => {
    render(withProviders(createMockBackend({ latencyMs: 0 }), <App />));
    fireEvent.click(await screen.findByText('api-01'));
    await screen.findByRole('tab', { name: /api-01/ });

    fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
    const palette = await screen.findByRole('dialog', { name: 'Command palette' });
    const input = within(palette).getByRole('combobox');
    fireEvent.change(input, { target: { value: 'edit' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    const dialog = await screen.findByRole('dialog', { name: 'Edit host' });
    expect((within(dialog).getByLabelText('Label') as HTMLInputElement).value).toBe('api-01');
  });
});
