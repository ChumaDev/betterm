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
