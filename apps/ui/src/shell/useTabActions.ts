// The tab actions of the shell: tab ids, closing a tab, switching tabs, the SFTP panel's open state, and the terminal
// input and size. A closing tab also removes its Quick connect host, if one is left.
import { encodeTextBase64 } from '../api/base64';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import type { Tab } from '../state/tabs';
import type { ShellState } from './types';

export interface TabActions {
  newTabId: () => string;
  discardTemporaryHost: (tabId: string) => void;
  closeTab: (tabId: string) => void;
  sftpAvailable: (tab: Tab) => boolean;
  toggleSftp: (tabId: string) => void;
  closeSftp: (tabId: string) => void;
  activateTab: (tabId: string) => void;
  sendInput: (sessionId: string, data: string) => void;
  reportSize: (tabId: string, cols: number, rows: number) => void;
}

export function useTabActions(shell: ShellState): TabActions {
  const { api, t, hosts, tabsRef, dispatch, sizes, tabCounter, temporaryHosts, setNotice, setView, setSftpTabs } = shell;

  function newTabId(): string {
    tabCounter.current += 1;
    return `tab-${tabCounter.current}`;
  }

  /** Removes the Quick connect host of a tab, if it still exists. The connection itself is not affected. */
  function discardTemporaryHost(tabId: string) {
    const hostId = temporaryHosts.current.get(tabId);
    if (hostId === undefined) return;
    temporaryHosts.current.delete(tabId);
    void api.discardQuickConnect(hostId).catch((thrown: unknown) => {
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    });
  }

  function closeTab(tabId: string) {
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    if (tab?.sessionId && tab.status !== 'closed') {
      void api.sessionClose(tab.sessionId).catch(() => undefined);
    }
    discardTemporaryHost(tabId);
    sizes.current.delete(tabId);
    setSftpTabs((open) => open.filter((id) => id !== tabId));
    dispatch({ type: 'close', tabId });
  }

  /** The SFTP panel works on a tab's saved host. A Quick connect tab has none, because its host is removed at once. */
  function sftpAvailable(tab: Tab): boolean {
    return !tab.temporary && hosts.some((host) => host.id === tab.hostId);
  }

  function toggleSftp(tabId: string) {
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    setSftpTabs((open) => {
      if (open.includes(tabId)) return open.filter((id) => id !== tabId);
      if (!tab || !sftpAvailable(tab)) return open;
      return [...open, tabId];
    });
  }

  function closeSftp(tabId: string) {
    setSftpTabs((open) => open.filter((id) => id !== tabId));
  }

  function activateTab(tabId: string) {
    dispatch({ type: 'activate', tabId });
    setView('sessions');
  }

  function sendInput(sessionId: string, data: string) {
    api.sessionWrite(sessionId, encodeTextBase64(data)).catch((thrown: unknown) => {
      // A closed session is already shown in its tab. Anything else is surfaced once.
      const code = toCoreError(thrown).code;
      if (code !== 'session-closed') setNotice(failureText(t, code, ''));
    });
  }

  function reportSize(tabId: string, cols: number, rows: number) {
    const known = sizes.current.get(tabId);
    if (known && known.cols === cols && known.rows === rows) return;
    sizes.current.set(tabId, { cols, rows });
    dispatch({ type: 'size', tabId, cols, rows });
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    if (tab?.sessionId) {
      void api.sessionResize(tab.sessionId, cols, rows).catch(() => undefined);
    }
  }

  return {
    newTabId,
    discardTemporaryHost,
    closeTab,
    sftpAvailable,
    toggleSftp,
    closeSftp,
    activateTab,
    sendInput,
    reportSize,
  };
}
