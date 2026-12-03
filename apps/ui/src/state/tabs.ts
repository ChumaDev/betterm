// The session tabs as a pure reducer (docs/DESIGN.md sections 3 and 5.9). No React here, so the rules are tested
// directly. A tab is bound to a session id once connect resolves. A session event can arrive before that binding,
// so events for an unknown session id wait in `orphans` and apply when the tab binds.
import type { SessionState } from '../api/types';

export type TabStatus = 'connecting' | 'connected' | 'closed' | 'error' | 'blocked';

export interface Tab {
  id: string;
  hostId: string;
  hostName: string;
  sessionId: string | null;
  status: TabStatus;
  /** The error code of the last failure, or null. */
  errorCode: string | null;
  /** When the session reached connected, in epoch milliseconds. Null before that. */
  connectedAt: number | null;
  /** True when output arrived while the tab was not focused. The dot clears on focus. */
  activity: boolean;
  /** The terminal size the pane reported, in columns and rows. Null before the first fit. */
  size: TermSize | null;
  /**
   * True for a Quick connect tab. Its target is staged in memory only: the core forgets it once the connection opens or
   * fails, so the tab keeps its address for a reconnect but no host is kept.
   */
  temporary?: boolean;
}

export interface TermSize {
  cols: number;
  rows: number;
}

export interface TabsState {
  tabs: Tab[];
  activeId: string | null;
  orphans: Record<string, { state: SessionState; code: string | null; at: number }>;
}

export const initialTabsState: TabsState = { tabs: [], activeId: null, orphans: {} };

export type TabsAction =
  | { type: 'open'; id: string; hostId: string; hostName: string; temporary?: boolean }
  | { type: 'size'; tabId: string; cols: number; rows: number }
  | { type: 'connecting'; tabId: string }
  | { type: 'bind'; tabId: string; sessionId: string; at: number }
  | { type: 'fail'; tabId: string; code: string }
  | { type: 'sessionState'; sessionId: string; state: SessionState; code: string | null; at: number }
  | { type: 'activity'; sessionId: string }
  | { type: 'activate'; tabId: string }
  | { type: 'close'; tabId: string };

/** The status a session state maps to. A changed host key is shown as blocked, not as a plain error. */
function statusFor(state: SessionState, code: string | null): TabStatus {
  switch (state) {
    case 'connecting':
      return 'connecting';
    case 'connected':
      return 'connected';
    case 'closed':
      return 'closed';
    case 'error':
      return code === 'host-key-changed' ? 'blocked' : 'error';
  }
}

function updateTab(state: TabsState, tabId: string, change: (tab: Tab) => Tab): TabsState {
  return { ...state, tabs: state.tabs.map((tab) => (tab.id === tabId ? change(tab) : tab)) };
}

function applySessionState(tab: Tab, state: SessionState, code: string | null, at: number): Tab {
  const status = statusFor(state, code);
  return {
    ...tab,
    status,
    errorCode: state === 'error' || state === 'closed' ? code : null,
    // The session clock runs only while the session is connected. A closed or failed session shows no elapsed time.
    connectedAt: status === 'connected' ? (tab.connectedAt ?? at) : null,
  };
}

/** The tab to focus after `tabId` closes: its right neighbour, else its left one. */
function neighbourAfterClose(tabs: Tab[], tabId: string): string | null {
  const index = tabs.findIndex((tab) => tab.id === tabId);
  if (index === -1) return null;
  const remaining = tabs.filter((tab) => tab.id !== tabId);
  if (remaining.length === 0) return null;
  return (remaining[index] ?? remaining[index - 1] ?? remaining[0]).id;
}

export function tabsReducer(state: TabsState, action: TabsAction): TabsState {
  switch (action.type) {
    case 'open': {
      const tab: Tab = {
        id: action.id,
        hostId: action.hostId,
        hostName: action.hostName,
        sessionId: null,
        status: 'connecting',
        errorCode: null,
        connectedAt: null,
        activity: false,
        size: null,
        temporary: action.temporary,
      };
      return { ...state, tabs: [...state.tabs, tab], activeId: action.id };
    }

    case 'connecting':
      return updateTab(state, action.tabId, (tab) => ({
        ...tab,
        status: 'connecting',
        sessionId: null,
        errorCode: null,
        connectedAt: null,
        activity: false,
      }));

    case 'bind': {
      const orphan = state.orphans[action.sessionId];
      const bound = updateTab(state, action.tabId, (tab) => {
        const next = { ...tab, sessionId: action.sessionId };
        return orphan ? applySessionState(next, orphan.state, orphan.code, orphan.at) : next;
      });
      if (!orphan) return bound;
      const orphans = { ...state.orphans };
      delete orphans[action.sessionId];
      return { ...bound, orphans };
    }

    case 'fail':
      return updateTab(state, action.tabId, (tab) => ({
        ...tab,
        sessionId: null,
        status: action.code === 'host-key-changed' ? 'blocked' : 'error',
        errorCode: action.code,
        connectedAt: null,
      }));

    case 'sessionState': {
      const owner = state.tabs.find((tab) => tab.sessionId === action.sessionId);
      if (!owner) {
        return {
          ...state,
          orphans: {
            ...state.orphans,
            [action.sessionId]: { state: action.state, code: action.code, at: action.at },
          },
        };
      }
      return updateTab(state, owner.id, (tab) => applySessionState(tab, action.state, action.code, action.at));
    }

    case 'size':
      return updateTab(state, action.tabId, (tab) => {
        const unchanged = tab.size !== null && tab.size.cols === action.cols && tab.size.rows === action.rows;
        return unchanged ? tab : { ...tab, size: { cols: action.cols, rows: action.rows } };
      });

    case 'activity': {
      const owner = state.tabs.find((tab) => tab.sessionId === action.sessionId);
      if (!owner || owner.id === state.activeId || owner.activity) return state;
      return updateTab(state, owner.id, (tab) => ({ ...tab, activity: true }));
    }

    case 'activate': {
      if (!state.tabs.some((tab) => tab.id === action.tabId)) return state;
      return {
        ...updateTab(state, action.tabId, (tab) => ({ ...tab, activity: false })),
        activeId: action.tabId,
      };
    }

    case 'close': {
      const next = neighbourAfterClose(state.tabs, action.tabId);
      const tabs = state.tabs.filter((tab) => tab.id !== action.tabId);
      const activeId = state.activeId === action.tabId ? next : state.activeId;
      return { ...state, tabs, activeId };
    }
  }
}

export function activeTab(state: TabsState): Tab | null {
  return state.tabs.find((tab) => tab.id === state.activeId) ?? null;
}

/** The tab after or before the active one, wrapping around. Used by Ctrl Tab and Ctrl Shift Tab. */
export function adjacentTabId(state: TabsState, step: 1 | -1): string | null {
  if (state.tabs.length === 0) return null;
  const index = state.tabs.findIndex((tab) => tab.id === state.activeId);
  const from = index === -1 ? 0 : index;
  const next = (from + step + state.tabs.length) % state.tabs.length;
  return state.tabs[next]?.id ?? null;
}
