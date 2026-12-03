// Session events from the backend. Output goes to the terminal buffer of its session, and every other event goes to the
// tab reducer. The subscription lasts as long as the shell is mounted.
import { useEffect } from 'react';
import { decodeBase64 } from '../api/base64';
import type { SessionEvent } from '../api/types';
import type { ShellState } from './types';

export function useSessionEvents({ api, io, dispatch }: Pick<ShellState, 'api' | 'io' | 'dispatch'>): void {
  useEffect(
    () =>
      api.onSessionEvent((event: SessionEvent) => {
        if (event.kind === 'output') {
          io.push(event.sessionId, decodeBase64(event.dataB64));
          dispatch({ type: 'activity', sessionId: event.sessionId });
        } else {
          dispatch({ type: 'sessionState', sessionId: event.sessionId, state: event.state, code: event.code, at: Date.now() });
        }
      }),
    [api, io],
  );
}
