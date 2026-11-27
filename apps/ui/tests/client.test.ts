// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke, listen } = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));

import { CoreErrorException } from '../src/api/errors';
import { createTauriBackend, isTauriRuntime } from '../src/api/client';
import { SESSION_EVENT, type SessionEvent } from '../src/api/types';

type TauriWindow = Window & { __TAURI_INTERNALS__?: unknown };

describe('runtime detection', () => {
  afterEach(() => {
    delete (window as TauriWindow).__TAURI_INTERNALS__;
  });

  it('is false in a plain browser page', () => {
    expect(isTauriRuntime()).toBe(false);
  });

  it('is true when the Tauri global is present', () => {
    (window as TauriWindow).__TAURI_INTERNALS__ = {};
    expect(isTauriRuntime()).toBe(true);
  });
});

describe('Tauri backend', () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
  });

  it('calls the seven commands by their Rust names with camelCase arguments', async () => {
    invoke.mockResolvedValue(undefined);
    const api = createTauriBackend();

    await api.removeHost('h1');
    expect(invoke).toHaveBeenLastCalledWith('remove_host', { hostId: 'h1' });

    await api.connect('h1', true, 120, 36);
    expect(invoke).toHaveBeenLastCalledWith('connect', { hostId: 'h1', trustHostKey: true, cols: 120, rows: 36 });

    await api.sessionWrite('s1', 'bHM=');
    expect(invoke).toHaveBeenLastCalledWith('session_write', { sessionId: 's1', dataB64: 'bHM=' });

    await api.sessionResize('s1', 90, 30);
    expect(invoke).toHaveBeenLastCalledWith('session_resize', { sessionId: 's1', cols: 90, rows: 30 });

    await api.sessionClose('s1');
    expect(invoke).toHaveBeenLastCalledWith('session_close', { sessionId: 's1' });

    await api.listHosts();
    expect(invoke).toHaveBeenLastCalledWith('list_hosts', undefined);

    const input = {
      name: 'a',
      group: null,
      hostname: 'h',
      port: 22,
      username: 'u',
      tags: [],
      auth: { kind: 'password' as const, password: 'p' },
    };
    await api.addHost(input);
    expect(invoke).toHaveBeenLastCalledWith('add_host', { input });
  });

  it('turns a rejected command into a CoreErrorException with its code and detail', async () => {
    invoke.mockRejectedValueOnce({ code: 'host-key-unknown', detail: 'SHA256:example' });
    const api = createTauriBackend();
    const error = await api.connect('h1', false, 80, 24).catch((thrown: unknown) => thrown);
    expect(error).toBeInstanceOf(CoreErrorException);
    expect(error).toMatchObject({ code: 'host-key-unknown', detail: 'SHA256:example' });
  });

  it('maps an unrecognised rejection to the ui-unknown code', async () => {
    invoke.mockRejectedValueOnce('plain text failure');
    const api = createTauriBackend();
    const error = await api.listHosts().catch((thrown: unknown) => thrown);
    expect(error).toMatchObject({ code: 'ui-unknown', detail: null });
  });

  it('subscribes to the session event name and unsubscribes when asked', async () => {
    const unlisten = vi.fn();
    let handler: ((event: { payload: SessionEvent }) => void) | undefined;
    listen.mockImplementation(async (_name: string, callback: typeof handler) => {
      handler = callback;
      return unlisten;
    });
    const api = createTauriBackend();
    const received: SessionEvent[] = [];
    const stop = api.onSessionEvent((event) => received.push(event));

    await vi.waitFor(() => expect(listen).toHaveBeenCalledWith(SESSION_EVENT, expect.any(Function)));
    handler?.({ payload: { sessionId: 's1', kind: 'state', state: 'connected', code: null } });
    expect(received).toEqual([{ sessionId: 's1', kind: 'state', state: 'connected', code: null }]);

    await vi.waitFor(() => expect(unlisten).not.toHaveBeenCalled());
    stop();
    await vi.waitFor(() => expect(unlisten).toHaveBeenCalledTimes(1));
  });
});
