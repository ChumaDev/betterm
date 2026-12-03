// The mock backend keeps a Quick connect target in memory, as the core does: it is never in the host list, a discard
// forgets it, a lock forgets every staged target, and the target is forgotten when its connection ends (ARCHITECTURE
// section 4, betterm-core).
import { describe, expect, it } from 'vitest';
import { createMockBackend } from '../src/api/mock';
import { MOCK_VAULT_PASSWORD } from '../src/api/mock/state';
import type { HostInput, SessionEvent } from '../src/api/types';

const TARGET: HostInput = {
  name: 'deploy@10.0.4.11',
  group: null,
  hostname: '10.0.4.11',
  port: 22,
  username: 'deploy',
  tags: [],
  auth: { kind: 'password', password: 'stand-in' },
};

const pause = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

/** The state events of one session, in the order the mock sent them. */
function stateEvents(events: SessionEvent[], sessionId: string): Extract<SessionEvent, { kind: 'state' }>[] {
  return events.filter(
    (event): event is Extract<SessionEvent, { kind: 'state' }> => event.kind === 'state' && event.sessionId === sessionId,
  );
}

describe('the mock backend stages Quick connect targets in memory', () => {
  it('keeps a staged target out of the host list and forgets it on discard', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const before = (await api.listHosts()).length;
    const staged = await api.stageQuickConnect(TARGET);
    expect(staged.authKind).toBe('password');
    expect((await api.listHosts()).length).toBe(before);

    await api.discardQuickConnect(staged.id);
    // A repeated discard does nothing, and the target can no longer be connected.
    await api.discardQuickConnect(staged.id);
    await expect(api.connect(staged.id, true, 80, 24)).rejects.toMatchObject({ code: 'not-found' });
  });

  it('forgets every staged target when the vault locks', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const staged = await api.stageQuickConnect(TARGET);
    await api.lockVault();
    await api.unlockVault(MOCK_VAULT_PASSWORD);
    await expect(api.connect(staged.id, true, 80, 24)).rejects.toMatchObject({ code: 'not-found' });
  });

  it('refuses a target with a group, tags or a key login, as the core does', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    await expect(api.stageQuickConnect({ ...TARGET, group: 'lab' })).rejects.toMatchObject({ code: 'invalid-input' });
    await expect(api.stageQuickConnect({ ...TARGET, tags: ['ops'] })).rejects.toMatchObject({ code: 'invalid-input' });
    await expect(
      api.stageQuickConnect({ ...TARGET, auth: { kind: 'key', keyPem: 'unused', passphrase: null } }),
    ).rejects.toMatchObject({ code: 'invalid-input' });
  });

  it('accepts an empty password for a staged target, as the core does', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const staged = await api.stageQuickConnect({ ...TARGET, auth: { kind: 'password', password: '' } });
    expect(staged.authKind).toBe('password');
  });

  it('forgets a target once its connection opens, and the open session still takes input', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const staged = await api.stageQuickConnect(TARGET);
    const events: SessionEvent[] = [];
    api.onSessionEvent((event) => events.push(event));
    const sessionId = await api.connect(staged.id, true, 80, 24);
    await pause(5);
    expect(stateEvents(events, sessionId).at(-1)?.state).toBe('connected');
    await expect(api.connect(staged.id, true, 80, 24)).rejects.toMatchObject({ code: 'not-found' });
    await expect(api.sessionWrite(sessionId, btoa('\r'))).resolves.toBeUndefined();
  });

  it('cancels a connection to a target that is discarded while it is still connecting', async () => {
    const api = createMockBackend({ latencyMs: 20 });
    const staged = await api.stageQuickConnect(TARGET);
    const events: SessionEvent[] = [];
    api.onSessionEvent((event) => events.push(event));
    const attempt = api.connect(staged.id, true, 80, 24);
    await api.discardQuickConnect(staged.id);
    const sessionId = await attempt;
    const states = stateEvents(events, sessionId);
    expect(states.at(-1)).toMatchObject({ state: 'error', code: 'not-found' });
    expect(states.some((event) => event.state === 'connected')).toBe(false);
  });

  it('ends a connection still connecting with vault-locked when the vault locks', async () => {
    const api = createMockBackend({ latencyMs: 20 });
    const [saved] = await api.listHosts();
    const events: SessionEvent[] = [];
    api.onSessionEvent((event) => events.push(event));
    const attempt = api.connect(saved.id, true, 80, 24);
    await api.lockVault();
    const sessionId = await attempt;
    expect(stateEvents(events, sessionId).at(-1)).toMatchObject({ state: 'error', code: 'vault-locked' });
  });

  it('returns a connect only after its connection has opened, so a discard after it cancels nothing', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const staged = await api.stageQuickConnect(TARGET);
    const events: SessionEvent[] = [];
    api.onSessionEvent((event) => events.push(event));
    const sessionId = await api.connect(staged.id, true, 80, 24);
    await api.discardQuickConnect(staged.id);
    expect(stateEvents(events, sessionId).at(-1)?.state).toBe('connected');
  });

  it('refuses to edit, remove or open SFTP for a staged target, as the core does', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const staged = await api.stageQuickConnect(TARGET);
    await expect(api.updateHost(staged.id, TARGET)).rejects.toMatchObject({ code: 'not-found' });
    await expect(api.removeHost(staged.id)).rejects.toMatchObject({ code: 'not-found' });
    await expect(api.sftpOpen(staged.id, true)).rejects.toMatchObject({ code: 'not-found' });
  });
});
