import { describe, expect, it, vi } from 'vitest';
import { decodeBase64, encodeTextBase64 } from '../src/api/base64';
import { CoreErrorException } from '../src/api/errors';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi, HostInput, SessionEvent } from '../src/api/types';

const PI_NAS = 'demo-pi-nas';
const API_01 = 'demo-api-01';
const BUILD_01 = 'demo-build-01';

function recordEvents(api: BettermApi): { events: SessionEvent[]; stop: () => void } {
  const events: SessionEvent[] = [];
  const stop = api.onSessionEvent((event) => events.push(event));
  return { events, stop };
}

function outputOf(events: SessionEvent[], sessionId: string): string {
  return events
    .filter((event) => event.kind === 'output' && event.sessionId === sessionId)
    .map((event) => (event.kind === 'output' ? new TextDecoder().decode(decodeBase64(event.dataB64)) : ''))
    .join('');
}

function stateOf(events: SessionEvent[], sessionId: string) {
  return events.filter((event) => event.kind === 'state' && event.sessionId === sessionId);
}

async function expectCoreError(promise: Promise<unknown>, code: string): Promise<CoreErrorException> {
  const error = await promise.then(
    () => {
      throw new Error('expected a rejection');
    },
    (thrown: unknown) => thrown,
  );
  expect(error).toBeInstanceOf(CoreErrorException);
  expect((error as CoreErrorException).code).toBe(code);
  return error as CoreErrorException;
}

const VALID_PASSWORD_INPUT: HostInput = {
  name: 'lab-box',
  group: null,
  hostname: '10.0.9.9',
  port: 22,
  username: 'ops',
  tags: ['lab'],
  auth: { kind: 'password', password: 'throwaway-test-value' },
};

describe('mock backend host list', () => {
  it('lists the three demo hosts in the contract shape', async () => {
    const api = createMockBackend();
    const hosts = await api.listHosts();
    expect(hosts.map((host) => host.name)).toEqual(['api-01', 'pi-nas', 'build-01']);
    expect(Object.keys(hosts[0] ?? {}).sort()).toEqual(
      ['authKind', 'group', 'hostname', 'id', 'name', 'port', 'tags', 'username'].sort(),
    );
  });

  it('returns copies, so a caller cannot change the stored host', async () => {
    const api = createMockBackend();
    const [first] = await api.listHosts();
    if (first) first.tags.push('changed');
    const again = await api.listHosts();
    expect(again[0]?.tags).toEqual(['web']);
  });

  it('adds a host and keeps no secret in the returned view', async () => {
    const api = createMockBackend();
    const view = await api.addHost(VALID_PASSWORD_INPUT);
    expect(view.name).toBe('lab-box');
    expect(view.authKind).toBe('password');
    expect(JSON.stringify(view)).not.toContain('throwaway-test-value');
    expect((await api.listHosts()).map((host) => host.id)).toContain(view.id);
  });

  it('rejects invalid input with invalid-input and adds nothing', async () => {
    const api = createMockBackend();
    await expectCoreError(api.addHost({ ...VALID_PASSWORD_INPUT, port: 70000 }), 'invalid-input');
    await expectCoreError(
      api.addHost({ ...VALID_PASSWORD_INPUT, auth: { kind: 'password', password: '' } }),
      'invalid-input',
    );
    await expectCoreError(
      api.addHost({
        ...VALID_PASSWORD_INPUT,
        auth: { kind: 'key', keyPem: 'not a key', passphrase: null },
      }),
      'invalid-input',
    );
    expect(await api.listHosts()).toHaveLength(3);
  });

  it('removes a host, and a later connect reports not-found', async () => {
    const api = createMockBackend();
    await api.removeHost(BUILD_01);
    await expectCoreError(api.connect(BUILD_01, false, 80, 24), 'not-found');
  });
});

describe('mock backend host-key flow', () => {
  it('asks for trust on an unknown key, and connects after trust', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { events } = recordEvents(api);

    const error = await expectCoreError(api.connect(PI_NAS, false, 80, 24), 'host-key-unknown');
    expect(error.detail).toBe('SHA256:mock-demo-pi-nas');
    expect(error.message).not.toContain('SHA256');

    const sessionId = await api.connect(PI_NAS, true, 80, 24);
    await vi.waitFor(() => expect(stateOf(events, sessionId).at(-1)?.kind).toBe('state'));
    await vi.waitFor(() => {
      const last = stateOf(events, sessionId).at(-1);
      expect(last && last.kind === 'state' && last.state).toBe('connected');
    });
  });

  it('remembers a trusted key, so the next connect needs no prompt', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    await api.connect(PI_NAS, true, 80, 24);
    await expect(api.connect(PI_NAS, false, 80, 24)).resolves.toEqual(expect.any(String));
  });

  it('never accepts a changed key, even with trust', async () => {
    const api = createMockBackend({ latencyMs: 0, changedKeyHostIds: [API_01] });
    const error = await expectCoreError(api.connect(API_01, true, 80, 24), 'host-key-changed');
    expect(error.detail).toBe('SHA256:mock-demo-api-01');
  });

  it('reports auth-failed as a session error state', async () => {
    const api = createMockBackend({ latencyMs: 0, failAuthHostIds: [BUILD_01] });
    const { events } = recordEvents(api);
    const sessionId = await api.connect(BUILD_01, false, 80, 24);
    await vi.waitFor(() => {
      const last = stateOf(events, sessionId).at(-1);
      expect(last).toEqual({ sessionId, kind: 'state', state: 'error', code: 'auth-failed' });
    });
  });
});

describe('mock backend shell', () => {
  async function connectedSession(api: BettermApi) {
    const { events } = recordEvents(api);
    const sessionId = await api.connect(API_01, false, 80, 24);
    await vi.waitFor(() => {
      const last = stateOf(events, sessionId).at(-1);
      expect(last && last.kind === 'state' && last.state).toBe('connected');
    });
    return { sessionId, events };
  }

  it('echoes typed input and prints a prompt after a line', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { sessionId, events } = await connectedSession(api);
    await api.sessionWrite(sessionId, encodeTextBase64('uptime\r'));
    const output = outputOf(events, sessionId);
    expect(output).toContain('uptime');
    expect(output).toContain('uptime: fake shell, nothing runs here');
    expect(output.endsWith('deploy@api-01:~$ ')).toBe(true);
  });

  it('handles backspace and Ctrl C, and skips escape sequences such as arrow keys', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { sessionId, events } = await connectedSession(api);
    await api.sessionWrite(sessionId, encodeTextBase64('ab\x7f\x1b[A\x03'));
    const output = outputOf(events, sessionId);
    expect(output).toContain('\b \b');
    expect(output).toContain('^C');
    expect(output).not.toContain('[A');
  });

  it('closes on exit, and a later write reports session-closed', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { sessionId, events } = await connectedSession(api);
    await api.sessionWrite(sessionId, encodeTextBase64('exit\r'));
    expect(stateOf(events, sessionId).at(-1)).toEqual({ sessionId, kind: 'state', state: 'closed', code: null });
    await expectCoreError(api.sessionWrite(sessionId, encodeTextBase64('x')), 'session-closed');
  });

  it('reports not-found for an unknown session', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    await expectCoreError(api.sessionWrite('nope', encodeTextBase64('x')), 'not-found');
    await expectCoreError(api.sessionResize('nope', 80, 24), 'not-found');
    await expectCoreError(api.sessionClose('nope'), 'not-found');
  });

  it('stops sending events to a listener that unsubscribed', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { events, stop } = recordEvents(api);
    stop();
    await api.connect(API_01, false, 80, 24).catch(() => undefined);
    await api.connect(PI_NAS, true, 80, 24);
    await new Promise((resolve) => setTimeout(resolve, 5));
    expect(events).toHaveLength(0);
  });
});
