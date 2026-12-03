// The activity and auto-lock methods of the mock backend (docs/DESIGN.md section 5.15). The mock has no timer and never
// locks by itself, so the lock event is never delivered here. A test that needs it wraps `onVaultLocked` and calls the
// handler it captured.
import type { BettermApi } from '../types';

export function activityMethods(): Pick<BettermApi, 'reportActivity' | 'onVaultLocked'> {
  return {
    async reportActivity() {
      // The mock has no auto-lock count to restart, so a report changes nothing.
    },
    onVaultLocked() {
      return () => undefined;
    },
  };
}
