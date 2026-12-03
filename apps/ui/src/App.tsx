// The app shell. It owns the session tabs, the host list, the dialogs, the palette and the keyboard map, and it wires the
// backend events into the tab reducer. Each piece of UI lives in src/components. The backend is reached only through
// useApi().
import { useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { decodeBase64, encodeTextBase64 } from './api/base64';
import { useApi } from './api/ApiContext';
import { toCoreError } from './api/errors';
import type { HostView, ImportResult, SessionEvent } from './api/types';
import { AddHostDialog } from './components/AddHostDialog';
import { CommandPalette } from './components/CommandPalette';
import { ConfirmDialog } from './components/ConfirmDialog';
import { HostKeyDialog } from './components/HostKeyDialog';
import { HostPickerDialog } from './components/HostPickerDialog';
import { ImportResultDialog } from './components/ImportResultDialog';
import { QuickConnectDialog } from './components/QuickConnectDialog';
import { SftpPanel } from './components/SftpPanel';
import { EmptySession, PlannedScreen } from './components/Panels';
import { Sidebar, type MainView } from './components/Sidebar';
import { StatusBar } from './components/StatusBar';
import { TabBar } from './components/TabBar';
import { TerminalPane } from './components/TerminalPane';
import { Icon, cx, type DotStatus } from './components/primitives';
import { failureText } from './i18n/failure';
import { useI18n } from './i18n/loader';
import { hostAddress } from './state/hosts';
import { formatQuickTarget, type QuickTarget } from './state/quickConnect';
import { CURRENT_PLATFORM, matchShortcut, type ShortcutAction } from './state/shortcuts';
import { SessionIO } from './state/sessionIO';
import { paletteActionItems, type PaletteItem } from './state/palette';
import { activeTab, adjacentTabId, initialTabsState, tabsReducer, type Tab } from './state/tabs';

/** The size a terminal starts with, before it has measured itself. */
const DEFAULT_SIZE = { cols: 80, rows: 24 };

type DialogState =
  | { kind: 'add-host'; presetName: string }
  | { kind: 'host-key-unknown'; tabId: string; host: HostView; fingerprint: string | null }
  | { kind: 'host-key-changed'; tabId: string; host: HostView; fingerprint: string | null }
  | { kind: 'remove-host'; host: HostView }
  | { kind: 'edit-host'; host: HostView }
  | { kind: 'import-result'; result: ImportResult }
  | { kind: 'host-picker' }
  /** `replaceTabId` names a tab that the connection replaces, such as a failed Quick connect tab being reconnected. */
  | { kind: 'quick-connect'; initial: string; replaceTabId: string | null };

interface AppProps {
  /**
   * Locks the vault. The gate supplies it, and it unmounts this shell once the vault is locked. Without it, the app has
   * no lock action, so the tests that render the shell alone keep their behaviour.
   */
  onLock?: () => Promise<void>;
}

export function App({ onLock }: AppProps = {}) {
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
  // The tabs whose SFTP side panel is open. Each tab keeps its own setting, and a closed tab drops its entry.
  const [sftpTabs, setSftpTabs] = useState<string[]>([]);
  // True while the SFTP panel shows its own dialog, so the app shortcuts wait like they do for the other dialogs.
  const [panelModal, setPanelModal] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const io = useMemo(() => new SessionIO(), []);
  const sizes = useRef(new Map<string, { cols: number; rows: number }>());
  const tabCounter = useRef(0);
  // Quick connect host records that the app has not removed yet, by tab id. Each one is removed once its connection
  // opens, when it fails, or when its tab closes.
  const temporaryHosts = useRef(new Map<string, string>());
  // Handlers read the newest state through this ref, so event callbacks never act on a stale tab list.
  const tabsRef = useRef(tabs);
  useEffect(() => {
    tabsRef.current = tabs;
  });
  // Set once a lock starts. A connection that completes after it is closed at once, because the lock clears the tabs.
  const lockingRef = useRef(false);

  const current = activeTab(tabs);
  const [knownModal, setKnownModal] = useState(false);
  const modalOpen = dialog !== null || paletteOpen || panelModal || knownModal;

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

  /** Removes the Quick connect host of a tab, if it still exists. The connection itself is not affected. */
  function discardTemporaryHost(tabId: string) {
    const hostId = temporaryHosts.current.get(tabId);
    if (hostId === undefined) return;
    temporaryHosts.current.delete(tabId);
    void api.removeHost(hostId).catch((thrown: unknown) => {
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    });
  }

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

  /**
   * Quick connect. It adds a temporary host with the address and no saved password, opens a tab for it and connects.
   * The host is removed once the connection opens (see startConnection), so Quick connect does not save the host.
   */
  async function quickConnect(target: QuickTarget, password: string, replaceTabId: string | null) {
    setDialog(null);
    if (replaceTabId !== null) closeTab(replaceTabId);
    const name = formatQuickTarget(target);
    let host: HostView;
    try {
      host = await api.addHost({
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

  function reviewKnownHosts() {
    setDialog(null);
    setView('known-hosts');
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

  function trustAndConnect(prompt: { tabId: string; host: HostView }) {
    setDialog(null);
    void startConnection(prompt.tabId, prompt.host, true);
  }

  /** Called with a new host or an edited one. An edit replaces the host in the list, and an add appends it. */
  function hostSaved(host: HostView) {
    setHosts((existing) =>
      existing.some((item) => item.id === host.id)
        ? existing.map((item) => (item.id === host.id ? host : item))
        : [...existing, host],
    );
    setDialog(null);
  }

  /**
   * Imports the hosts of the local OpenSSH config. The backend adds only the new ones, so the list gains the imported
   * hosts and nothing it had is replaced. The result dialog then says what happened.
   */
  async function importHosts() {
    try {
      const result = await api.importSshConfig(null);
      setHosts((existing) => [
        ...existing,
        ...result.imported.filter((host) => !existing.some((item) => item.id === host.id)),
      ]);
      setDialog({ kind: 'import-result', result });
    } catch (thrown) {
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    }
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

  function openQuickConnect() {
    setDialog({ kind: 'quick-connect', initial: '', replaceTabId: null });
  }

  /**
   * Locks the vault (docs/DESIGN.md section 5.3). The open sessions are closed first, because the lock clears the tabs
   * that own them, and a session with no tab could not be closed later. Then the gate locks the vault and unmounts this
   * shell. If the backend refuses the lock, the shell stays open and says why.
   */
  async function lockNow() {
    if (!onLock || lockingRef.current) return;
    lockingRef.current = true;
    const openSessions = tabsRef.current.tabs.flatMap((tab) =>
      tab.sessionId !== null && tab.status !== 'closed' ? [tab.sessionId] : [],
    );
    await Promise.all(openSessions.map((sessionId) => api.sessionClose(sessionId).catch(() => undefined)));
    try {
      await onLock();
    } catch (thrown) {
      lockingRef.current = false;
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    }
  }

  function runShortcut(action: ShortcutAction) {
    const state = tabsRef.current;
    const active = activeTab(state);
    switch (action.type) {
      case 'palette':
        setPaletteOpen(true);
        break;
      case 'new-tab':
        setDialog({ kind: 'host-picker' });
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
      case 'sftp-toggle':
        if (active) toggleSftp(active.id);
        break;
      case 'lock':
        void lockNow();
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
      const action = matchShortcut(event, CURRENT_PLATFORM);
      if (action === null) return;
      event.preventDefault();
      event.stopPropagation();
      shortcutHandler.current(action);
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [modalOpen]);

  // The active tab's saved host, which Edit host in the palette edits. Quick connect tabs have none.
  const editableHost = current !== null && sftpAvailable(current) ? hostById(current.hostId) ?? null : null;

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
    items.push(
      ...paletteActionItems({
        titles: {
          'new-host': t('action-new-host'),
          'new-tab': t('action-new-tab'),
          'quick-connect': t('action-quick-connect'),
          'edit-host': t('action-edit-host'),
          'close-tab': t('action-close-tab'),
          reconnect: t('action-reconnect'),
          settings: t('nav-settings'),
          'toggle-sidebar': t(sidebarHidden ? 'action-show-sidebar' : 'action-hide-sidebar'),
        },
        hasTab: current !== null,
        tabFailed: current !== null && (current.status === 'closed' || current.status === 'error'),
        hostEditable: editableHost !== null,
        platform: CURRENT_PLATFORM,
      }),
    );
    return items;
  }, [hosts, current, editableHost, sidebarHidden, t]);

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
      case 'new-tab':
        setDialog({ kind: 'host-picker' });
        break;
      case 'quick-connect':
        openQuickConnect();
        break;
      case 'edit-host':
        if (editableHost) setDialog({ kind: 'edit-host', host: editableHost });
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
      case 'toggle-sidebar':
        setSidebarHidden((hidden) => !hidden);
        break;
    }
  }

  const hostStatus = (hostId: string): DotStatus => {
    const mine = tabs.tabs.filter((tab) => tab.hostId === hostId);
    if (mine.some((tab) => tab.status === 'connected')) return 'connected';
    if (mine.some((tab) => tab.status === 'blocked')) return 'blocked';
    return 'offline';
  };

  // The SFTP panel shows for the active tab only when that tab's panel is open and its host is saved.
  const panelHost =
    current !== null && sftpTabs.includes(current.id) && sftpAvailable(current) ? hostById(current.hostId) ?? null : null;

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
          onQuickConnect={openQuickConnect}
          onNewHost={() => setDialog({ kind: 'add-host', presetName: '' })}
          onEdit={(host) => setDialog({ kind: 'edit-host', host })}
          onImport={() => void importHosts()}
          onRemove={(host) => setDialog({ kind: 'remove-host', host })}
          onOpenPalette={() => setPaletteOpen(true)}
          onLock={onLock ? () => void lockNow() : undefined}
        />
      )}

      <div className="workspace">
        <TabBar
          tabs={tabs.tabs}
          activeId={tabs.activeId}
          onActivate={activateTab}
          onClose={closeTab}
          onNewTab={() => setDialog({ kind: 'host-picker' })}
          onQuickConnect={openQuickConnect}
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

          {view !== 'sessions' && <PlannedScreen view={view} onModalChange={setKnownModal} />}
          {view === 'sessions' && tabs.tabs.length === 0 && (
            <EmptySession onNewTab={() => setDialog({ kind: 'host-picker' })} />
          )}

          <div className="main-body" hidden={view !== 'sessions' || tabs.tabs.length === 0}>
            <div id="terminal-stack" className="terminal-stack">
              {tabs.tabs.map((tab) => (
                <TerminalPane
                  key={tab.id}
                  tab={tab}
                  address={addressOf(tab.hostId, tab.hostName)}
                  active={view === 'sessions' && tab.id === tabs.activeId}
                  modalOpen={modalOpen}
                  io={io}
                  onInput={sendInput}
                  onSize={reportSize}
                  onReconnect={reconnectTab}
                  onReviewKnownHosts={reviewKnownHosts}
                  onClose={closeTab}
                  sftpOpen={sftpTabs.includes(tab.id)}
                  sftpAvailable={sftpAvailable(tab)}
                  onToggleSftp={toggleSftp}
                />
              ))}
            </div>
            {panelHost !== null && current !== null && (
              <SftpPanel
                key={current.id}
                host={panelHost}
                onClose={() => closeSftp(current.id)}
                onModalChange={setPanelModal}
                onReviewKnownHosts={reviewKnownHosts}
              />
            )}
          </div>
        </main>

        <StatusBar tab={current} />
      </div>

      {dialog?.kind === 'add-host' && (
        <AddHostDialog
          presetName={dialog.presetName}
          groups={groups}
          onCreated={hostSaved}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'edit-host' && (
        <AddHostDialog
          presetName=""
          groups={groups}
          editing={dialog.host}
          onCreated={hostSaved}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'import-result' && (
        <ImportResultDialog result={dialog.result} onClose={() => setDialog(null)} />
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
          onReview={reviewKnownHosts}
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
      {dialog?.kind === 'host-picker' && (
        <HostPickerDialog
          hosts={hosts}
          onPick={(host) => {
            setDialog(null);
            openHost(host);
          }}
          onNewHost={() => setDialog({ kind: 'add-host', presetName: '' })}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === 'quick-connect' && (
        <QuickConnectDialog
          initial={dialog.initial}
          onConnect={(target, password) => void quickConnect(target, password, dialog.replaceTabId)}
          onClose={() => setDialog(null)}
        />
      )}

      {paletteOpen && (
        <CommandPalette items={paletteItems} onRun={(item) => runPaletteItem(item)} onClose={() => setPaletteOpen(false)} />
      )}
    </div>
  );
}
