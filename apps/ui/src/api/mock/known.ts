// The Known hosts methods of the mock backend (DESIGN 5.13). A reset archives the stored key, so the next connection to
// that host asks for its key again. A remove deletes the record. Both need an unlocked vault, as the core does.
import { CoreErrorException } from '../errors';
import type { BettermApi } from '../types';
import type { MockHelpers } from './helpers';
import type { MockState } from './state';
import { nowSeconds } from './state';

export function knownHostsMethods(
  state: MockState,
  helpers: MockHelpers,
): Pick<BettermApi, 'listKnownHosts' | 'resetKnownHost' | 'removeKnownHost'> {
  const { knownHosts, hosts, knownKeys } = state;
  const { requireUnlocked } = helpers;

  /** The host whose saved key this record stores, so its next connection asks again. */
  function forget(hostname: string, port: number): void {
    for (const host of hosts.values()) {
      if (host.view.hostname === hostname && host.view.port === port) knownKeys.delete(host.view.id);
    }
  }

  return {
    async listKnownHosts() {
      // The core lists nothing while the vault is locked or absent, so the screen shows no rows.
      if (state.vault.status !== 'unlocked') return [];
      return knownHosts.map((view) => ({ ...view }));
    },

    async resetKnownHost(knownId) {
      requireUnlocked();
      const view = knownHosts.find((known) => known.id === knownId);
      if (!view || view.replacedAt !== null) throw new CoreErrorException('not-found', null);
      view.replacedAt = nowSeconds();
      forget(view.hostname, view.port);
    },

    async removeKnownHost(knownId) {
      requireUnlocked();
      const index = knownHosts.findIndex((known) => known.id === knownId);
      if (index < 0) throw new CoreErrorException('not-found', null);
      const [removed] = knownHosts.splice(index, 1);
      if (removed && removed.replacedAt === null) forget(removed.hostname, removed.port);
    },
  };
}
