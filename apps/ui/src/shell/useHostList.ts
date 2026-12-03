// The host list of the shell. It loads once, when the shell mounts. After that the list changes only through the add,
// edit and remove actions in useHostActions, which the shell performs itself.
import { useEffect, useState } from 'react';
import { toCoreError } from '../api/errors';
import type { BettermApi, HostView } from '../api/types';

export function useHostList(api: BettermApi) {
  const [hosts, setHosts] = useState<HostView[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  // Hosts load once. The list then changes only through add and remove, which the shell performs itself.
  useEffect(() => {
    let active = true;
    api
      .listHosts()
      .then((list) => {
        if (active) setHosts(list);
      })
      .catch((thrown: unknown) => {
        if (active) setLoadError(toCoreError(thrown).code);
      });
    return () => {
      active = false;
    };
  }, [api]);
  return { hosts, setHosts, loadError };
}
