// The app shell. It owns the session tabs, the host list, the dialogs and the palette, and it wires the backend
// events into the tab reducer. Each piece of UI lives in src/components. The backend is reached only through useApi().
import { useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { decodeBase64, encodeTextBase64 } from './api/base64';
import { useApi } from './api/ApiContext';
import { toCoreError } from './api/errors';
import type { HostView, SessionEvent } from './api/types';
import { AddHostDialog } from './components/AddHostDialog';
import { CommandPalette } from './components/CommandPalette';
import { ConfirmDialog } from './components/ConfirmDialog';
import { HostKeyDialog } from './components/HostKeyDialog';
import { EmptySession, PlannedScreen } from './components/Panels';
import { Sidebar, type MainView } from './components/Sidebar';
import { StatusBar } from './components/StatusBar';
import { TabBar } from './components/TabBar';
import { TerminalPane } from './components/TerminalPane';
import { Icon, cx, type DotStatus } from './components/primitives';
import { failureText } from './i18n/failure';
import { useI18n } from './i18n/loader';
import { hostAddress } from './state/hosts';
import { matchShortcut, type ShortcutAction } from './state/shortcuts';
import { SessionIO } from './state/sessionIO';
import type { PaletteItem } from './state/palette';
import { activeTab, adjacentTabId, initialTabsState, tabsReducer } from './state/tabs';

/** The size a terminal starts with, before it has measured itself. */
const DEFAULT_SIZE = { cols: 80, rows: 24 };

type DialogState =
  | { kind: 'add-host'; presetName: string }
  | { kind: 'host-key-unknown'; tabId: string; host: HostView; fingerprint: string | null }
  | { kind: 'host-key-changed'; tabId: string; host: HostView; fingerprint: string | null }
  | { kind: 'remove-host'; host: HostView };

export function App() {
  const api = useApi();
  const { t } = useI18n();
  const [hosts, setHosts] = useState<HostView[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [tabs, dispatch] = useReducer(tabsReducer, initialTabsState);
  const [view, setView] = useState<MainView>('sessions');
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [sidebarHidden, setSidebarHidden] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const io = useMemo(() => new SessionIO(), []);
  const sizes = useRef(new Map<string, { cols: number; rows: number }>());
  const tabCounter = useRef(0);
  // Handlers read the newest state through this ref, so event callbacks never act on a stale tab list.
  const tabsRef = useRef(tabs);
  useEffect(() => {
    tabsRef.current = tabs;
  });

  const current = activeTab(tabs);
  const modalOpen = dialog !== null || paletteOpen;

  // Hosts load once. The list then changes only through add and remove, which this component performs itself.
  useEffect(() => {
    let active = true;
    api
      .listHosts()
      .then((list) => {
        if (active) setHosts(list);
      })
      .catch((thrown: unknown) => {
        if (active) setLoadError(toCoreError(thrown).code);
      });
    return () => {
      active = false;
    };
  }, [api]);

  // Session events arrive for every session. Output goes to its terminal buffer, and state changes go to the reducer.
  useEffect(
    () =>
      api.onSessionEvent((event: SessionEvent) => {
        if (event.kind === 'output') {
          io.push(event.sessionId, decodeBase64(event.dataB64));
          dispatch({ type: 'activity', sessionId: event.sessionId });
        } else {
          dispatch({ type: 'sessionState', sessionId: event.sessionId, state: event.state, code: event.code, at: Date.now() });
        }
      }),
    [api, io],
  );

  function newTabId(): string {
    tabCounter.current += 1;
    return `tab-${tabCounter.current}`;
  }

  function hostById(hostId: string): HostView | undefined {
    return hosts.find((host) => host.id === hostId);
  }

  /** Connects one tab. A host-key prompt keeps the tab connecting until the user trusts the key or closes the tab. */
  async function startConnection(tabId: string, host: HostView, trust: boolean) {
    dispatch({ type: 'connecting', tabId });
    const size = sizes.current.get(tabId) ?? DEFAULT_SIZE;
    try {
      const sessionId = await api.connect(host.id, trust, size.cols, size.rows);
      if (!tabsRef.current.tabs.some((tab) => tab.id === tabId)) {
        // The tab closed while the connection was opening, so the new session has no owner and closes at once.
        void api.sessionClose(sessionId).catch(() => undefined);
        return;
      }
      dispatch({ type: 'bind', tabId, sessionId, at: Date.now() });
      const measured = sizes.current.get(tabId);
      if (measured && (measured.cols !== size.cols || measured.rows !== size.rows)) {
        void api.sessionResize(sessionId, measured.cols, measured.rows).catch(() => undefined);
      }
    } catch (thrown) {
      const error = toCoreError(thrown);
      if (error.code === 'host-key-unknown') {
        setDialog({ kind: 'host-key-unknown', tabId, host, fingerprint: error.detail });
        return;
      }
      if (error.code === 'host-key-changed') {
        setDialog({ kind: 'host-key-changed', tabId, host, fingerprint: error.detail });
      }
      dispatch({ type: 'fail', tabId, code: error.code });
    }
  }

  function openHost(host: HostView) {
    const tabId = newTabId();
    dispatch({ type: 'open', id: tabId, hostId: host.id, hostName: host.name });
    setView('sessions');
    void startConnection(tabId, host, false);
  }

  function closeTab(tabId: string) {
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    if (tab?.sessionId && tab.status !== 'closed') {
      void api.sessionClose(tab.sessionId).catch(() => undefined);
    }
    sizes.current.delete(tabId);
    dispatch({ type: 'close', tabId });
  }

  function reconnectTab(tabId: string) {
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    if (!tab) return;
    const host = hostById(tab.hostId);
    if (!host) {
      dispatch({ type: 'fail', tabId, code: 'not-found' });
      return;
    }
    setView('sessions');
    void startConnection(tabId, host, false);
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
    const tab = tabsRef.current.tabs.find((item) => item.id === tabId);
    if (tab?.sessionId) {
      void api.sessionResize(tab.sessionId, cols, rows).catch(() => undefined);
    }
  }

  function trustAndConnect(prompt: { tabId: string; host: HostView }) {
    setDialog(null);
    void startConnection(prompt.tabId, prompt.host, true);
  }

  function hostCreated(host: HostView) {
    setHosts((existing) => [...existing, host]);
    setDialog(null);
  }

  async function removeHost(host: HostView) {
    setDialog(null);
    try {
      await api.removeHost(host.id);
      setHosts((existing) => existing.filter((item) => item.id !== host.id));
    } catch (thrown) {
      setNotice(failureText(t, toCoreError(thrown).code, host.name));
    }
  }

  function runShortcut(action: ShortcutAction) {
    const state = tabsRef.current;
    const active = activeTab(state);
    switch (action.type) {
      case 'palette':
      case 'new-tab':
        setPaletteOpen(true);
        break;
      case 'new-host':
        setDialog({ kind: 'add-host', presetName: '' });
        break;
      case 'close-tab':
        if (active) closeTab(active.id);
        break;
      case 'next-tab':
      case 'previous-tab': {
        const next = adjacentTabId(state, action.type === 'next-tab' ? 1 : -1);
        if (next) activateTab(next);
        break;
      }
      case 'go-to-tab': {
        const target = state.tabs[action.index - 1];
        if (target) activateTab(target.id);
        break;
      }
      case 'reconnect':
        if (active) reconnectTab(active.id);
        break;
      case 'toggle-sidebar':
        setSidebarHidden((hidden) => !hidden);
        break;
      case 'settings':
        setView('settings');
        break;
    }
  }

  // The listener is registered once, in the capture phase, so Ctrl K reaches the palette even while the terminal has
  // focus. It reads the handler through a ref, so it always runs the code of the latest render.
  const shortcutHandler = useRef(runShortcut);
  shortcutHandler.current = runShortcut;
  useEffect(() => {
    if (modalOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      const action = matchShortcut(event);
      if (action === null) return;
      event.preventDefault();
      event.stopPropagation();
      shortcutHandler.current(action);
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [modalOpen]);

  const paletteItems = useMemo<PaletteItem[]>(() => {
    const items: PaletteItem[] = hosts.map(
      (host): PaletteItem => ({
        kind: 'host',
        id: `host-${host.id}`,
        hostId: host.id,
        title: host.name,
        subtitle: hostAddress(host),
      }),
    );
    items.push({ kind: 'action', id: 'new-host', action: 'new-host', title: t('action-new-host') });
    if (current) {
      items.push({ kind: 'action', id: 'close-tab', action: 'close-tab', title: t('action-close-tab') });
      if (current.status === 'closed' || current.status === 'error') {
        items.push({ kind: 'action', id: 'reconnect', action: 'reconnect', title: t('action-reconnect') });
      }
    }
    items.push({ kind: 'action', id: 'settings', action: 'settings', title: t('nav-settings') });
    return items;
  }, [hosts, current, t]);

  function runPaletteItem(item: PaletteItem) {
    setPaletteOpen(false);
    if (item.kind === 'host') {
      const host = hostById(item.hostId);
      if (host) openHost(host);
      return;
    }
    switch (item.action) {
      case 'new-host':
        setDialog({ kind: 'add-host', presetName: item.presetName ?? '' });
        break;
      case 'close-tab':
        if (current) closeTab(current.id);
        break;
      case 'reconnect':
        if (current) reconnectTab(current.id);
        break;
      case 'settings':
        setView('settings');
        break;
    }
  }

  const hostStatus = (hostId: string): DotStatus => {
    const mine = tabs.tabs.filter((tab) => tab.hostId === hostId);
    if (mine.some((tab) => tab.status === 'connected')) return 'connected';
    if (mine.some((tab) => tab.status === 'blocked')) return 'blocked';
    return 'offline';
  };

  const groups = [...new Set(hosts.map((host) => host.group).filter((group): group is string => !!group))];
  const addressOf = (hostId: string, fallback: string) => {
    const host = hostById(hostId);
    return host ? hostAddress(host) : fallback;
  };

  return (
    <div className={cx('app', sidebarHidden && 'is-sidebar-hidden')}>
      {!sidebarHidden && (
        <Sidebar
          hosts={hosts}
          activeHostId={current?.hostId ?? null}
          hostStatus={hostStatus}
          query={query}
          onQueryChange={setQuery}
          view={view}
          onSelectView={setView}
          onConnect={openHost}
          onNewHost={() => setDialog({ kind: 'add-host', presetName: '' })}
          onRemove={(host) => setDialog({ kind: 'remove-host', host })}
          onOpenPalette={() => setPaletteOpen(true)}
        />
      )}

      <div className="workspace">
        <TabBar
          tabs={tabs.tabs}
          activeId={tabs.activeId}
          onActivate={activateTab}
          onClose={closeTab}
          onNewTab={() => setPaletteOpen(true)}
        />

        <main className="main" id="main">
          {notice !== null && (
            <div className="banner banner-danger notice" role="alert">
              <Icon name="alert" className="banner-icon" />
              <p>{notice}</p>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => setNotice(null)}>
                {t('action-close')}
              </button>
            </div>
          )}
          {loadError !== null && (
            <div className="banner banner-danger notice" role="alert">
              <Icon name="alert" className="banner-icon" />
              <p>{failureText(t, loadError, '')}</p>
            </div>
          )}

          {view !== 'sessions' && <PlannedScreen view={view} />}
          {view === 'sessions' && tabs.tabs.length === 0 && <EmptySession onNewTab={() => setPaletteOpen(true)} />}

          <div id="terminal-stack" className="terminal-stack" hidden={view !== 'sessions' || tabs.tabs.length === 0}>
            {tabs.tabs.map((tab) => (
              <TerminalPane
                key={tab.id}
                tab={tab}
                address={addressOf(tab.hostId, tab.hostName)}
                active={view === 'sessions' && tab.id === tabs.activeId}
                io={io}
                onInput={sendInput}
                onSize={reportSize}
                onReconnect={reconnectTab}
              />
            ))}
          </div>
        </main>

        <StatusBar tab={current} />
      </div>

      {dialog?.kind === 'add-host' && (
        <AddHostDialog
          presetName={dialog.presetName}
          groups={groups}
          onCreated={hostCreated}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'host-key-unknown' && (
        <HostKeyDialog
          mode="unknown"
          host={dialog.host.name}
          address={`${dialog.host.hostname}:${dialog.host.port}`}
          fingerprint={dialog.fingerprint}
          onTrust={() => trustAndConnect(dialog)}
          onClose={() => {
            setDialog(null);
            closeTab(dialog.tabId);
          }}
        />
      )}
      {dialog?.kind === 'host-key-changed' && (
        <HostKeyDialog
          mode="changed"
          host={dialog.host.name}
          address={`${dialog.host.hostname}:${dialog.host.port}`}
          fingerprint={dialog.fingerprint}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'remove-host' && (
        <ConfirmDialog
          id="remove-host"
          title={t('remove-host-title', { host: dialog.host.name })}
          body={t('remove-host-body')}
          cancelLabel={t('action-cancel')}
          confirmLabel={t('action-remove-host')}
          onCancel={() => setDialog(null)}
          onConfirm={() => void removeHost(dialog.host)}
        />
      )}

      {paletteOpen && (
        <CommandPalette items={paletteItems} onRun={(item) => runPaletteItem(item)} onClose={() => setPaletteOpen(false)} />
      )}
    </div>
  );
}
