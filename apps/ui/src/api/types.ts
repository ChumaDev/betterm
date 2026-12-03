// The IPC contract between the Rust side and the UI. Commands use camelCase argument names. Every field below is
// camelCase JSON. The Rust side is the other writer of this contract, so change it in both places or not at all.

export * from './syncTypes';
import type { SyncPassView, SyncStatusView } from './syncTypes';

export type AuthKind = 'password' | 'key';

export interface HostView {
  id: string;
  name: string;
  group: string | null;
  hostname: string;
  port: number;
  username: string;
  authKind: AuthKind;
  tags: string[];
}

export type HostAuthInput =
  | { kind: 'password'; password: string }
  | { kind: 'key'; keyPem: string; passphrase: string | null };

export interface HostInput {
  name: string;
  group: string | null;
  hostname: string;
  port: number;
  username: string;
  tags: string[];
  /**
   * The credential. Null means keep the stored secret. Only update_host accepts null: add_host with null is
   * invalid-input.
   */
  auth: HostAuthInput | null;
}

/** The codes the contract defines. The UI adds `ui-unknown` for a failure that does not arrive as a CoreError. */
export type CoreErrorCode =
  | 'host-key-unknown'
  | 'host-key-changed'
  | 'host-key-rejected'
  | 'auth-failed'
  | 'unreachable'
  | 'session-closed'
  | 'not-found'
  | 'invalid-input'
  | 'not-implemented'
  | 'sftp-failed'
  | 'path-exists'
  | 'permission-denied'
  | 'sftp-closed'
  | 'invalid-path'
  | 'vault-locked'
  | 'vault-absent'
  | 'vault-exists'
  | 'wrong-password'
  | 'recovery-invalid'
  | 'vault-integrity'
  | 'vault-fork'
  | 'vault-io';

/** Whether a vault exists and whether it is open. `absent` means no vault has been created in this profile. */
export type VaultStatus = 'absent' | 'locked' | 'unlocked';

/**
 * The recovery code, returned once by create_vault. The UI shows it, keeps it only while the create screen is open,
 * and drops it when the user continues. Nothing else in the UI holds it.
 */
export interface RecoveryCodeView {
  code: string;
}

export interface CoreError {
  code: CoreErrorCode | (string & {});
  /** For host-key-unknown this is the fingerprint. The detail never contains a secret or a file name. */
  detail: string | null;
}

/** Why an entry in ~/.ssh/config was not imported. The reason is a code, and the UI translates it. */
export type ImportSkipReason =
  | 'no-hostname'
  | 'passphrase-protected-key'
  | 'key-unreadable'
  | 'include-not-supported'
  | 'match-not-supported';

export interface ImportSkipped {
  alias: string;
  /** One of ImportSkipReason. A reason the UI does not know is shown as a generic skip. */
  reason: string;
}

export interface ImportResult {
  imported: HostView[];
  skipped: ImportSkipped[];
}

export type SftpEntryKind = 'dir' | 'file' | 'link' | 'other';

export interface SftpEntry {
  name: string;
  /** The full remote path of the entry. */
  path: string;
  kind: SftpEntryKind;
  size: number | null;
  modifiedMs: number | null;
}

/** A stored host key, as the Known hosts screen lists it. It carries no secret and no public key, only the fingerprint. */
export interface KnownHostView {
  /** The record id. */
  id: string;
  /** The host name, in lower case as it was stored. */
  hostname: string;
  port: number;
  /** The key algorithm, for example ssh-ed25519. */
  algorithm: string;
  /** The SHA-256 fingerprint in the OpenSSH form. */
  fingerprint: string;
  /** Unix seconds when the key was first trusted. */
  firstVerified: number;
  /** Unix seconds when the key last matched a connection. */
  lastUsed: number;
  /** Unix seconds when a reset replaced the key, or null for the key the host presents now. */
  replacedAt: number | null;
}

export type SessionState = 'connecting' | 'connected' | 'closed' | 'error';

export type SessionEvent =
  | { sessionId: string; kind: 'output'; dataB64: string }
  | { sessionId: string; kind: 'state'; state: SessionState; code: string | null };

/** The Tauri event name the Rust side emits session events on. */
export const SESSION_EVENT = 'betterm://session-event';

/** The Tauri event the shell sends when auto-lock has locked the vault. It carries no data. */
export const VAULT_LOCKED_EVENT = 'betterm://vault-locked';

/** The backend commands, with the JavaScript names the UI calls them by. */
export interface BettermApi {
  listHosts(): Promise<HostView[]>;
  addHost(input: HostInput): Promise<HostView>;
  /** Changes a saved host. With input.auth null the stored secret is kept. */
  updateHost(hostId: string, input: HostInput): Promise<HostView>;
  removeHost(hostId: string): Promise<void>;
  /** Adds the hosts of an OpenSSH config file that are new. A null path means ~/.ssh/config of the local user. */
  importSshConfig(path: string | null): Promise<ImportResult>;
  connect(hostId: string, trustHostKey: boolean, cols: number, rows: number): Promise<string>;
  sessionWrite(sessionId: string, dataB64: string): Promise<void>;
  sessionResize(sessionId: string, cols: number, rows: number): Promise<void>;
  sessionClose(sessionId: string): Promise<void>;
  /** Opens a separate SSH connection with the stored credentials of the host and its SFTP subsystem. */
  sftpOpen(hostId: string, trustHostKey: boolean): Promise<string>;
  sftpHome(sftpId: string): Promise<string>;
  sftpList(sftpId: string, path: string): Promise<SftpEntry[]>;
  sftpDownload(sftpId: string, remotePath: string, localPath: string): Promise<void>;
  sftpUpload(sftpId: string, localPath: string, remotePath: string): Promise<void>;
  sftpMkdir(sftpId: string, path: string): Promise<void>;
  sftpRemove(sftpId: string, path: string, isDir: boolean): Promise<void>;
  sftpRename(sftpId: string, fromPath: string, toPath: string): Promise<void>;
  sftpClose(sftpId: string): Promise<void>;
  /** Reports whether the vault is absent, locked or unlocked. The first screen follows it. */
  vaultStatus(): Promise<VaultStatus>;
  /** Creates the vault. The recovery code comes back once, and the caller must show it before it is dropped. */
  createVault(password: string): Promise<RecoveryCodeView>;
  /** Opens the vault with the master password. Fails with wrong-password when the password does not open it. */
  unlockVault(password: string): Promise<void>;
  /** Locks the vault and drops its keys from memory. */
  lockVault(): Promise<void>;
  /** Opens the vault with a recovery code and sets a new master password. The code is not changed. */
  restoreVault(recoveryCode: string, newPassword: string): Promise<void>;
  /** The sync folder of this device, or `null` when none is set. The path is local state and is not logged. */
  getSyncFolder(): Promise<string | null>;
  /** The outcome of the last automatic sync pass, or `null` when none has run since the app started. */
  getSyncStatus(): Promise<SyncStatusView | null>;
  /** Sets the sync folder of this device. The folder need not be reachable now. */
  setSyncFolder(path: string): Promise<void>;
  /** Runs one sync pass against the sync folder. Fails with `unreachable` when no folder is set or it cannot be read. */
  syncNow(): Promise<SyncPassView>;
  /** Joins the vault from the sync folder with the recovery code, and sets a new master password. */
  joinFromSyncFolder(recoveryCode: string, newPassword: string): Promise<void>;
  /** Restores this device's vault from the sync folder with the recovery code, and sets a new master password. */
  restoreFromSyncFolder(recoveryCode: string, newPassword: string): Promise<void>;
  /** Lists the stored host keys, current and replaced. The list is empty while the vault is locked or absent. */
  listKnownHosts(): Promise<KnownHostView[]>;
  /** Archives the current key of a stored record, so the next connection to its host asks for the key again. */
  resetKnownHost(knownId: string): Promise<void>;
  /** Deletes a stored record. Deleting the current key makes the next connection to its host ask for trust again. */
  removeKnownHost(knownId: string): Promise<void>;
  /** Reports that the user is active, which restarts the auto-lock count. The UI sends it at most every few seconds. */
  reportActivity(): Promise<void>;
  /** Subscribes to the event the shell sends when auto-lock locks the vault. Returns the function that unsubscribes. */
  onVaultLocked(handler: () => void): () => void;
  /** Subscribes to session events. Returns the function that unsubscribes. */
  onSessionEvent(handler: (event: SessionEvent) => void): () => void;
  /** Subscribes to the outcome of each automatic sync pass. Returns the function that unsubscribes. */
  onSyncStatus(handler: (status: SyncStatusView) => void): () => void;
}
