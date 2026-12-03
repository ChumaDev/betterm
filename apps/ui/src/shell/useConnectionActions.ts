// The connection actions of the shell: opening a saved host or a Quick connect target in a new tab, reconnecting a tab,
// trusting a host key, and the Quick connect dialog. A connection that completes after its tab closed, or after a lock
// started, is closed again at once.
import { toCoreError } from '../api/errors';
import type { HostView } from '../api/types';
import { failureText } from '../i18n/failure';
import { formatQuickTarget, type QuickTarget } from '../state/quickConnect';
import type { ShellState } from './types';
import type { TabActions } from './useTabActions';

/** The size a terminal starts with, before it has measured itself. */
const DEFAULT_SIZE = { cols: 80, rows: 24 };

export interface ConnectionActions {
  openHost: (host: HostView) => void;
  openQuickConnect: () => void;
  quickConnect: (target: QuickTarget, password: string, replaceTabId: string | null) => Promise<void>;
  reconnectTab: (tabId: string) => void;
  trustAndConnect: (prompt: { tabId: string; host: HostView }) => void;
  reviewKnownHosts: () => void;
}

export function useConnectionActions(shell: ShellState, tabs: TabActions): ConnectionActions {
  const { api, t, hostById, tabsRef, dispatch, sizes, lockingRef, temporaryHosts, setDialog, setView, setNotice } = shell;
  const { newTabId, closeTab, discardTemporaryHost } = tabs;

  /** Connects one tab. A host-key prompt keeps the tab connecting until the user trusts the key or closes the tab. */
  async function startConnection(tabId: string, host: HostView, trust: boolean) {
    dispatch({ type: 'connecting', tabId });
    const size = sizes.current.get(tabId) ?? DEFAULT_SIZE;
    try {
      const sessionId = await api.connect(host.id, trust, size.cols, size.rows);
      if (lockingRef.current || !tabsRef.current.tabs.some((tab) => tab.id === tabId)) {
        // The tab closed, or the vault is locking, while the connection was opening. The new session has no owner
        // and closes at once.
        void api.sessionClose(sessionId).catch(() => undefined);
        return;
      }
      dispatch({ type: 'bind', tabId, sessionId, at: Date.now() });
      discardTemporaryHost(tabId);
      const measured = sizes.current.get(tabId);
      if (measured && (measured.cols !== size.cols || measured.rows !== size.rows)) {
        void api.sessionResize(sessionId, measured.cols, measured.rows).catch(() => undefined);
      }
    } catch (thrown) {
      const error = toCoreError(thrown);
      if (error.code === 'host-key-unknown') {
        // The temporary host stays until the user trusts the key, because the retry reads it again.
        setDialog({ kind: 'host-key-unknown', tabId, host, fingerprint: error.detail });
        return;
      }
      if (error.code === 'host-key-changed') {
        setDialog({ kind: 'host-key-changed', tabId, host, fingerprint: error.detail });
      }
      discardTemporaryHost(tabId);
      dispatch({ type: 'fail', tabId, code: error.code });
    }
  }

  function openHost(host: HostView) {
    const tabId = newTabId();
    dispatch({ type: 'open', id: tabId, hostId: host.id, hostName: host.name });
    setView('sessions');
    void startConnection(tabId, host, false);
  }

  function openQuickConnect() {
    setDialog({ kind: 'quick-connect', initial: '', replaceTabId: null });
  }

  /**
   * Quick connect. It stages a temporary target with the address and the password in memory, opens a tab for it and
   * connects. The core forgets the target once the connection opens, fails, or the vault locks, and the tab discards it
   * too (see startConnection), so Quick connect does not save the host.
   */
  async function quickConnect(target: QuickTarget, password: string, replaceTabId: string | null) {
    setDialog(null);
    if (replaceTabId !== null) closeTab(replaceTabId);
    const name = formatQuickTarget(target);
    let host: HostView;
    try {
      host = await api.stageQuickConnect({
        name,
        group: null,
        hostname: target.hostname,
        port: target.port,
        username: target.username,
        tags: [],
        auth: { kind: 'password', password },
      });
    } catch (thrown) {
      setNotice(failureText(t, toCoreError(thrown).code, name));
      return;
    }
    const tabId = newTabId();
    temporaryHosts.current.set(tabId, host.id);
    dispatch({ type: 'open', id: tabId, hostId: host.id, hostName: name, temporary: true });
    setView('sessions');
    void startConnection(tabId, host, false);
  }

  function reconnectTab(tabId: string) {
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    if (!tab) return;
    // A live tab keeps its session. Connecting again would leave the current session open with no tab to show it.
    if (tab.status === 'connected' || tab.status === 'connecting') return;
    if (tab.temporary) {
      // The Quick connect host is gone once its connection opened, so reconnecting asks for the address again.
      setView('sessions');
      setDialog({ kind: 'quick-connect', initial: tab.hostName, replaceTabId: tab.id });
      return;
    }
    const host = hostById(tab.hostId);
    if (!host) {
      dispatch({ type: 'fail', tabId, code: 'not-found' });
      return;
    }
    setView('sessions');
    void startConnection(tabId, host, false);
  }

  function trustAndConnect(prompt: { tabId: string; host: HostView }) {
    setDialog(null);
    void startConnection(prompt.tabId, prompt.host, true);
  }

  function reviewKnownHosts() {
    setDialog(null);
    setView('known-hosts');
  }

  return { openHost, openQuickConnect, quickConnect, reconnectTab, trustAndConnect, reviewKnownHosts };
}
