import { describe, expect, it } from 'vitest';
import { decodeBase64, encodeBase64, encodeTextBase64 } from '../src/api/base64';
import type { HostView } from '../src/api/types';
import { failureText } from '../src/i18n/failure';
import { loadLocalizer } from '../src/i18n/loader';
import { groupHosts, hostAddress, hostMatchesQuery } from '../src/state/hosts';
import { matchShortcut, type KeyLike } from '../src/state/shortcuts';
import { SessionIO } from '../src/state/sessionIO';
import { formatElapsed } from '../src/state/time';
import { activeTab, adjacentTabId, initialTabsState, tabsReducer, type TabsState } from '../src/state/tabs';
import {
  addTag,
  emptyHostForm,
  isFormDirty,
  toHostInput,
  validateHostForm,
  type HostForm,
} from '../src/state/hostForm';
import {
  filterPaletteItems,
  highlightSegments,
  parseQuery,
  type PaletteItem,
} from '../src/state/palette';

const hosts: HostView[] = [
  { id: 'a', name: 'api-01', group: 'Production', hostname: '10.0.4.11', port: 22, username: 'deploy', authKind: 'key', tags: ['web'] },
  { id: 'b', name: 'db-primary', group: 'Production', hostname: '10.0.5.3', port: 5432, username: 'postgres', authKind: 'password', tags: ['db'] },
  { id: 'c', name: 'pi-nas', group: 'Home lab', hostname: '192.168.1.20', port: 22, username: 'admin', authKind: 'password', tags: ['storage'] },
  { id: 'd', name: 'build-01', group: null, hostname: '10.0.4.40', port: 22, username: 'deploy', authKind: 'password', tags: [] },
];

function open(state: TabsState, id: string, hostId = 'a', hostName = 'api-01'): TabsState {
  return tabsReducer(state, { type: 'open', id, hostId, hostName });
}

describe('tabs reducer', () => {
  it('opens a tab in the connecting state and makes it active', () => {
    const state = open(initialTabsState, 't1');
    expect(state.activeId).toBe('t1');
    expect(state.tabs[0]).toMatchObject({ status: 'connecting', sessionId: null, hostName: 'api-01' });
  });

  it('applies a session event that arrived before the tab was bound', () => {
    let state = open(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'connected', code: null, at: 500 });
    expect(state.orphans.s1).toEqual({ state: 'connected', code: null, at: 500 });
    state = tabsReducer(state, { type: 'bind', tabId: 't1', sessionId: 's1', at: 900 });
    expect(state.tabs[0]).toMatchObject({ status: 'connected', sessionId: 's1', connectedAt: 500 });
    expect(state.orphans.s1).toBeUndefined();
  });

  it('shows a changed host key as blocked, not as a plain error', () => {
    let state = open(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'bind', tabId: 't1', sessionId: 's1', at: 1 });
    state = tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'error', code: 'host-key-changed', at: 2 });
    expect(state.tabs[0]?.status).toBe('blocked');
    expect(state.tabs[0]?.errorCode).toBe('host-key-changed');
  });

  it('keeps the first connect time across a state change back to connected', () => {
    let state = open(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'bind', tabId: 't1', sessionId: 's1', at: 1 });
    state = tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'connected', code: null, at: 100 });
    state = tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'connected', code: null, at: 999 });
    expect(state.tabs[0]?.connectedAt).toBe(100);
  });

  it('marks activity only on a tab that is not focused, and clears it on focus', () => {
    let state = open(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'bind', tabId: 't1', sessionId: 's1', at: 1 });
    state = open(state, 't2', 'b', 'db-primary');
    state = tabsReducer(state, { type: 'bind', tabId: 't2', sessionId: 's2', at: 1 });
    state = tabsReducer(state, { type: 'activity', sessionId: 's1' });
    expect(state.tabs.find((tab) => tab.id === 't1')?.activity).toBe(true);
    state = tabsReducer(state, { type: 'activate', tabId: 't1' });
    expect(state.tabs.find((tab) => tab.id === 't1')?.activity).toBe(false);
    const unchanged = tabsReducer(state, { type: 'activity', sessionId: 's1' });
    expect(unchanged.tabs.find((tab) => tab.id === 't1')?.activity).toBe(false);
  });

  it('closes the active tab and moves focus to the right neighbour, else the left one', () => {
    let state = open(initialTabsState, 't1');
    state = open(state, 't2');
    state = open(state, 't3');
    state = tabsReducer(state, { type: 'activate', tabId: 't2' });
    state = tabsReducer(state, { type: 'close', tabId: 't2' });
    expect(state.activeId).toBe('t3');
    state = tabsReducer(state, { type: 'close', tabId: 't3' });
    expect(state.activeId).toBe('t1');
    state = tabsReducer(state, { type: 'close', tabId: 't1' });
    expect(state.activeId).toBeNull();
    expect(activeTab(state)).toBeNull();
  });

  it('marks a failed connect with its code and no session', () => {
    let state = open(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'fail', tabId: 't1', code: 'unreachable' });
    expect(state.tabs[0]).toMatchObject({ status: 'error', errorCode: 'unreachable', sessionId: null });
  });

  it('wraps between tabs for Ctrl Tab', () => {
    let state = open(initialTabsState, 't1');
    state = open(state, 't2');
    expect(adjacentTabId(state, 1)).toBe('t1');
    state = tabsReducer(state, { type: 'activate', tabId: 't1' });
    expect(adjacentTabId(state, -1)).toBe('t2');
    expect(adjacentTabId(initialTabsState, 1)).toBeNull();
  });
});

describe('shortcuts', () => {
  const key = (text: string, modifiers: Partial<KeyLike> = {}): KeyLike => ({
    key: text,
    ctrlKey: false,
    shiftKey: false,
    altKey: false,
    metaKey: false,
    ...modifiers,
  });

  it('maps Ctrl K to the palette even though xterm would take the key', () => {
    expect(matchShortcut(key('k', { ctrlKey: true }))).toEqual({ type: 'palette' });
    expect(matchShortcut(key('K', { ctrlKey: true }))).toEqual({ type: 'palette' });
  });

  it('uses the Shift variant for application commands', () => {
    expect(matchShortcut(key('N', { ctrlKey: true, shiftKey: true }))).toEqual({ type: 'new-host' });
    expect(matchShortcut(key('W', { ctrlKey: true, shiftKey: true }))).toEqual({ type: 'close-tab' });
    expect(matchShortcut(key('R', { ctrlKey: true, shiftKey: true }))).toEqual({ type: 'reconnect' });
    expect(matchShortcut(key('B', { ctrlKey: true, shiftKey: true }))).toEqual({ type: 'toggle-sidebar' });
  });

  it('leaves plain Ctrl letters to the shell', () => {
    expect(matchShortcut(key('w', { ctrlKey: true }))).toBeNull();
    expect(matchShortcut(key('r', { ctrlKey: true }))).toBeNull();
  });

  it('maps tab cycling and numbered tabs', () => {
    expect(matchShortcut(key('Tab', { ctrlKey: true }))).toEqual({ type: 'next-tab' });
    expect(matchShortcut(key('Tab', { ctrlKey: true, shiftKey: true }))).toEqual({ type: 'previous-tab' });
    expect(matchShortcut(key('3', { ctrlKey: true }))).toEqual({ type: 'go-to-tab', index: 3 });
  });

  it('ignores Alt and Meta combinations and plain keys', () => {
    expect(matchShortcut(key('k', { ctrlKey: true, altKey: true }))).toBeNull();
    expect(matchShortcut(key('k', { ctrlKey: true, metaKey: true }))).toBeNull();
    expect(matchShortcut(key('k'))).toBeNull();
  });
});

describe('host list helpers', () => {
  it('groups hosts by name, puts ungrouped hosts last, and filters by any field', () => {
    const grouped = groupHosts(hosts, '');
    expect(grouped.groups.map((group) => group.name)).toEqual(['Home lab', 'Production']);
    expect(grouped.ungrouped.map((host) => host.name)).toEqual(['build-01']);

    const filtered = groupHosts(hosts, 'PRIMARY');
    expect(filtered.groups.map((group) => group.hosts.map((host) => host.name))).toEqual([['db-primary']]);
    expect(filtered.ungrouped).toEqual([]);

    expect(hostMatchesQuery(hosts[2] as HostView, 'storage')).toBe(true);
    expect(groupHosts(hosts, 'zzz')).toEqual({ groups: [], ungrouped: [] });
  });

  it('shows the port only when it is not the SSH default', () => {
    expect(hostAddress(hosts[0] as HostView)).toBe('deploy@10.0.4.11');
    expect(hostAddress(hosts[1] as HostView)).toBe('postgres@10.0.5.3:5432');
  });
});

describe('palette filter', () => {
  const items: PaletteItem[] = [
    ...hosts.map(
      (host): PaletteItem => ({ kind: 'host', id: host.id, hostId: host.id, title: host.name, subtitle: hostAddress(host) }),
    ),
    { kind: 'action', id: 'new-host', action: 'new-host', title: 'New host' },
    { kind: 'action', id: 'close-tab', action: 'close-tab', title: 'Close tab' },
    { kind: 'action', id: 'settings', action: 'settings', title: 'Settings' },
  ];
  const titles = (list: PaletteItem[]) => list.map((item) => item.title);

  it('returns every item in scope for an empty query, hosts first', () => {
    expect(titles(filterPaletteItems(items, ''))).toEqual([
      'api-01',
      'db-primary',
      'pi-nas',
      'build-01',
      'New host',
      'Close tab',
      'Settings',
    ]);
  });

  it('narrows to hosts with @ and to actions with >', () => {
    expect(titles(filterPaletteItems(items, '@'))).toEqual(['api-01', 'db-primary', 'pi-nas', 'build-01']);
    expect(titles(filterPaletteItems(items, '>'))).toEqual(['New host', 'Close tab', 'Settings']);
    expect(parseQuery('>  close ').scope).toBe('actions');
  });

  it('requires every term to match and ranks a title prefix first', () => {
    expect(titles(filterPaletteItems(items, 'new'))).toEqual(['New host']);
    expect(titles(filterPaletteItems(items, 'api 01'))).toEqual(['api-01']);
    expect(filterPaletteItems(items, 'api db')).toEqual([]);
    expect(titles(filterPaletteItems(items, 'db'))).toEqual(['db-primary']);
    expect(titles(filterPaletteItems(items, 'deploy'))).toEqual(['api-01', 'build-01']);
  });

  it('marks the matched runs of a title for highlighting', () => {
    expect(highlightSegments('db-primary', 'pri')).toEqual([
      { text: 'db-', match: false },
      { text: 'pri', match: true },
      { text: 'mary', match: false },
    ]);
    expect(highlightSegments('api-01', '')).toEqual([{ text: 'api-01', match: false }]);
  });
});

describe('host form', () => {
  const complete: HostForm = {
    ...emptyHostForm('lab'),
    hostname: '10.0.9.9',
    username: 'ops',
    password: 'throwaway-test-value',
  };

  it('reports each empty required field with its message id', () => {
    const errors = validateHostForm(emptyHostForm());
    expect(errors).toEqual({
      name: 'error-name-required',
      hostname: 'error-address-required',
      username: 'error-username-required',
      password: 'error-password-required',
    });
  });

  it('accepts a complete form and builds the password HostInput', () => {
    expect(validateHostForm(complete)).toEqual({});
    expect(toHostInput({ ...complete, group: '  Lab  ', tags: ['x'] })).toEqual({
      name: 'lab',
      group: 'Lab',
      hostname: '10.0.9.9',
      port: 22,
      username: 'ops',
      tags: ['x'],
      auth: { kind: 'password', password: 'throwaway-test-value' },
    });
  });

  it('checks the port range and the address format', () => {
    expect(validateHostForm({ ...complete, port: '0' }).port).toBe('error-port-range');
    expect(validateHostForm({ ...complete, port: '65536' }).port).toBe('error-port-range');
    expect(validateHostForm({ ...complete, port: '65535' }).port).toBeUndefined();
    expect(validateHostForm({ ...complete, hostname: 'bad host' }).hostname).toBe('error-address-required');
  });

  it('checks the key only when key authentication is chosen', () => {
    const keyForm: HostForm = { ...complete, auth: 'key', password: '', keyPem: 'nonsense' };
    expect(validateHostForm(keyForm)).toEqual({ keyPem: 'error-key-format' });
    expect(validateHostForm({ ...keyForm, keyPem: '' })).toEqual({ keyPem: 'error-key-required' });
    const withKey = { ...keyForm, keyPem: '-----BEGIN OPENSSH PRIVATE KEY-----\nx\n-----END OPENSSH PRIVATE KEY-----' };
    expect(toHostInput(withKey).auth).toEqual({ kind: 'key', keyPem: withKey.keyPem, passphrase: null });
  });

  it('ignores blank and repeated tags', () => {
    expect(addTag(['a'], '  ')).toEqual(['a']);
    expect(addTag(['a'], 'a')).toEqual(['a']);
    expect(addTag(['a'], ' b ')).toEqual(['a', 'b']);
  });

  it('is dirty once anything differs from the empty form', () => {
    expect(isFormDirty(emptyHostForm())).toBe(false);
    expect(isFormDirty({ ...emptyHostForm(), hostname: 'x' })).toBe(true);
    expect(isFormDirty({ ...emptyHostForm(), tags: ['t'] })).toBe(true);
  });
});

describe('session output buffer', () => {
  it('holds output until a terminal attaches, then replays it in order', () => {
    const io = new SessionIO();
    io.push('s1', new Uint8Array([1]));
    io.push('s1', new Uint8Array([2]));
    expect(io.bufferedBytes('s1')).toBe(2);
    const seen: number[] = [];
    io.attach('s1', (bytes) => seen.push(...bytes));
    io.push('s1', new Uint8Array([3]));
    expect(seen).toEqual([1, 2, 3]);
    expect(io.bufferedBytes('s1')).toBe(0);
  });

  it('stops delivering after the detach function runs', () => {
    const io = new SessionIO();
    const seen: number[] = [];
    const detach = io.attach('s1', (bytes) => seen.push(...bytes));
    detach();
    io.push('s1', new Uint8Array([9]));
    expect(seen).toEqual([]);
    expect(io.bufferedBytes('s1')).toBe(1);
  });

  it('drops the oldest chunks past the cap', () => {
    const io = new SessionIO();
    const chunk = new Uint8Array(512 * 1024);
    io.push('s1', chunk);
    io.push('s1', chunk);
    io.push('s1', chunk);
    expect(io.bufferedBytes('s1')).toBeLessThanOrEqual(1024 * 1024);
  });
});

describe('base64 and time helpers', () => {
  it('round-trips UTF-8 text through the contract encoding', () => {
    const text = 'ls -la ~/проект\r';
    expect(new TextDecoder().decode(decodeBase64(encodeTextBase64(text)))).toBe(text);
    expect(encodeBase64(new Uint8Array([104, 105]))).toBe('aGk=');
  });

  it('formats elapsed time as hh:mm:ss', () => {
    expect(formatElapsed(0)).toBe('00:00:00');
    expect(formatElapsed(3_723_000)).toBe('01:02:03');
    expect(formatElapsed(-5)).toBe('00:00:00');
  });
});

describe('failure copy', () => {
  it('names the host and the next step, and never shows a code', async () => {
    const i18n = await loadLocalizer(['en-US']);
    const text = failureText(i18n.t, 'auth-failed', 'api-01');
    expect(text).toBe('The server rejected the saved credentials for api-01. Check them, then retry.');
    expect(failureText(i18n.t, 'something-new', '')).toBe('Betterm could not complete this action. Try again.');
  });
});
