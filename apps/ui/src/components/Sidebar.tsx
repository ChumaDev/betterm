// The sidebar (docs/DESIGN.md sections 3 and 5.1): brand, host search, hosts grouped by group, and the entries for
// Keychain, Known hosts and Settings. The three entries are Planned (M1), so they show a planned screen, not an error.
import { useState, type KeyboardEvent } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { groupHosts, hostAddress } from '../state/hosts';
import { Icon, IconButton, StatusDot, cx, type DotStatus } from './primitives';

export type MainView = 'sessions' | 'keychain' | 'known-hosts' | 'settings';

interface SidebarProps {
  hosts: HostView[];
  /** The host of the active tab, if any. */
  activeHostId: string | null;
  /** Each host's status, derived from its tabs. Hosts with no tab are offline. */
  hostStatus: (hostId: string) => DotStatus;
  query: string;
  onQueryChange: (query: string) => void;
  view: MainView;
  onSelectView: (view: MainView) => void;
  onConnect: (host: HostView) => void;
  onNewHost: () => void;
  onRemove: (host: HostView) => void;
  onOpenPalette: () => void;
}

const HOST_STATUS_KEY: Record<DotStatus, 'host-status-connected' | 'host-status-blocked' | 'host-status-offline'> = {
  connected: 'host-status-connected',
  blocked: 'host-status-blocked',
  connecting: 'host-status-offline',
  closed: 'host-status-offline',
  error: 'host-status-offline',
  offline: 'host-status-offline',
  activity: 'host-status-offline',
};

export function Sidebar(props: SidebarProps) {
  const { t } = useI18n();
  const {
    hosts,
    activeHostId,
    hostStatus,
    query,
    onQueryChange,
    view,
    onSelectView,
    onConnect,
    onNewHost,
    onRemove,
    onOpenPalette,
  } = props;
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const grouped = groupHosts(hosts, query);
  const searching = query.trim() !== '';
  const noHosts = hosts.length === 0;
  const noMatches = !noHosts && grouped.groups.length === 0 && grouped.ungrouped.length === 0;

  function toggleGroup(name: string) {
    setCollapsed((current) => {
      const next = new Set(current);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  }

  function handleSearchKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Escape' && query !== '') {
      event.preventDefault();
      event.stopPropagation();
      onQueryChange('');
    }
  }

  const renderHost = (host: HostView) => {
    const status = hostStatus(host.id);
    return (
      <li key={host.id} className="host-row">
        <button
          type="button"
          className={cx('host', activeHostId === host.id && 'is-active')}
          onClick={() => onConnect(host)}
          title={`${host.name}, ${hostAddress(host)}`}
        >
          <StatusDot status={status} />
          <span className="host-text">
            <span className="host-name">{host.name}</span>
            <span className="host-addr mono">{hostAddress(host)}</span>
          </span>
          <span className="sr-only">{t(HOST_STATUS_KEY[status])}</span>
        </button>
        <IconButton
          icon="close"
          label={t('host-remove-label', { host: host.name })}
          className="host-remove"
          onClick={() => onRemove(host)}
        />
      </li>
    );
  };

  const navItem = (target: Exclude<MainView, 'sessions'>, icon: 'key' | 'known-hosts' | 'settings', label: string) => (
    <li>
      <button
        type="button"
        className={cx('nav-item', view === target && 'is-current')}
        aria-current={view === target ? 'page' : undefined}
        onClick={() => onSelectView(target)}
      >
        <Icon name={icon} />
        <span className="nav-label">{label}</span>
        <span className="tag">{t('tag-planned')}</span>
      </button>
    </li>
  );

  return (
    <aside className="sidebar" aria-label={t('sidebar-label')}>
      <div className="brand">
        <span className="wordmark">{t('app-name')}</span>
        <span className="spacer" />
        <IconButton icon="plus" label={t('action-new-host')} shortcut={t('shortcut-new-host')} onClick={onNewHost} />
      </div>

      <div className="search">
        <Icon name="search" className="search-icon" />
        <input
          type="search"
          aria-label={t('search-hosts-label')}
          placeholder={t('search-hosts-placeholder')}
          value={query}
          onChange={(event) => onQueryChange(event.target.value)}
          onKeyDown={handleSearchKey}
          autoComplete="off"
          spellCheck={false}
        />
        <button type="button" className="kbd-hint" onClick={onOpenPalette} aria-label={t('palette-label')} title={t('palette-label')}>
          <kbd>{t('shortcut-palette')}</kbd>
        </button>
      </div>

      <div className="side-scroll">
        <section aria-labelledby="hosts-heading">
          <div className="section-head">
            <h2 id="hosts-heading">{t('hosts-heading')}</h2>
            <span className="count">{hosts.length}</span>
          </div>

          {noHosts && (
            <div className="side-empty">
              <p>{t('hosts-empty-title')}</p>
              <button type="button" className="btn btn-primary btn-sm" onClick={onNewHost}>
                {t('action-new-host')}
              </button>
            </div>
          )}

          {noMatches && (
            <div className="side-empty">
              <p>{t('hosts-no-match', { query: query.trim() })}</p>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => onQueryChange('')}>
                {t('action-clear-search')}
              </button>
            </div>
          )}

          {grouped.groups.map((group) => {
            const open = searching || !collapsed.has(group.name);
            return (
              <div key={group.name} className="host-group">
                <button
                  type="button"
                  className="group-row"
                  aria-expanded={open}
                  onClick={() => toggleGroup(group.name)}
                >
                  <Icon name={open ? 'chevron-down' : 'chevron-right'} />
                  <span className="group-name">{group.name}</span>
                  <span className="count">{group.hosts.length}</span>
                </button>
                {open && <ul className="host-list">{group.hosts.map(renderHost)}</ul>}
              </div>
            );
          })}

          {grouped.ungrouped.length > 0 && (
            <div className="host-group">
              <div className="section-head section-head-sub">
                <h3>{t('hosts-group-ungrouped')}</h3>
                <span className="count">{grouped.ungrouped.length}</span>
              </div>
              <ul className="host-list">{grouped.ungrouped.map(renderHost)}</ul>
            </div>
          )}
        </section>

        <ul className="nav-list">
          {navItem('keychain', 'key', t('nav-keychain'))}
          {navItem('known-hosts', 'known-hosts', t('nav-known-hosts'))}
          {navItem('settings', 'settings', t('nav-settings'))}
        </ul>
      </div>
    </aside>
  );
}
