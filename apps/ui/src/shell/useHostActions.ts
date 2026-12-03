// The host actions of the shell: saving a new or edited host, importing the OpenSSH config, and removing a host. Each one
// updates the host list, and a failure is shown on the notice line.
import { toCoreError } from '../api/errors';
import type { HostView } from '../api/types';
import { failureText } from '../i18n/failure';
import type { ShellState } from './types';

export interface HostActions {
  hostSaved: (host: HostView) => void;
  importHosts: () => Promise<void>;
  removeHost: (host: HostView) => Promise<void>;
}

export function useHostActions(shell: ShellState): HostActions {
  const { api, t, setHosts, setDialog, setNotice } = shell;

  /** Called with a new host or an edited one. An edit replaces the host in the list, and an add appends it. */
  function hostSaved(host: HostView) {
    setHosts((existing) =>
      existing.some((item) => item.id === host.id)
        ? existing.map((item) => (item.id === host.id ? host : item))
        : [...existing, host],
    );
    setDialog(null);
  }

  /**
   * Imports the hosts of the local OpenSSH config. The backend adds only the new ones, so the list gains the imported
   * hosts and nothing it had is replaced. The result dialog then says what happened.
   */
  async function importHosts() {
    try {
      const result = await api.importSshConfig(null);
      setHosts((existing) => [
        ...existing,
        ...result.imported.filter((host) => !existing.some((item) => item.id === host.id)),
      ]);
      setDialog({ kind: 'import-result', result });
    } catch (thrown) {
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    }
  }

  async function removeHost(host: HostView) {
    setDialog(null);
    try {
      await api.removeHost(host.id);
      setHosts((existing) => existing.filter((item) => item.id !== host.id));
    } catch (thrown) {
      setNotice(failureText(t, toCoreError(thrown).code, host.name));
    }
  }

  return { hostSaved, importHosts, removeHost };
}
