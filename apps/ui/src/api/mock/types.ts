// The shapes the in-memory backend keeps. They are internal to the mock. The contract types are in ../types.ts.
import type { ForkKind, HostView, KnownHostView, SessionState, VaultStatus } from '../types';

export interface MockHost {
  view: HostView;
  /** True when a credential was given. The value itself is not kept. */
  hasCredential: boolean;
  /** The key the server presents. A stand-in for a real fingerprint, labelled as a mock. */
  presentedKey: string;
  /** A Quick connect target. It is not in the host list, and a lock forgets it. */
  temporary?: boolean;
}

export interface MockSession {
  id: string;
  hostId: string;
  /** The host the session was opened with. It stays usable after a staged target is forgotten, as the core keeps it. */
  host: MockHost;
  state: SessionState;
  cols: number;
  rows: number;
  line: string;
  escaping: boolean;
}

export interface MockNode {
  kind: 'dir' | 'file';
  size: number | null;
  modifiedMs: number;
}

export interface MockSftpSession {
  hostId: string;
  open: boolean;
}

export interface SftpCall {
  op: 'open' | 'home' | 'list' | 'mkdir' | 'rename' | 'remove' | 'upload' | 'download' | 'close';
  path?: string;
  toPath?: string;
  localPath?: string;
  isDir?: boolean;
}

/** One head of a forked item the mock starts with. Its secret fields are named only: the mock keeps no secret value. */
export interface MockForkHeadSeed {
  /** The head id, as a UUID string. */
  headId: string;
  /** True for a deletion. A deletion has no fields, so `fields` and `secretFields` are ignored. */
  deleted?: boolean;
  fields?: readonly { name: string; value: string }[];
  secretFields?: readonly string[];
}

/**
 * An item the mock starts with, and its heads. The item id is a UUID string. A forked item has at least two heads. An item
 * with `forked: false` exists with one head and has no fork, so a review and a choice on it are invalid input.
 */
export interface MockForkSeed {
  itemId: string;
  kind: ForkKind;
  heads: readonly MockForkHeadSeed[];
  /** False for an item that exists with one head and is not forked. Defaults to true. */
  forked?: boolean;
}

export interface MockOptions {
  /** Delay before a session reaches "connected", in milliseconds. Tests pass 0. */
  latencyMs?: number;
  /**
   * The vault at start. Unlocked by default, so the app shell renders at once. `locked` starts with a vault that opens
   * with MOCK_VAULT_PASSWORD, and `absent` starts with no vault until create_vault runs.
   */
  vault?: VaultStatus;
  /** Host ids whose authentication fails. The session reports the error state with code auth-failed. */
  failAuthHostIds?: readonly string[];
  /** Host ids whose saved key differs from the key the server presents. These connect with host-key-changed. */
  changedKeyHostIds?: readonly string[];
  /** Receives one entry per SFTP call. The mock keeps the entries in memory only and never logs them. */
  sftpCalls?: SftpCall[];
  /**
   * Stored host keys the Known hosts list starts with. They are listed as given and do not change which keys the mock
   * trusts.
   */
  knownHosts?: readonly KnownHostView[];
  /**
   * Forked items the mock starts with, for tests. Without it the mock has no fork, as in normal use. A fork of a host or a
   * group makes listHosts fail with vault-fork, as the core does.
   */
  forks?: readonly MockForkSeed[];
}
