// The hosts methods of the mock backend.
import { CoreErrorException } from '../errors';
import type { BettermApi, HostView, ImportResult } from '../types';
import { SSH_CONFIG_NEW_HOSTS, SSH_CONFIG_SKIPPED } from './data';
import type { MockHelpers } from './helpers';
import type { MockState } from './state';
import { cloneView, invalid, normalizeGroup, normalizeTags, validateFields, validateSecret } from './validate';

export function hostsMethods(state: MockState, helpers: MockHelpers): Pick<BettermApi, 'listHosts' | 'addHost' | 'updateHost' | 'removeHost' | 'stageQuickConnect' | 'discardQuickConnect' | 'importSshConfig'> {
  const { hosts, knownKeys, forks } = state;
  const { requireUnlocked, requireStoredHost, forgetStaged, cancelConnecting } = helpers;
  return {
    async listHosts() {
      requireUnlocked();
      // Like the core, a fork of a host or a group makes the list fail, so the shell shows the conflict, not an empty list.
      for (const fork of forks.values()) {
        if (fork.open && (fork.kind === 'host' || fork.kind === 'group')) throw new CoreErrorException('vault-fork', null);
      }
      return [...hosts.values()].filter((host) => !host.temporary).map((host) => cloneView(host.view));
    },
    async addHost(input) {
      requireUnlocked();
      validateFields(input);
      // add_host never takes null: the credential is required for a new host.
      if (input.auth === null) invalid();
      validateSecret(input.auth);
      state.counters.host += 1;
      const id = `mock-host-${state.counters.host}`;
      const view: HostView = {
        id,
        name: input.name.trim(),
        group: normalizeGroup(input.group),
        hostname: input.hostname,
        port: input.port,
        username: input.username.trim(),
        authKind: input.auth.kind === 'password' ? 'password' : 'key',
        tags: normalizeTags(input.tags),
      };
      hosts.set(id, { view, hasCredential: true, presentedKey: `SHA256:mock-${id}` });
      return cloneView(view);
    },
    async updateHost(hostId, input) {
      requireUnlocked();
      const host = requireStoredHost(hostId);
      validateFields(input);
      // A null credential keeps the stored secret. A given one replaces it and must be valid.
      if (input.auth !== null) validateSecret(input.auth);
      host.view = {
        ...host.view,
        name: input.name.trim(),
        group: normalizeGroup(input.group),
        hostname: input.hostname,
        port: input.port,
        username: input.username.trim(),
        tags: normalizeTags(input.tags),
        authKind: input.auth === null ? host.view.authKind : input.auth.kind === 'password' ? 'password' : 'key',
      };
      if (input.auth !== null) host.hasCredential = true;
      return cloneView(host.view);
    },
    async removeHost(hostId) {
      requireUnlocked();
      requireStoredHost(hostId);
      hosts.delete(hostId);
      knownKeys.delete(hostId);
    },
    async stageQuickConnect(input) {
      requireUnlocked();
      validateFields(input);
      // A staged target is a password login with no group and no tags, as the core accepts it.
      if (input.auth === null || input.auth.kind !== 'password' || input.group !== null || input.tags.length > 0) invalid();
      // The password may be empty here, as the core accepts it, so only the fields are checked.
      state.counters.host += 1;
      const id = `mock-quick-${state.counters.host}`;
      const view: HostView = {
        id,
        name: input.name.trim(),
        group: null,
        hostname: input.hostname,
        port: input.port,
        username: input.username.trim(),
        authKind: 'password',
        tags: [],
      };
      hosts.set(id, { view, hasCredential: true, presentedKey: `SHA256:mock-${id}`, temporary: true });
      return cloneView(view);
    },
    async discardQuickConnect(hostId) {
      // Like the core, this needs no open vault. It forgets a staged target, and it ends a connection to it that is
      // still connecting, so no password is sent after the discard.
      const host = hosts.get(hostId);
      if (!host || host.temporary !== true) return;
      forgetStaged(host);
      cancelConnecting(hostId, 'not-found');
    },
    async importSshConfig(_path) {
      requireUnlocked();
      // The mock never reads a file. Every call looks at the same stand-in configuration.
      const imported: HostView[] = [];
      for (const entry of SSH_CONFIG_NEW_HOSTS) {
        const exists = [...hosts.values()].some((host) => host.view.name === entry.name);
        if (exists) continue;
        state.counters.import += 1;
        const id = `mock-import-${state.counters.import}`;
        const view: HostView = {
          id,
          name: entry.name,
          group: null,
          hostname: entry.hostname,
          port: entry.port,
          username: entry.username,
          authKind: 'key',
          tags: [],
        };
        hosts.set(id, { view, hasCredential: true, presentedKey: `SHA256:mock-${id}` });
        imported.push(cloneView(view));
      }
      const result: ImportResult = {
        imported,
        skipped: SSH_CONFIG_SKIPPED.map((entry) => ({ ...entry })),
      };
      return result;
    },
  };
}
