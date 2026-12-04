// The fork methods of the mock backend (docs/DESIGN.md section 5.14). The mock answers the codes the core answers, and it
// never returns a secret value in a review. A fork exists only when a test seeds it, so normal use has none.
import { describe, expect, it } from 'vitest';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend, MOCK_VAULT_PASSWORD, type MockForkSeed } from '../src/api/mock';
import type { BettermApi } from '../src/api/types';

const ITEM = '6f1c2d3e-0000-4000-8000-000000000001';
const OTHER_ITEM = '6f1c2d3e-0000-4000-8000-000000000002';
const HEAD_A = '0a000000-0000-4000-8000-00000000000a';
const HEAD_B = '0b000000-0000-4000-8000-00000000000b';
const UNSEEN = '0c000000-0000-4000-8000-00000000000c';
const MISSING = '00000000-0000-4000-8000-000000000099';

const HOST_FORK: MockForkSeed = {
  itemId: ITEM,
  kind: 'host',
  heads: [
    {
      headId: HEAD_B,
      fields: [
        { name: 'name', value: 'api-01' },
        { name: 'port', value: '2201' },
      ],
      secretFields: ['password'],
    },
    {
      headId: HEAD_A,
      fields: [
        { name: 'name', value: 'api-01' },
        { name: 'port', value: '2200' },
      ],
      secretFields: ['password'],
    },
  ],
};

const IDENTITY_FORK: MockForkSeed = {
  itemId: OTHER_ITEM,
  kind: 'identity',
  heads: [
    { headId: HEAD_A, fields: [{ name: 'label', value: 'ops' }], secretFields: [] },
    { headId: HEAD_B, deleted: true },
  ],
};

/** An item that exists with one head and is not forked, as the core holds an item with no conflict. */
const UNFORKED_ITEM = '6f1c2d3e-0000-4000-8000-000000000003';
const UNFORKED: MockForkSeed = {
  itemId: UNFORKED_ITEM,
  kind: 'identity',
  forked: false,
  heads: [{ headId: HEAD_A, fields: [{ name: 'label', value: 'ops' }], secretFields: [] }],
};

async function expectCoreError(promise: Promise<unknown>, code: string): Promise<void> {
  const error = await promise.then(
    () => {
      throw new Error('expected a rejection');
    },
    (thrown: unknown) => thrown,
  );
  expect(error).toBeInstanceOf(CoreErrorException);
  expect((error as CoreErrorException).code).toBe(code);
}

describe('mock forks', () => {
  it('has no fork in normal use, and the host list works', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    expect(await api.listForks()).toEqual([]);
    expect((await api.listHosts()).length).toBeGreaterThan(0);
  });

  it('lists the open forks sorted by item id, with their kinds', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK, IDENTITY_FORK] });
    expect(await api.listForks()).toEqual([
      { itemId: ITEM, kind: 'host' },
      { itemId: OTHER_ITEM, kind: 'identity' },
    ]);
  });

  it('is locked or absent with the vault, as the core is', async () => {
    await expectCoreError(createMockBackend({ latencyMs: 0, vault: 'locked', forks: [HOST_FORK] }).listForks(), 'vault-locked');
    await expectCoreError(createMockBackend({ latencyMs: 0, vault: 'absent' }).listForks(), 'vault-absent');
  });

  it('reviews each head with its fields, and never returns a secret value', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    const review = await api.forkReview(ITEM);
    expect(review.kind).toBe('host');
    expect(review.heads.map((head) => head.headId)).toEqual([HEAD_A, HEAD_B]);
    for (const head of review.heads) {
      expect(head.secretFields).toEqual(['password']);
      expect(head.fields.map((field) => field.name)).not.toContain('password');
    }
    expect(review.heads[0]?.fields).toEqual([
      { name: 'name', value: 'api-01' },
      { name: 'port', value: '2200' },
    ]);
    expect(JSON.stringify(review)).not.toContain(MOCK_VAULT_PASSWORD);
  });

  it('shows a deletion as a head with no fields', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [IDENTITY_FORK] });
    const review = await api.forkReview(OTHER_ITEM);
    expect(review.heads.find((head) => head.headId === HEAD_B)).toEqual({
      headId: HEAD_B,
      deleted: true,
      fields: [],
      secretFields: [],
    });
  });

  it('answers an unknown item, or an id that is not a UUID, as not found', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    await expectCoreError(api.forkReview(MISSING), 'not-found');
    await expectCoreError(api.forkReview('demo-api-01'), 'not-found');
  });

  it('reads an id in every form the core parses as the same item, and refuses a form it does not parse', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    const simple = ITEM.replace(/-/g, '');
    expect((await api.forkReview(simple)).heads).toHaveLength(2);
    expect((await api.forkReview(`urn:uuid:${ITEM}`)).heads).toHaveLength(2);
    expect((await api.forkReview(`{${ITEM}}`)).heads).toHaveLength(2);
    expect((await api.forkReview(ITEM.toUpperCase())).heads).toHaveLength(2);
    await expectCoreError(api.forkReview(`{${simple}}`), 'not-found');
    // A choice names its versions in any of those forms too, and it closes the fork once.
    await api.resolveFork(simple, [HEAD_A.replace(/-/g, ''), HEAD_B], HEAD_B);
    await expectCoreError(api.forkReview(ITEM), 'invalid-input');
  });

  it('refuses a choice made on heads that changed, and writes nothing', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    await expectCoreError(api.resolveFork(ITEM, [HEAD_A], HEAD_A), 'fork-changed');
    await expectCoreError(api.resolveFork(ITEM, [HEAD_A, HEAD_B, UNSEEN], HEAD_A), 'fork-changed');
    expect((await api.listForks()).map((fork) => fork.itemId)).toEqual([ITEM]);
  });

  it('refuses a chosen head the user was not shown, and keeps the fork open', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    await expectCoreError(api.resolveFork(ITEM, [HEAD_A, HEAD_B], UNSEEN), 'invalid-input');
    expect((await api.forkReview(ITEM)).heads).toHaveLength(2);
  });

  it('closes the fork with the chosen head, and a second choice with the old heads is fork-changed', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    await api.resolveFork(ITEM, [HEAD_A, HEAD_B], HEAD_B);
    expect(await api.listForks()).toEqual([]);
    await expectCoreError(api.forkReview(ITEM), 'invalid-input');
    // The core compares the heads before it checks the fork state, so the old heads are stale on a closed fork.
    await expectCoreError(api.resolveFork(ITEM, [HEAD_A, HEAD_B], HEAD_B), 'fork-changed');
    await expectCoreError(api.resolveFork(ITEM, [HEAD_A, HEAD_B], HEAD_A), 'fork-changed');
  });

  it('answers an item that exists and is not forked as invalid input, for the review and the choice', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [UNFORKED] });
    await expectCoreError(api.forkReview(UNFORKED_ITEM), 'invalid-input');
    await expectCoreError(api.resolveFork(UNFORKED_ITEM, [HEAD_A], HEAD_A), 'invalid-input');
    // A choice with heads other than its one head is stale, as the core compares the heads first.
    await expectCoreError(api.resolveFork(UNFORKED_ITEM, [HEAD_A, HEAD_B], HEAD_A), 'fork-changed');
    expect(await api.listForks()).toEqual([]);
  });

  it('keeps an item that is not forked out of the list, and an id that names no item is still not found', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [UNFORKED, HOST_FORK] });
    expect(await api.listForks()).toEqual([{ itemId: ITEM, kind: 'host' }]);
    await expectCoreError(api.forkReview(MISSING), 'not-found');
    await expectCoreError(api.resolveFork(MISSING, [HEAD_A], HEAD_A), 'not-found');
  });

  it('makes the host list fail with vault-fork until the fork of the host is chosen', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    await expectCoreError(api.listHosts(), 'vault-fork');
    await api.resolveFork(ITEM, [HEAD_A, HEAD_B], HEAD_A);
    expect((await api.listHosts()).length).toBeGreaterThan(0);
  });

  it('a fork of an identity does not stop the host list', async () => {
    const api = createMockBackend({ latencyMs: 0, forks: [IDENTITY_FORK] });
    expect((await api.listHosts()).length).toBeGreaterThan(0);
  });

  it('answers an id or a head that is not a UUID as not found, as the core does', async () => {
    const api: BettermApi = createMockBackend({ latencyMs: 0, forks: [HOST_FORK] });
    await expectCoreError(api.resolveFork('demo-api-01', [HEAD_A, HEAD_B], HEAD_A), 'not-found');
    await expectCoreError(api.resolveFork(ITEM, [HEAD_A, HEAD_B], 'not-a-uuid'), 'not-found');
  });

  it('refuses a seed that is not a fork', () => {
    const oneHead: MockForkSeed = { itemId: ITEM, kind: 'host', heads: [HOST_FORK.heads[0]!] };
    expect(() => createMockBackend({ latencyMs: 0, forks: [oneHead] })).toThrow('a mock fork needs two heads');
    const twoHeads: MockForkSeed = { ...UNFORKED, heads: HOST_FORK.heads };
    expect(() => createMockBackend({ latencyMs: 0, forks: [twoHeads] })).toThrow('an item that is not forked has one head');
  });
});
