// Locks the vault from the shell (docs/DESIGN.md section 5.3). The open sessions are closed first, because the lock clears
// the tabs that own them, and a session with no tab could not be closed later. Then the gate locks the vault and unmounts
// the shell. If the backend refuses the lock, the shell stays open and says why.
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import type { ShellState } from './types';

export function useLockNow(shell: ShellState): () => Promise<void> {
  const { api, t, onLock, tabsRef, lockingRef, setNotice } = shell;

  async function lockNow() {
    if (!onLock || lockingRef.current) return;
    lockingRef.current = true;
    const openSessions = tabsRef.current.tabs.flatMap((tab) =>
      tab.sessionId !== null && tab.status !== 'closed' ? [tab.sessionId] : [],
    );
    await Promise.all(openSessions.map((sessionId) => api.sessionClose(sessionId).catch(() => undefined)));
    try {
      await onLock();
    } catch (thrown) {
      lockingRef.current = false;
      setNotice(failureText(t, toCoreError(thrown).code, ''));
    }
  }

  return lockNow;
}
