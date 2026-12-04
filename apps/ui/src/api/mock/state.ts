// The state of the in-memory backend. One object holds every map, set and counter, so the method modules share it.
import type { HostView, KnownHostView, SessionEvent, VaultStatus } from '../types';
import { DEMO_HOSTS, MOCK_MODIFIED_MS } from './data';
import { seedSftpTree } from './paths';
import { seedForks, type MockFork } from './forkSeed';
import { cloneView } from './validate';
import type { MockHost, MockNode, MockOptions, MockSession, MockSftpSession, SftpCall } from './types';

/** The master password of the mock vault when the mock starts with a vault. It is a test value, not a secret. */
export const MOCK_VAULT_PASSWORD = 'correct horse';
/** The recovery code that create_vault returns and restore_vault accepts. It is a test value. */
export const MOCK_RECOVERY_CODE = 'MOCK'.repeat(14);

export interface MockState {
  latencyMs: number;
  failAuth: Set<string>;
  sftpCalls: SftpCall[] | undefined;
  hosts: Map<string, MockHost>;
  /** The key the user trusted for each host, keyed by host id. A host with no entry is unknown. */
  knownKeys: Map<string, string>;
  /** The stored host keys, current and replaced, as the Known hosts screen lists them (DESIGN 5.13). */
  knownHosts: KnownHostView[];
  /**
   * The items the fork methods answer for, keyed by item id: the forked ones and any item seeded as not forked. Empty
   * unless the options seed one (docs/DESIGN.md section 5.14).
   */
  forks: Map<string, MockFork>;
  sessions: Map<string, MockSession>;
  sftpSessions: Map<string, MockSftpSession>;
  tree: Map<string, MockNode>;
  listeners: Set<(event: SessionEvent) => void>;
  vault: { status: VaultStatus; password: string | null };
  counters: { host: number; import: number; session: number; sftp: number; known: number };
}

/** The current time in Unix seconds, the unit the known host records use. */
export function nowSeconds(): number {
  return Math.floor(Date.now() / 1000);
}

/** Adds a current stored key, the record a trust creates. The Known hosts screen lists it. */
export function storeKnownHost(state: MockState, view: HostView, fingerprint: string, seconds: number): void {
  state.counters.known += 1;
  state.knownHosts.push({
    id: `mock-known-${state.counters.known}`,
    hostname: view.hostname,
    port: view.port,
    algorithm: 'ssh-ed25519',
    fingerprint,
    firstVerified: seconds,
    lastUsed: seconds,
    replacedAt: null,
  });
}

/** The time the demo data was made, in Unix seconds, so the demo known hosts have a stable date. */
const DEMO_SECONDS = Math.floor(MOCK_MODIFIED_MS / 1000);

export function createMockState(options: MockOptions): MockState {
  const changedKey = new Set(options.changedKeyHostIds ?? []);
  const status = options.vault ?? 'unlocked';
  const state: MockState = {
    latencyMs: options.latencyMs ?? 150,
    failAuth: new Set(options.failAuthHostIds ?? []),
    sftpCalls: options.sftpCalls,
    hosts: new Map(),
    knownKeys: new Map(),
    knownHosts: (options.knownHosts ?? []).map((view) => ({ ...view })),
    forks: seedForks(options.forks),
    sessions: new Map(),
    sftpSessions: new Map(),
    tree: seedSftpTree(),
    listeners: new Set(),
    vault: { status, password: status === 'absent' ? null : MOCK_VAULT_PASSWORD },
    counters: { host: 0, import: 0, session: 0, sftp: 0, known: 0 },
  };

  for (const seed of DEMO_HOSTS) {
    const presentedKey = `SHA256:mock-${seed.view.id}`;
    state.hosts.set(seed.view.id, { view: cloneView(seed.view), hasCredential: true, presentedKey });
    if (changedKey.has(seed.view.id)) {
      // The server changed its key after the user trusted the old one. The stored record keeps the old key.
      const previous = `SHA256:mock-previous-${seed.view.id}`;
      state.knownKeys.set(seed.view.id, previous);
      storeKnownHost(state, seed.view, previous, DEMO_SECONDS);
    } else if (seed.trusted) {
      state.knownKeys.set(seed.view.id, presentedKey);
      storeKnownHost(state, seed.view, presentedKey, DEMO_SECONDS);
    }
  }
  return state;
}
