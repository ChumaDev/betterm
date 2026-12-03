// The session of the SFTP side panel (docs/DESIGN.md section 5.10). It opens an SSH connection to the host with the
// stored credentials, lists the folder the reducer targets, and runs the host-key steps. The host-key flow matches
// connect: an unknown key asks the user to trust it, and a changed key is blocked. The session closes when the panel
// unmounts, through the cleanup of the open effect.
import { useEffect, useReducer, useState } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { initialSftpState, sftpReducer } from '../state/sftp';

export function useSftpSession(hostId: string) {
  const api = useApi();
  const [state, dispatch] = useReducer(sftpReducer, initialSftpState);
  // Each attempt opens a new session. `trust` is set once the user has trusted an unknown host key.
  const [attempt, setAttempt] = useState({ trust: false, count: 0 });

  // Opening: sftp_open, then sftp_home. The cleanup closes a session that opened after the panel went away.
  useEffect(() => {
    let cancelled = false;
    let opened: string | null = null;
    dispatch({ type: 'opening' });
    void (async () => {
      try {
        const sftpId = await api.sftpOpen(hostId, attempt.trust);
        opened = sftpId;
        if (cancelled) {
          void api.sftpClose(sftpId).catch(() => undefined);
          return;
        }
        const home = await api.sftpHome(sftpId);
        if (cancelled) return;
        dispatch({ type: 'opened', sftpId, home });
      } catch (thrown) {
        if (cancelled) return;
        const error = toCoreError(thrown);
        if (error.code === 'host-key-unknown') {
          dispatch({ type: 'trust-needed', fingerprint: error.detail });
        } else if (error.code === 'host-key-changed') {
          dispatch({ type: 'blocked', fingerprint: error.detail });
        } else {
          dispatch({ type: 'open-failed', code: error.code });
        }
      }
    })();
    return () => {
      cancelled = true;
      if (opened !== null) void api.sftpClose(opened).catch(() => undefined);
    };
  }, [api, hostId, attempt]);

  // Listing: whenever the reducer sets a target folder, the panel loads it. A load that is overtaken by a newer target
  // is ignored, so the listing always matches the last folder asked for.
  const { sftpId, target } = state;
  useEffect(() => {
    if (state.phase !== 'ready' || sftpId === null || target === null) return;
    let stale = false;
    dispatch({ type: 'listing' });
    api.sftpList(sftpId, target).then(
      (entries) => {
        if (!stale) dispatch({ type: 'listed', path: target, entries });
      },
      (thrown: unknown) => {
        if (!stale) dispatch({ type: 'list-failed', code: toCoreError(thrown).code });
      },
    );
    return () => {
      stale = true;
    };
  }, [api, state.phase, sftpId, target]);

  const ready = state.phase === 'ready' && sftpId !== null;
  return {
    state,
    dispatch,
    /** Starts a new attempt. `trust` is true once the user has trusted an unknown host key. */
    reconnect: (trust: boolean) => setAttempt((current) => ({ trust, count: current.count + 1 })),
    /** True when the session is ready and no file operation runs, so an action may start. */
    canAct: ready && !state.busy,
    /** True once a folder has loaded, so there is a folder to act in. */
    hasFolder: state.path !== '',
  };
}
