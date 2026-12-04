// The sidebar (docs/DESIGN.md sections 3, 5.1 and 5.14): brand, the conflict banner, the New host split button, the search
// field, the hosts (see SidebarHostList) and the entries for Keychain, Known hosts and Settings (see SidebarNav).
// Keychain and Settings are still Planned (M1), so they show a planned screen, not an error. The search and the tag
// filter combine.
import type { KeyboardEvent } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { CURRENT_PLATFORM, shortcutLabel } from '../state/shortcuts';
import { ForkBanner } from './ForkBanner';
import { MenuButton, type MenuItem } from './Menu';
import { SidebarHostList } from './SidebarHostList';
import { SidebarNav } from './SidebarNav';
import { Icon, type DotStatus } from './primitives';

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
  /** The number of forks that need review. The banner shows only when a review action is given and the count is not zero. */
  forkCount?: number;
  onReviewForks?: () => void;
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
    forkCount,
    onReviewForks,
  } = props;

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

  return (
    <aside className="sidebar" aria-label={t('sidebar-label')}>
      <div className="brand">
        <span className="wordmark">{t('app-name')}</span>
      </div>

      {onReviewForks && <ForkBanner count={forkCount ?? 0} onReview={onReviewForks} />}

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
        <SidebarHostList
          hosts={hosts}
          activeHostId={activeHostId}
          hostStatus={hostStatus}
          query={query}
          onQueryChange={onQueryChange}
          onNewHost={onNewHost}
          onConnect={onConnect}
          onQuickConnect={onQuickConnect}
          onEdit={onEdit}
          onRemove={onRemove}
        />
        <SidebarNav view={view} onSelectView={onSelectView} />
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
