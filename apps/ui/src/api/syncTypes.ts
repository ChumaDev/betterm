// The sync types of the IPC contract (ADR 0011): the counts of one pass, and the status of an automatic pass. They hold no
// record, host name or path. `types.ts` re-exports them, so the rest of the UI imports them from there.
import type { CoreError } from './types';

export const SYNC_STATUS_EVENT = 'betterm://sync-status';

/** What one sync pass did, as the sync screen shows it. No record or host name is in it. */
export interface SyncPassView {
  recordsPushed: number;
  recordsPulled: number;
  recordsRefused: number;
  recordsPending: number;
  headerSelected: boolean;
}

/**
 * The outcome of one automatic sync pass. A pass that succeeded sets `pass`, and one that failed sets `error`. Neither holds
 * a record, a host name or a path.
 */
export interface SyncStatusView {
  pass: SyncPassView | null;
  error: CoreError | null;
}

/** The sync methods of the backend. BettermApi includes them, and the IPC names are the same as before. */
export interface BettermSyncApi {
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
  /** Subscribes to the outcome of each automatic sync pass. Returns the function that unsubscribes. */
  onSyncStatus(handler: (status: SyncStatusView) => void): () => void;
}
