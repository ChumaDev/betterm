// The sessions methods of the mock backend.
import { decodeBase64 } from '../base64';
import { CoreErrorException } from '../errors';
import type { BettermApi } from '../types';
import type { MockHelpers } from './helpers';
import type { MockState } from './state';
import type { MockSession } from './types';

export function sessionsMethods(state: MockState, helpers: MockHelpers): Pick<BettermApi, 'connect' | 'sessionWrite' | 'sessionResize' | 'sessionClose' | 'onSessionEvent'> {
  const { sessions, listeners, failAuth, latencyMs } = state;
  const { output, setState, requireUnlocked, requireHost, requireSession, checkHostKey, prompt, shellInput } = helpers;
  return {
    async connect(hostId, trustHostKey, cols, rows) {
      requireUnlocked();
      const host = requireHost(hostId);
      checkHostKey(host, trustHostKey);

      state.counters.session += 1;
      const session: MockSession = {
        id: `mock-session-${state.counters.session}`,
        hostId,
        state: 'connecting',
        cols,
        rows,
        line: '',
        escaping: false,
      };
      sessions.set(session.id, session);

      setTimeout(() => {
        if (session.state !== 'connecting') return;
        setState(session, 'connecting', null);
        output(session, `Connecting to ${host.view.name}...\r\n`);
      }, 0);

      setTimeout(() => {
        if (session.state !== 'connecting') return;
        if (!host.hasCredential || failAuth.has(hostId)) {
          output(session, 'Authentication failed.\r\n');
          setState(session, 'error', 'auth-failed');
          return;
        }
        output(session, `Connected as ${host.view.username}.\r\n`);
        setState(session, 'connected', null);
        output(session, prompt(host));
      }, latencyMs);

      return session.id;
    },
    async sessionWrite(sessionId, dataB64) {
      const session = requireSession(sessionId);
      if (session.state === 'closed' || session.state === 'error') {
        throw new CoreErrorException('session-closed', null);
      }
      if (session.state !== 'connected') return;
      const host = requireHost(session.hostId);
      shellInput(session, host, decodeBase64(dataB64));
    },
    async sessionResize(sessionId, cols, rows) {
      const session = requireSession(sessionId);
      session.cols = cols;
      session.rows = rows;
    },
    async sessionClose(sessionId) {
      const session = requireSession(sessionId);
      if (session.state !== 'closed') setState(session, 'closed', null);
    },
    onSessionEvent(handler) {
      listeners.add(handler);
      return () => {
        listeners.delete(handler);
      };
    },
  };
}
