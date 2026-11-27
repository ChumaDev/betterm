// Host list helpers for the sidebar: search, tag filter, grouping and the address line (docs/DESIGN.md sections 3 and
// 5.1). The search and the tag filter combine: a host shows only when it matches both.
import type { HostView } from '../api/types';

export interface HostGroup {
  name: string;
  hosts: HostView[];
}

export interface GroupedHosts {
  groups: HostGroup[];
  ungrouped: HostView[];
}

/** A case-insensitive substring match on the fields a user searches by. An empty query matches every host. */
export function hostMatchesQuery(host: HostView, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (needle === '') return true;
  const haystack = [host.name, host.hostname, host.username, host.group ?? '', ...host.tags].join('\n').toLowerCase();
  return haystack.includes(needle);
}

/** True when the host carries the tag. Tags compare in lower case. A null tag filter matches every host. */
export function hostMatchesTag(host: HostView, tag: string | null): boolean {
  if (tag === null) return true;
  return host.tags.some((item) => item.trim().toLowerCase() === tag);
}

/** Every tag the hosts carry, in lower case, sorted and without repeats. */
export function collectTags(hosts: readonly HostView[]): string[] {
  const tags = new Set<string>();
  for (const host of hosts) {
    for (const tag of host.tags) {
      const normalized = tag.trim().toLowerCase();
      if (normalized !== '') tags.add(normalized);
    }
  }
  return [...tags].sort((a, b) => a.localeCompare(b));
}

/**
 * Groups hosts by their group name, in name order, after filtering by the search and the tag. Hosts with no group come
 * last.
 */
export function groupHosts(hosts: readonly HostView[], query: string, tag: string | null = null): GroupedHosts {
  const byGroup = new Map<string, HostView[]>();
  const ungrouped: HostView[] = [];
  for (const host of hosts) {
    if (!hostMatchesQuery(host, query) || !hostMatchesTag(host, tag)) continue;
    if (host.group === null || host.group.trim() === '') {
      ungrouped.push(host);
      continue;
    }
    const members = byGroup.get(host.group) ?? [];
    members.push(host);
    byGroup.set(host.group, members);
  }
  const groups = [...byGroup.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([name, members]) => ({ name, hosts: members }));
  return { groups, ungrouped };
}

/** The address line shown under a host name: user at host, with the port when it is not the SSH default. */
export function hostAddress(host: Pick<HostView, 'username' | 'hostname' | 'port'>): string {
  const base = `${host.username}@${host.hostname}`;
  return host.port === 22 ? base : `${base}:${host.port}`;
}
