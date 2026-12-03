// One tab's terminal (docs/DESIGN.md sections 5.9 and 4): a toolbar, a state banner and the xterm surface. Each tab
// keeps its xterm instance while another tab is shown, so the scrollback survives a switch. The pane is hidden with
// the hidden attribute, and it refits when it shows again.
import { useEffect, useRef } from 'react';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { CURRENT_PLATFORM, shortcutLabel } from '../state/shortcuts';
import type { SessionIO } from '../state/sessionIO';
import type { Tab } from '../state/tabs';
import { readTerminalFont, readTerminalTheme } from './terminalTheme';
import { MenuButton, type MenuItem } from './Menu';
import { Icon, IconButton, cx } from './primitives';

interface TerminalPaneProps {
  tab: Tab;
  /** The address line for the toolbar, such as user at host. */
  address: string;
  active: boolean;
  /** True while a dialog or the command palette is open. The terminal then keeps out of its focus. */
  modalOpen: boolean;
  io: SessionIO;
  onInput: (sessionId: string, data: string) => void;
  /** Called after each fit, with the size the terminal now has. */
  onSize: (tabId: string, cols: number, rows: number) => void;
  onReconnect: (tabId: string) => void;
  /** Opens the Known hosts screen. The banner of a blocked tab offers it. */
  onReviewKnownHosts: () => void;
  /** Closes this tab. The tab menu offers it. */
  onClose: (tabId: string) => void;
  /** True while the SFTP side panel is open for this tab. */
  sftpOpen: boolean;
  /** False when the panel cannot open for this tab, such as a Quick connect tab with no saved host. */
  sftpAvailable: boolean;
  /** Opens or closes the SFTP side panel for this tab. */
  onToggleSftp: (tabId: string) => void;
}

export function TerminalPane({
  tab,
  address,
  active,
  modalOpen,
  io,
  onInput,
  onSize,
  onReconnect,
  onReviewKnownHosts,
  onClose,
  sftpOpen,
  sftpAvailable,
  onToggleSftp,
}: TerminalPaneProps) {
  const { t } = useI18n();
  const surface = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal | null>(null);
  const fit = useRef<FitAddon | null>(null);
  const inputOn = tab.status === 'connected' && tab.sessionId !== null;

  // The effects below read the latest values through this ref, so the xterm instance is created once per pane.
  const latest = useRef({ tabId: tab.id, sessionId: tab.sessionId, inputOn, onInput, onSize });
  useEffect(() => {
    latest.current = { tabId: tab.id, sessionId: tab.sessionId, inputOn, onInput, onSize };
  });

  useEffect(() => {
    const node = surface.current;
    if (!node) return;
    const xterm = new Terminal({
      cursorBlink: true,
      cursorStyle: 'block',
      ...readTerminalFont(),
      scrollback: 10000,
      theme: readTerminalTheme(),
    });
    const addon = new FitAddon();
    xterm.loadAddon(addon);
    xterm.open(node);
    terminal.current = xterm;
    fit.current = addon;

    const input = xterm.onData((data) => {
      const current = latest.current;
      if (current.sessionId !== null && current.inputOn) current.onInput(current.sessionId, data);
    });

    const measure = () => {
      const size = fit.current?.proposeDimensions();
      if (!size || !Number.isFinite(size.cols) || !Number.isFinite(size.rows)) return;
      if (size.cols < 2 || size.rows < 2) return;
      if (xterm.cols !== size.cols || xterm.rows !== size.rows) xterm.resize(size.cols, size.rows);
      latest.current.onSize(latest.current.tabId, xterm.cols, xterm.rows);
    };
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => measure());
    observer?.observe(node);
    measure();

    return () => {
      observer?.disconnect();
      input.dispose();
      xterm.dispose();
      terminal.current = null;
      fit.current = null;
    };
  }, []);

  // Output for the session goes to this terminal. A new session id (after a reconnect) replaces the old subscription.
  useEffect(() => {
    if (tab.sessionId === null) return;
    return io.attach(tab.sessionId, (bytes) => terminal.current?.write(bytes));
  }, [io, tab.sessionId]);

  // The terminal takes focus when its tab is shown, so typing goes to the session. Not while a dialog or the palette
  // is open: they hold focus, and a key typed there must not reach the session.
  useEffect(() => {
    if (active && inputOn && !modalOpen) terminal.current?.focus();
  }, [active, inputOn, modalOpen]);

  const failed = tab.status === 'error' || tab.status === 'closed';
  const blocked = tab.status === 'blocked';
  const plannedM2 = t('tag-planned-m2');
  const sftpShortcut = shortcutLabel({ type: 'sftp-toggle' }, CURRENT_PLATFORM);
  const sftpTitle = sftpAvailable
    ? sftpShortcut
      ? `${t('term-sftp-label')} (${sftpShortcut})`
      : t('term-sftp-label')
    : t('sftp-unavailable');

  // The address is data: it is shown here and copied on request, and it is never written to a log.
  const tabMenu: MenuItem[] = [
    { id: 'close-tab', label: t('action-close-tab'), onSelect: () => onClose(tab.id) },
    {
      id: 'copy-address',
      label: t('action-copy-address'),
      onSelect: () => {
        void navigator.clipboard?.writeText(address).catch(() => undefined);
      },
    },
  ];

  return (
    <section
      className="term-pane"
      aria-label={t('terminal-label', { host: tab.hostName })}
      hidden={!active}
      data-tab={tab.id}
    >
      <div className="term-toolbar">
        <div className="term-title">
          <span className="term-host" title={tab.hostName}>
            {tab.hostName}
          </span>
          {address !== tab.hostName && <span className="term-address mono">{address}</span>}
        </div>
        <span className="spacer" />
        {failed && (
          <button type="button" className="btn btn-ghost btn-sm" onClick={() => onReconnect(tab.id)}>
            <Icon name="reconnect" className="btn-icon" />
            {t('action-reconnect')}
          </button>
        )}
        <IconButton
          icon="search"
          label={t('term-search-label')}
          title={`${t('term-search-label')} (${plannedM2})`}
          className="term-btn"
          disabled
        />
        <IconButton
          icon="sftp"
          label={t('term-sftp-label')}
          title={sftpTitle}
          className={cx('term-btn', sftpOpen && 'is-active')}
          aria-pressed={sftpOpen}
          disabled={!sftpAvailable}
          onClick={() => onToggleSftp(tab.id)}
        />
        <MenuButton
          icon="more"
          label={t('term-more-label')}
          menuLabel={t('term-more-label')}
          items={tabMenu}
          className="icon-btn term-btn"
        />
      </div>

      {tab.status === 'connecting' && (
        <div className="term-banner" role="status">
          {t('terminal-banner-connecting', { host: tab.hostName })}
        </div>
      )}
      {tab.status === 'closed' && (
        <div className="term-banner" role="status">
          <Icon name="x-circle" className="banner-icon" />
          <span>{t('terminal-banner-closed')}</span>
        </div>
      )}
      {(tab.status === 'error' || blocked) && (
        <div className="term-banner banner-danger" role="alert">
          <Icon name="alert" className="banner-icon" />
          <span>{failureText(t, blocked ? 'host-key-changed' : (tab.errorCode ?? 'ui-unknown'), tab.hostName)}</span>
          {blocked && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={onReviewKnownHosts}>
              {t('host-key-changed-review')}
            </button>
          )}
          {tab.status === 'error' && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => onReconnect(tab.id)}>
              {t('action-retry')}
            </button>
          )}
        </div>
      )}

      <div ref={surface} className={cx('terminal', !inputOn && 'is-input-off')} />
    </section>
  );
}
