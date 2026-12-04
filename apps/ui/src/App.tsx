// The app shell. It composes the shell state and its action hooks (src/shell) and renders the layout: the sidebar, the tab
// bar, the terminal panes, the SFTP panel, the status bar and the notice banners. The dialogs and the palette are in
// src/shell/AppDialogs. Each piece of UI lives in src/components. The backend is reached only through useApi().
import { useApi } from './api/ApiContext';
import { EmptySession, PlannedScreen } from './components/Panels';
import { SftpPanel } from './components/SftpPanel';
import { Sidebar } from './components/Sidebar';
import { StatusBar } from './components/StatusBar';
import { TabBar } from './components/TabBar';
import { TerminalPane } from './components/TerminalPane';
import { Icon, cx, type DotStatus } from './components/primitives';
import { failureText } from './i18n/failure';
import { useI18n } from './i18n/loader';
import { hostAddress } from './state/hosts';
import { AppDialogs } from './shell/AppDialogs';
import { useAppShortcuts } from './shell/useAppShortcuts';
import { useConnectionActions } from './shell/useConnectionActions';
import { useHostActions } from './shell/useHostActions';
import { useLockNow } from './shell/useLockNow';
import { usePalette } from './shell/usePalette';
import { useSessionEvents } from './shell/useSessionEvents';
import { useShellState } from './shell/useShellState';
import { useTabActions } from './shell/useTabActions';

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
  const shell = useShellState(api, t, onLock);
  const { hosts, tabs, current, view, setView, setDialog, setPaletteOpen, sidebarHidden, query, setQuery } = shell;
  const { notice, setNotice, loadError, sftpTabs, modalOpen, io, setPanelModal, setKnownModal, hostById } = shell;
  const { forkCount } = shell;

  useSessionEvents(shell);
  const tabActions = useTabActions(shell);
  const connections = useConnectionActions(shell, tabActions);
  const hostActions = useHostActions(shell);
  const lockNow = useLockNow(shell);
  useAppShortcuts(shell, { tabs: tabActions, reconnectTab: connections.reconnectTab, lockNow });
  const palette = usePalette(shell, { tabs: tabActions, connections });
  const { activateTab, closeTab, closeSftp, toggleSftp, sendInput, reportSize, sftpAvailable } = tabActions;
  const { openHost, openQuickConnect, reconnectTab, reviewKnownHosts } = connections;

  const hostStatus = (hostId: string): DotStatus => {
    const mine = tabs.tabs.filter((tab) => tab.hostId === hostId);
    if (mine.some((tab) => tab.status === 'connected')) return 'connected';
    if (mine.some((tab) => tab.status === 'blocked')) return 'blocked';
    return 'offline';
  };

  // The SFTP panel shows for the active tab only when that tab's panel is open and its host is saved.
  const panelHost =
    current !== null && sftpTabs.includes(current.id) && sftpAvailable(current) ? hostById(current.hostId) ?? null : null;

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
          onImport={() => void hostActions.importHosts()}
          onRemove={(host) => setDialog({ kind: 'remove-host', host })}
          onOpenPalette={() => setPaletteOpen(true)}
          onLock={onLock ? () => void lockNow() : undefined}
          forkCount={forkCount}
          onReviewForks={() => setDialog({ kind: 'fork-review' })}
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

      <AppDialogs shell={shell} tabs={tabActions} hostActions={hostActions} connections={connections} palette={palette} />
    </div>
  );
}
