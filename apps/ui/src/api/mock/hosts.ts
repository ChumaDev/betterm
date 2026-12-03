// The hosts methods of the mock backend.
import type { BettermApi, HostView, ImportResult } from '../types';
import { SSH_CONFIG_NEW_HOSTS, SSH_CONFIG_SKIPPED } from './data';
import type { MockHelpers } from './helpers';
import type { MockState } from './state';
import { cloneView, invalid, normalizeGroup, normalizeTags, validateFields, validateSecret } from './validate';

export function hostsMethods(state: MockState, helpers: MockHelpers): Pick<BettermApi, 'listHosts' | 'addHost' | 'updateHost' | 'removeHost' | 'importSshConfig'> {
  const { hosts, knownKeys } = state;
  const { requireUnlocked, requireHost } = helpers;
  return {
    async listHosts() {
      requireUnlocked();
      return [...hosts.values()].map((host) => cloneView(host.view));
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
      const host = requireHost(hostId);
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
      requireHost(hostId);
      hosts.delete(hostId);
      knownKeys.delete(hostId);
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
