// The number of forked items, for the banner at the top of the sidebar (docs/DESIGN.md section 5.14). It loads when the
// shell mounts, and again after each sync pass, since a pass can bring a fork in. A failed read keeps the last count, so
// the banner never shows a number the core did not give.
import { useCallback, useEffect, useState } from 'react';
import type { BettermApi } from '../api/types';

export function useForkCount(api: BettermApi) {
  const [forkCount, setForkCount] = useState(0);
  const reloadForks = useCallback(async () => {
    try {
      setForkCount((await api.listForks()).length);
    } catch {
      // The last count stays.
    }
  }, [api]);
  useEffect(() => {
    void reloadForks();
    return api.onSyncStatus(() => void reloadForks());
  }, [api, reloadForks]);
  return { forkCount, reloadForks };
}
