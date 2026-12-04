// Builds the forks the mock starts with from the seeds in MockOptions (docs/DESIGN.md section 5.14). A seed holds the
// non-secret fields of each head and the names of its secret fields. No secret value is ever in a seed or in the mock, so
// a review shows what the core's review shows. Heads are kept in head id order, as the core returns them.
import type { ForkHeadView, ForkKind } from '../types';
import { isUuid } from './validate';
import type { MockForkHeadSeed, MockForkSeed } from './types';

/**
 * The one head a closed item has: the resolution record that a choice writes. The core's index entry then lists only that
 * record. A closed item is not forked, so no review shows it, and one fixed id is enough for the mock.
 */
export const RESOLUTION_HEAD_ID = '0e000000-0000-4000-8000-0000000000ee';

/**
 * An item in the mock: its kind, its heads and whether it is forked. `heads` are the heads the item has now, as the core's
 * index entry lists them. A review shows them only while the fork is open. A choice closes the fork and keeps the item, so
 * `open` turns false and the item has the one resolution head. The mock keeps no body of the chosen version.
 */
export interface MockFork {
  kind: ForkKind;
  heads: ForkHeadView[];
  open: boolean;
}

function headOf(seed: MockForkHeadSeed): ForkHeadView {
  if (!isUuid(seed.headId)) throw new Error('a mock fork head id must be a UUID');
  if (seed.deleted === true) return { headId: seed.headId, deleted: true, fields: [], secretFields: [] };
  return {
    headId: seed.headId,
    deleted: false,
    fields: (seed.fields ?? []).map((field) => ({ name: field.name, value: field.value })),
    secretFields: [...(seed.secretFields ?? [])],
  };
}

/** The items keyed by item id. A seed that is not a valid item is a mistake in the test, so it throws. */
export function seedForks(seeds: readonly MockForkSeed[] | undefined): Map<string, MockFork> {
  const forks = new Map<string, MockFork>();
  for (const seed of seeds ?? []) {
    if (!isUuid(seed.itemId)) throw new Error('a mock fork item id must be a UUID');
    const forked = seed.forked !== false;
    if (forked && seed.heads.length < 2) throw new Error('a mock fork needs two heads');
    if (!forked && seed.heads.length !== 1) throw new Error('an item that is not forked has one head');
    const heads = seed.heads.map(headOf).sort((a, b) => (a.headId < b.headId ? -1 : a.headId > b.headId ? 1 : 0));
    forks.set(seed.itemId, { kind: seed.kind, heads, open: forked });
  }
  return forks;
}
