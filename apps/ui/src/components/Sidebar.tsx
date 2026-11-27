// The sidebar (docs/DESIGN.md sections 3 and 5.1): brand, the hosts area with the New host split button and the search
// field, a row of tag chips that filters the hosts, hosts grouped by group, and the entries for Keychain, Known hosts
// and Settings. The three entries are Planned (M1), so they show a planned screen, not an error. Each host has a menu of
// its actions, opened from its more button or with a right click. The search and the tag filter combine.
import { useMemo, useRef, useState, type KeyboardEvent } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { collectTags, groupHosts, hostAddress } from '../state/hosts';
import { CURRENT_PLATFORM, shortcutLabel } from '../state/shortcuts';
import { Menu, MenuButton, type MenuItem, type MenuPlacement } from './Menu';
import { Icon, StatusDot, cx, type DotStatus } from './primitives';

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
  onQuickConnect: () => void;
  onNewHost: () => void;
  /** Opens the import of the local OpenSSH config. */
  onImport: () => void;
  onEdit: (host: HostView) => void;
  onRemove: (host: HostView) => void;
  onOpenPalette: () => void;
  /** Locks the vault. The footer button shows only when the shell has a lock action. */
  onLock?: () => void;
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

interface HostRowProps {
  host: HostView;
  status: DotStatus;
  active: boolean;
  onConnect: (host: HostView) => void;
  onQuickConnect: () => void;
  onEdit: (host: HostView) => void;
  onRemove: (host: HostView) => void;
}

/** One host in the list: its button, and its menu of actions from the more button or a right click. */
function HostRow({ host, status, active, onConnect, onQuickConnect, onEdit, onRemove }: HostRowProps) {
  const { t } = useI18n();
  const more = useRef<HTMLButtonElement>(null);
  const [menu, setMenu] = useState<MenuPlacement | null>(null);
  const address = hostAddress(host);

  const items: MenuItem[] = [
    { id: 'connect', label: t('action-connect'), onSelect: () => onConnect(host) },
    { id: 'quick-connect', label: t('action-quick-connect'), onSelect: onQuickConnect },
    { id: 'edit', label: t('action-edit-host'), onSelect: () => onEdit(host) },
    { id: 'remove', label: t('action-remove-host'), danger: true, onSelect: () => onRemove(host) },
  ];

  function toggleFromButton() {
    if (menu !== null) {
      setMenu(null);
      return;
    }
    const rect = more.current?.getBoundingClientRect();
    if (rect) setMenu({ top: rect.bottom + 4, right: window.innerWidth - rect.right });
  }

  return (
    <li
      className="host-row"
      onContextMenu={(event) => {
        event.preventDefault();
        setMenu({ top: event.clientY, left: event.clientX });
      }}
    >
      <button
        type="button"
        className={cx('host', active && 'is-active')}
        onClick={() => onConnect(host)}
        title={`${host.name}, ${address}`}
      >
        <StatusDot status={status} />
        <span className="host-text">
          <span className="host-name">{host.name}</span>
          <span className="host-addr mono">{address}</span>
        </span>
        <span className="sr-only">{t(HOST_STATUS_KEY[status])}</span>
      </button>
      <button
        ref={more}
        type="button"
        className="icon-btn host-more"
        aria-label={t('host-more-label', { host: host.name })}
        aria-haspopup="menu"
        aria-expanded={menu !== null}
        title={t('host-more-label', { host: host.name })}
        onClick={toggleFromButton}
      >
        <Icon name="more" />
      </button>
      {menu !== null && (
        <Menu
          label={t('host-more-label', { host: host.name })}
          items={items}
          placement={menu}
          except={more.current}
          onClose={(restoreFocus) => {
            setMenu(null);
            if (restoreFocus) more.current?.focus();
          }}
        />
      )}
    </li>
  );
}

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
    onQuickConnect,
    onNewHost,
    onImport,
    onEdit,
    onRemove,
    onOpenPalette,
    onLock,
  } = props;
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  // The tag filter is one tag at a time. It is null when no chip is selected.
  const [tagFilter, setTagFilter] = useState<string | null>(null);
  const tags = useMemo(() => collectTags(hosts), [hosts]);
  const grouped = groupHosts(hosts, query, tagFilter);
  // A search or a tag filter opens every group, so a match is never hidden in a closed one.
  const searching = query.trim() !== '' || tagFilter !== null;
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

  // The menu of the split button's chevron. New group is not built yet, so it is disabled and says so.
  const newHostMenu: MenuItem[] = [
    {
      id: 'new-host',
      label: t('action-new-host'),
      shortcut: shortcutLabel({ type: 'new-host' }, CURRENT_PLATFORM),
      onSelect: onNewHost,
    },
    { id: 'import-ssh-config', label: t('action-import-ssh-config'), onSelect: onImport },
    { id: 'new-group', label: t('action-new-group'), tag: t('tag-planned'), disabled: true, onSelect: () => undefined },
  ];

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

  const renderHost = (host: HostView) => (
    <HostRow
      key={host.id}
      host={host}
      status={hostStatus(host.id)}
      active={activeHostId === host.id}
      onConnect={onConnect}
      onQuickConnect={onQuickConnect}
      onEdit={onEdit}
      onRemove={onRemove}
    />
  );

  return (
    <aside className="sidebar" aria-label={t('sidebar-label')}>
      <div className="brand">
        <span className="wordmark">{t('app-name')}</span>
      </div>

      <div className="hosts-tools">
        <div className="split-btn" role="group" aria-label={t('hosts-toolbar-label')}>
          <button
            type="button"
            className="btn btn-primary btn-sm split-main"
            title={`${t('action-new-host')} (${shortcutLabel({ type: 'new-host' }, CURRENT_PLATFORM) ?? ''})`}
            onClick={onNewHost}
          >
            <Icon name="plus" className="btn-icon" />
            {t('action-new-host')}
          </button>
          <MenuButton
            icon="chevron-down"
            label={t('hosts-new-options-label')}
            menuLabel={t('hosts-new-options-label')}
            items={newHostMenu}
            className="btn btn-primary btn-sm split-chevron"
          />
        </div>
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
        <button
          type="button"
          className="kbd-hint"
          onClick={onOpenPalette}
          aria-label={t('palette-label')}
          title={t('palette-label')}
        >
          <kbd>{shortcutLabel({ type: 'palette' }, CURRENT_PLATFORM)}</kbd>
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

          {tags.length > 0 && (
            <div className="tag-filter" role="group" aria-label={t('tags-filter-label')}>
              {tags.map((name) => {
                const pressed = tagFilter === name;
                return (
                  <button
                    key={name}
                    type="button"
                    className={cx('tag-chip', pressed && 'is-active')}
                    aria-pressed={pressed}
                    onClick={() => setTagFilter(pressed ? null : name)}
                  >
                    {name}
                  </button>
                );
              })}
              {tagFilter !== null && (
                <button type="button" className="btn btn-ghost btn-sm" onClick={() => setTagFilter(null)}>
                  {t('tag-filter-clear')}
                </button>
              )}
            </div>
          )}

          {noMatches && query.trim() !== '' && (
            <div className="side-empty">
              <p>{t('hosts-no-match', { query: query.trim() })}</p>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => onQueryChange('')}>
                {t('action-clear-search')}
              </button>
            </div>
          )}

          {noMatches && query.trim() === '' && tagFilter !== null && (
            <div className="side-empty">
              <p>{t('hosts-no-tag-match', { tag: tagFilter })}</p>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => setTagFilter(null)}>
                {t('tag-filter-clear')}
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

      {onLock && (
        <div className="side-foot">
          <button
            type="button"
            className="btn btn-ghost btn-sm side-lock"
            onClick={() => onLock()}
            title={`${t('action-lock-vault')} (${shortcutLabel({ type: 'lock' }, CURRENT_PLATFORM) ?? ''})`}
          >
            <Icon name="lock" className="btn-icon" />
            <span>{t('action-lock-vault')}</span>
            <kbd>{shortcutLabel({ type: 'lock' }, CURRENT_PLATFORM)}</kbd>
          </button>
        </div>
      )}
    </aside>
  );
}
