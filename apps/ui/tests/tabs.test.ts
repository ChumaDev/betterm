import { describe, expect, it } from 'vitest';
import { initialTabsState, tabsReducer, type TabsState } from '../src/state/tabs';

function openTab(state: TabsState, id: string, hostName = 'api-01', temporary?: boolean): TabsState {
  return tabsReducer(state, { type: 'open', id, hostId: `host-${id}`, hostName, temporary });
}

describe('tabs reducer: new tab', () => {
  it('appends the new tab after the existing ones and makes it active', () => {
    let state = openTab(initialTabsState, 't1');
    state = openTab(state, 't2', 'pi-nas');
    expect(state.tabs.map((tab) => tab.id)).toEqual(['t1', 't2']);
    expect(state.activeId).toBe('t2');
    expect(state.tabs[1]).toMatchObject({ hostName: 'pi-nas', status: 'connecting', sessionId: null, size: null });
  });

  it('marks a Quick connect tab as temporary and leaves an ordinary tab unmarked', () => {
    let state = openTab(initialTabsState, 't1', 'deploy@10.0.4.11', true);
    state = openTab(state, 't2', 'api-01');
    expect(state.tabs[0]?.temporary).toBe(true);
    expect(state.tabs[1]?.temporary).toBeUndefined();
  });
});

describe('tabs reducer: close tab', () => {
  it('removes only the closed tab and keeps the active tab when another one closes', () => {
    let state = openTab(initialTabsState, 't1');
    state = openTab(state, 't2');
    state = openTab(state, 't3');
    state = tabsReducer(state, { type: 'activate', tabId: 't1' });
    state = tabsReducer(state, { type: 'close', tabId: 't3' });
    expect(state.tabs.map((tab) => tab.id)).toEqual(['t1', 't2']);
    expect(state.activeId).toBe('t1');
  });

  it('leaves no active tab when the last tab closes', () => {
    let state = openTab(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'close', tabId: 't1' });
    expect(state.tabs).toEqual([]);
    expect(state.activeId).toBeNull();
  });

  it('ignores a close for a tab that is not open', () => {
    const state = openTab(initialTabsState, 't1');
    expect(tabsReducer(state, { type: 'close', tabId: 'missing' })).toEqual({ ...state, tabs: state.tabs });
  });
});

describe('tabs reducer: terminal size', () => {
  it('records the size a pane reports and ignores a repeat of the same size', () => {
    let state = openTab(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'size', tabId: 't1', cols: 100, rows: 30 });
    expect(state.tabs[0]?.size).toEqual({ cols: 100, rows: 30 });
    const same = tabsReducer(state, { type: 'size', tabId: 't1', cols: 100, rows: 30 });
    expect(same.tabs[0]).toBe(state.tabs[0]);
  });

  it('ignores a size for a tab that is not open', () => {
    const state = openTab(initialTabsState, 't1');
    expect(tabsReducer(state, { type: 'size', tabId: 'missing', cols: 80, rows: 24 })).toEqual(state);
  });
});

describe('tabs reducer: session clock', () => {
  function connectedTab(at: number): TabsState {
    let state = openTab(initialTabsState, 't1');
    state = tabsReducer(state, { type: 'bind', tabId: 't1', sessionId: 's1', at });
    return tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'connected', code: null, at });
  }

  it('starts the clock when the session connects and keeps it while the session stays connected', () => {
    const state = connectedTab(1000);
    expect(state.tabs[0]?.connectedAt).toBe(1000);
    const again = tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'connected', code: null, at: 5000 });
    expect(again.tabs[0]?.connectedAt).toBe(1000);
  });

  it('clears the clock when the session closes, so no elapsed time stays on a dead session', () => {
    const state = tabsReducer(connectedTab(1000), { type: 'sessionState', sessionId: 's1', state: 'closed', code: null, at: 9000 });
    expect(state.tabs[0]).toMatchObject({ status: 'closed', connectedAt: null });
  });

  it('clears the clock when the session fails', () => {
    const state = tabsReducer(connectedTab(1000), { type: 'sessionState', sessionId: 's1', state: 'error', code: 'unreachable', at: 9000 });
    expect(state.tabs[0]).toMatchObject({ status: 'error', connectedAt: null });
  });

  it('starts a new clock when a closed session connects again', () => {
    let state = tabsReducer(connectedTab(1000), { type: 'sessionState', sessionId: 's1', state: 'closed', code: null, at: 2000 });
    state = tabsReducer(state, { type: 'sessionState', sessionId: 's1', state: 'connected', code: null, at: 7000 });
    expect(state.tabs[0]?.connectedAt).toBe(7000);
  });
});
