// The fork methods of the mock backend (ADR 0007, docs/DESIGN.md section 5.14). They answer what the core answers: a
// locked or absent vault, an id that names no item (not found), an item with no fork (invalid input), a choice made on
// heads that changed since the review (fork-changed), and a head the user was not shown (invalid input). A choice closes
// the fork and changes nothing else. The mock keeps no copy of the chosen body, as it keeps no secret.
import { CoreErrorException } from '../errors';
import type { BettermApi, ForkHeadView } from '../types';
import { RESOLUTION_HEAD_ID, type MockFork } from './forkSeed';
import type { MockHelpers } from './helpers';
import type { MockState } from './state';
import { canonicalUuid, invalid } from './validate';

function cloneHead(head: ForkHeadView): ForkHeadView {
  return {
    headId: head.headId,
    deleted: head.deleted,
    fields: head.fields.map((field) => ({ name: field.name, value: field.value })),
    secretFields: [...head.secretFields],
  };
}

/** The heads the user was shown and the heads the item has now, compared as sets, as the core compares them. */
function sameHeads(heads: readonly ForkHeadView[], seen: readonly string[]): boolean {
  const current = new Set(heads.map((head) => head.headId));
  const shown = new Set(seen);
  return current.size === shown.size && [...shown].every((headId) => current.has(headId));
}

export function forksMethods(state: MockState, helpers: MockHelpers): Pick<BettermApi, 'listForks' | 'forkReview' | 'resolveFork'> {
  const { forks } = state;
  const { requireUnlocked } = helpers;

  /**
   * The entry of an item, forked or not. The core parses the id first, so an id in a form it does not parse, or one the
   * mock does not hold, is not found. An id in any form the core parses names the same item.
   */
  function entryOf(itemId: string): MockFork {
    const key = canonicalUuid(itemId);
    const fork = key === null ? undefined : forks.get(key);
    if (!fork) throw new CoreErrorException('not-found', null);
    return fork;
  }

  return {
    async listForks() {
      requireUnlocked();
      return [...forks.entries()]
        .filter(([, fork]) => fork.open)
        .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
        .map(([itemId, fork]) => ({ itemId, kind: fork.kind }));
    },

    async forkReview(itemId) {
      requireUnlocked();
      const fork = entryOf(itemId);
      // An item with one head, or a fork already chosen, has no versions to review.
      if (!fork.open) invalid();
      return { kind: fork.kind, heads: fork.heads.map(cloneHead) };
    },

    async resolveFork(itemId, seenHeads, chosenHead) {
      requireUnlocked();
      // The core parses every id before it reads the vault, so an id in a form it does not parse is not found.
      const seen = seenHeads.map((id) => canonicalUuid(id));
      const chosen = canonicalUuid(chosenHead);
      if (canonicalUuid(itemId) === null || chosen === null || seen.includes(null)) {
        throw new CoreErrorException('not-found', null);
      }
      const shown = seen as string[];
      const fork = entryOf(itemId);
      // The core compares the heads before it checks the fork state, so stale heads on a closed fork are fork-changed.
      if (!sameHeads(fork.heads, shown)) throw new CoreErrorException('fork-changed', null);
      if (!fork.open) invalid();
      if (!shown.includes(chosen)) invalid();
      fork.open = false;
      fork.heads = [{ headId: RESOLUTION_HEAD_ID, deleted: false, fields: [], secretFields: [] }];
    },
  };
}
