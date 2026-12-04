// The host list of the shell. It loads once, when the shell mounts. After that the list changes only through the add,
// edit and remove actions in useHostActions, which the shell performs itself.
import { useCallback, useEffect, useState } from 'react';
import { toCoreError } from '../api/errors';
import type { BettermApi, HostView } from '../api/types';

export function useHostList(api: BettermApi) {
  const [hosts, setHosts] = useState<HostView[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const reloadHosts = useCallback(async () => {
    try {
      setHosts(await api.listHosts());
      setLoadError(null);
    } catch (thrown) {
      setLoadError(toCoreError(thrown).code);
    }
  }, [api]);
  // Hosts load when the shell mounts, and again after a fork is chosen (a fork makes the list fail until then). The list
  // otherwise changes only through add and remove, which the shell performs itself.
  useEffect(() => {
    void reloadHosts();
  }, [reloadHosts]);
  return { hosts, setHosts, loadError, reloadHosts };
}
