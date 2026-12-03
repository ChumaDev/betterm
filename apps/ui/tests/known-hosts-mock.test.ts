// The Known hosts methods of the mock backend and the helpers the screen uses. A reset or a remove changes what the next
// connection asks, as the core does (docs/DESIGN.md sections 5.8 and 5.13).
import { describe, expect, it } from 'vitest';
import { createMockBackend } from '../src/api/mock';
import type { BettermApi, KnownHostView } from '../src/api/types';
import { formatSavedDate, middleTruncate, namesHost } from '../src/components/knownHostFormat';

/** A current record and the demo host it belongs to. */
async function currentRecordAndHost(api: BettermApi): Promise<{ record: KnownHostView; hostId: string }> {
  const record = (await api.listKnownHosts()).find((known) => known.replacedAt === null);
  if (!record) throw new Error('the demo data stores a current key');
  const host = (await api.listHosts()).find((candidate) => candidate.hostname === record.hostname);
  if (!host) throw new Error('the stored key belongs to a demo host');
  return { record, hostId: host.id };
}

describe('mock Known hosts', () => {
  it('lists nothing while the vault is locked or absent, as the core does', async () => {
    expect(await createMockBackend({ vault: 'locked' }).listKnownHosts()).toEqual([]);
    expect(await createMockBackend({ vault: 'absent' }).listKnownHosts()).toEqual([]);
  });

  it('a trusted demo host connects, and a reset makes its next connection ask for trust again', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { record, hostId } = await currentRecordAndHost(api);
    await api.sessionClose(await api.connect(hostId, false, 80, 24));
    await api.resetKnownHost(record.id);
    await expect(api.connect(hostId, false, 80, 24)).rejects.toMatchObject({ code: 'host-key-unknown' });
  });

  it('trusting again after a reset keeps the replaced record and adds a current one', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { record, hostId } = await currentRecordAndHost(api);
    await api.resetKnownHost(record.id);
    await api.sessionClose(await api.connect(hostId, true, 80, 24));
    const sameHost = (await api.listKnownHosts()).filter(
      (known) => known.hostname === record.hostname && known.port === record.port,
    );
    expect(sameHost.map((known) => known.replacedAt === null).sort()).toEqual([false, true]);
  });

  it('a reset of a key that is already replaced is not found', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { record } = await currentRecordAndHost(api);
    await api.resetKnownHost(record.id);
    await expect(api.resetKnownHost(record.id)).rejects.toMatchObject({ code: 'not-found' });
  });

  it('removing the current record makes the next connection ask for trust again', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    const { record, hostId } = await currentRecordAndHost(api);
    await api.removeKnownHost(record.id);
    await expect(api.connect(hostId, false, 80, 24)).rejects.toMatchObject({ code: 'host-key-unknown' });
  });

  it('a changed key stays on record as the stored key, and the connection is still blocked', async () => {
    const seeded = createMockBackend({ latencyMs: 0 });
    const { hostId } = await currentRecordAndHost(seeded);
    const api = createMockBackend({ latencyMs: 0, changedKeyHostIds: [hostId] });
    const host = (await api.listHosts()).find((candidate) => candidate.id === hostId);
    const stored = (await api.listKnownHosts()).filter((known) => known.hostname === host?.hostname);
    expect(stored.length).toBe(1);
    await expect(api.connect(hostId, true, 80, 24)).rejects.toMatchObject({ code: 'host-key-changed' });
  });

  it('an unknown record id is not found, for reset and for remove', async () => {
    const api = createMockBackend({ latencyMs: 0 });
    await expect(api.resetKnownHost('no-such-record')).rejects.toMatchObject({ code: 'not-found' });
    await expect(api.removeKnownHost('no-such-record')).rejects.toMatchObject({ code: 'not-found' });
  });

  it('reset and remove need an unlocked vault', async () => {
    const api = createMockBackend({ latencyMs: 0, vault: 'locked' });
    await expect(api.resetKnownHost('any')).rejects.toMatchObject({ code: 'vault-locked' });
    await expect(api.removeKnownHost('any')).rejects.toMatchObject({ code: 'vault-locked' });
  });
});

describe('knownHostFormat', () => {
  it('keeps short text whole and shortens long text in the middle to the length asked for', () => {
    expect(middleTruncate('SHA256:abc', 28)).toBe('SHA256:abc');
    const shortened = middleTruncate('0123456789ABCDEF', 9);
    expect(shortened).toBe('0123…CDEF');
    expect(shortened.length).toBe(9);
  });

  it('matches a typed host name without case or surrounding spaces, and rejects anything else', () => {
    expect(namesHost(' Router ', 'router')).toBe(true);
    expect(namesHost('router.lan', 'router')).toBe(false);
    expect(namesHost('', 'router')).toBe(false);
  });

  it('formats a saved time as a date in the locale', () => {
    // Noon UTC keeps the day the same in every time zone from UTC-11 to UTC+11.
    const noonUtc = Date.UTC(2026, 10, 26, 12) / 1000;
    expect(formatSavedDate(noonUtc, 'en-US')).toContain('2026');
  });
});
