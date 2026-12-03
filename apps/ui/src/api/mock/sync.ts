// The sync methods of the mock backend. The mock writes no folder and reads none: there is no second device to sync with.
// It keeps the folder path the page set, and it answers the same codes as the shell. A pass with a folder set reports
// nothing moved, and joining from a folder is not available in the browser, so it answers `not-implemented`.
import { CoreErrorException } from '../errors';
import type { BettermApi, SyncPassView } from '../types';
import type { MockHelpers } from './helpers';
import type { MockState } from './state';

export function syncMethods(
  _state: MockState,
  helpers: MockHelpers,
): Pick<
  BettermApi,
  'getSyncFolder' | 'getSyncStatus' | 'onSyncStatus' | 'setSyncFolder' | 'syncNow' | 'joinFromSyncFolder' | 'restoreFromSyncFolder'
> {
  const { requireUnlocked } = helpers;
  let folder: string | null = null;
  return {
    async getSyncFolder() {
      return folder;
    },
    async getSyncStatus() {
      // The mock runs no automatic pass, so there is never a status to show.
      return null;
    },
    onSyncStatus() {
      // No automatic pass runs in the mock, so no status is ever sent.
      return () => undefined;
    },
    async setSyncFolder(path) {
      if (path.trim() === '') throw new CoreErrorException('invalid-input', null);
      folder = path;
    },
    async syncNow() {
      // The core looks for the folder first, then needs the vault open, so the order of the two checks is the same here.
      if (folder === null) throw new CoreErrorException('unreachable', null);
      requireUnlocked();
      const view: SyncPassView = {
        recordsPushed: 0,
        recordsPulled: 0,
        recordsRefused: 0,
        recordsPending: 0,
        headerSelected: true,
      };
      return view;
    },
    async joinFromSyncFolder() {
      // A join is for a profile with no vault yet, so it does not require one.
      throw new CoreErrorException('not-implemented', null);
    },
    async restoreFromSyncFolder() {
      // The core reads the folder before it looks at the code, so a missing folder is unreachable first.
      if (folder === null) throw new CoreErrorException('unreachable', null);
      throw new CoreErrorException('not-implemented', null);
    },
  };
}
