// The hosts area of the sidebar (docs/DESIGN.md section 5.1): the count, the tag chips that filter the hosts, the lines for
// no hosts and for no match, and the hosts grouped by their group. A search or a tag filter opens every group.
import { useMemo, useState } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { collectTags, groupHosts } from '../state/hosts';
import { HostRow } from './SidebarHostRow';
import { Icon, cx, type DotStatus } from './primitives';

interface SidebarHostListProps {
  hosts: HostView[];
  /** The host of the active tab, if any. */
  activeHostId: string | null;
  /** Each host's status, derived from its tabs. Hosts with no tab are offline. */
  hostStatus: (hostId: string) => DotStatus;
  query: string;
  onQueryChange: (query: string) => void;
  onNewHost: () => void;
  onConnect: (host: HostView) => void;
  onQuickConnect: () => void;
  onEdit: (host: HostView) => void;
  onRemove: (host: HostView) => void;
}

export function SidebarHostList({
  hosts,
  activeHostId,
  hostStatus,
  query,
  onQueryChange,
  onNewHost,
  onConnect,
  onQuickConnect,
  onEdit,
  onRemove,
}: SidebarHostListProps) {
  const { t } = useI18n();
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
            <button type="button" className="group-row" aria-expanded={open} onClick={() => toggleGroup(group.name)}>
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
  );
}
