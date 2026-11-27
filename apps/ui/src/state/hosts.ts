// Host list helpers for the sidebar: search, grouping and the address line (docs/DESIGN.md sections 3 and 5.1).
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

/** Groups hosts by their group name, in name order, after filtering. Hosts with no group come last. */
export function groupHosts(hosts: readonly HostView[], query: string): GroupedHosts {
  const byGroup = new Map<string, HostView[]>();
  const ungrouped: HostView[] = [];
  for (const host of hosts) {
    if (!hostMatchesQuery(host, query)) continue;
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
