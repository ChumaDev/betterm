// The browser mock's SFTP tree, its host-key rules and its call record. Nothing here touches a disk: the tree lives in
// memory, the uploads and downloads only record their names, and the calls go to an array the test owns.
import { describe, expect, it } from 'vitest';
import { CoreErrorException } from '../src/api/errors';
import { MOCK_SFTP_HOME, createMockBackend, type SftpCall } from '../src/api/mock';
import type { BettermApi, HostInput } from '../src/api/types';

const PI_NAS = 'demo-pi-nas';
const API_01 = 'demo-api-01';

async function codeOf(promise: Promise<unknown>): Promise<string> {
  const error = await promise.then(
    () => {
      throw new Error('expected a rejection');
    },
    (thrown: unknown) => thrown,
  );
  expect(error).toBeInstanceOf(CoreErrorException);
  return (error as CoreErrorException).code;
}

function backendWithCalls(): { api: BettermApi; calls: SftpCall[] } {
  const calls: SftpCall[] = [];
  return { api: createMockBackend({ latencyMs: 0, sftpCalls: calls }), calls };
}

describe('mock SFTP tree', () => {
  it('opens a session in the home folder and lists its entries with their kinds', async () => {
    const { api } = backendWithCalls();
    const sftpId = await api.sftpOpen(API_01, false);
    expect(await api.sftpHome(sftpId)).toBe(MOCK_SFTP_HOME);
    const entries = await api.sftpList(sftpId, MOCK_SFTP_HOME);
    // The mock does not order its listing: the panel sorts it, so the test compares the set.
    expect(entries.map((entry) => `${entry.kind}:${entry.name}`).sort()).toEqual([
      'dir:app',
      'dir:backups',
      'dir:logs',
      'file:README.md',
    ]);
    expect(entries.find((entry) => entry.name === 'README.md')).toMatchObject({
      path: `${MOCK_SFTP_HOME}/README.md`,
      size: 512,
    });
    expect(entries.find((entry) => entry.name === 'app')?.size).toBeNull();
  });

  it('creates, renames and removes folders, and moves what they hold', async () => {
    const { api } = backendWithCalls();
    const sftpId = await api.sftpOpen(API_01, false);
    await api.sftpMkdir(sftpId, `${MOCK_SFTP_HOME}/releases`);
    await api.sftpRename(sftpId, `${MOCK_SFTP_HOME}/app`, `${MOCK_SFTP_HOME}/application`);
    const names = (await api.sftpList(sftpId, MOCK_SFTP_HOME)).map((entry) => entry.name).sort();
    expect(names).toEqual(['README.md', 'application', 'backups', 'logs', 'releases']);
    expect((await api.sftpList(sftpId, `${MOCK_SFTP_HOME}/application`)).map((entry) => entry.name)).toEqual(['config.yml']);

    await api.sftpRemove(sftpId, `${MOCK_SFTP_HOME}/application`, true);
    expect((await api.sftpList(sftpId, MOCK_SFTP_HOME)).map((entry) => entry.name)).not.toContain('application');
    await expect(api.sftpList(sftpId, `${MOCK_SFTP_HOME}/application`)).rejects.toBeInstanceOf(CoreErrorException);
  });

  it('uploads and downloads by name only, and records each call', async () => {
    const { api, calls } = backendWithCalls();
    const sftpId = await api.sftpOpen(API_01, false);
    await api.sftpUpload(sftpId, 'sample-upload.txt', `${MOCK_SFTP_HOME}/sample-upload.txt`);
    expect((await api.sftpList(sftpId, MOCK_SFTP_HOME)).map((entry) => entry.name)).toContain('sample-upload.txt');
    await api.sftpDownload(sftpId, `${MOCK_SFTP_HOME}/README.md`, 'sample-download.txt');
    expect(calls).toContainEqual({ op: 'upload', path: `${MOCK_SFTP_HOME}/sample-upload.txt`, localPath: 'sample-upload.txt' });
    expect(calls).toContainEqual({ op: 'download', path: `${MOCK_SFTP_HOME}/README.md`, localPath: 'sample-download.txt' });
  });

  it('answers the codes the contract defines for each failure', async () => {
    const { api } = backendWithCalls();
    const sftpId = await api.sftpOpen(API_01, false);
    expect(await codeOf(api.sftpMkdir(sftpId, `${MOCK_SFTP_HOME}/app`))).toBe('path-exists');
    expect(await codeOf(api.sftpList(sftpId, 'relative/path'))).toBe('invalid-path');
    expect(await codeOf(api.sftpList(sftpId, '/root'))).toBe('permission-denied');
    expect(await codeOf(api.sftpList(sftpId, `${MOCK_SFTP_HOME}/README.md`))).toBe('sftp-failed');
    expect(await codeOf(api.sftpList(sftpId, `${MOCK_SFTP_HOME}/missing`))).toBe('not-found');
    expect(await codeOf(api.sftpRemove(sftpId, MOCK_SFTP_HOME, false))).toBe('sftp-failed');
  });

  it('refuses a call on a closed session with sftp-closed, and closing twice is harmless', async () => {
    const { api } = backendWithCalls();
    const sftpId = await api.sftpOpen(API_01, false);
    await api.sftpClose(sftpId);
    await api.sftpClose(sftpId);
    expect(await codeOf(api.sftpHome(sftpId))).toBe('sftp-closed');
    expect(await codeOf(api.sftpOpen('no-such-host', false))).toBe('not-found');
  });
});

describe('mock SFTP host-key rules', () => {
  it('asks to trust an unknown key, and opens once the user trusts it', async () => {
    const { api } = backendWithCalls();
    const error = await api.sftpOpen(PI_NAS, false).then(
      () => null,
      (thrown: unknown) => thrown as CoreErrorException,
    );
    expect(error?.code).toBe('host-key-unknown');
    expect(error?.detail).toBe('SHA256:mock-demo-pi-nas');
    await expect(api.sftpOpen(PI_NAS, true)).resolves.toEqual(expect.any(String));
  });

  it('shares the trust with connect, so a host trusted by one is trusted by the other', async () => {
    const { api } = backendWithCalls();
    await api.sftpOpen(PI_NAS, true);
    await expect(api.connect(PI_NAS, false, 80, 24)).resolves.toEqual(expect.any(String));
  });
});

describe('mock host editing and import', () => {
  const password: HostInput = {
    name: 'lab-box',
    group: null,
    hostname: '10.0.9.9',
    port: 22,
    username: 'ops',
    tags: ['Lab'],
    auth: { kind: 'password', password: 'throwaway-test-value' },
  };

  it('refuses a null credential on add_host, and keeps the stored secret on update_host', async () => {
    const { api } = backendWithCalls();
    expect(await codeOf(api.addHost({ ...password, auth: null }))).toBe('invalid-input');
    const created = await api.addHost(password);
    const updated = await api.updateHost(created.id, { ...password, name: 'lab-box-2', auth: null });
    expect(updated).toMatchObject({ name: 'lab-box-2', authKind: 'password' });
    expect(JSON.stringify(updated)).not.toContain('throwaway-test-value');
  });

  it('replaces the credential when update_host is given one, and validates it', async () => {
    const { api } = backendWithCalls();
    const created = await api.addHost(password);
    expect(await codeOf(api.updateHost(created.id, { ...password, auth: { kind: 'password', password: '' } }))).toBe(
      'invalid-input',
    );
    const keyed = await api.updateHost(created.id, {
      ...password,
      auth: { kind: 'key', keyPem: '-----BEGIN OPENSSH PRIVATE KEY-----\nx\n-----END OPENSSH PRIVATE KEY-----', passphrase: null },
    });
    expect(keyed.authKind).toBe('key');
  });

  it('reports not-found when the host to update is gone', async () => {
    const { api } = backendWithCalls();
    expect(await codeOf(api.updateHost('missing', { ...password, auth: null }))).toBe('not-found');
  });

  it('imports two new hosts and skips one that needs a passphrase, and never imports an alias twice', async () => {
    const { api } = backendWithCalls();
    const first = await api.importSshConfig(null);
    expect(first.imported.map((host) => host.name)).toEqual(['staging-web', 'db-replica']);
    expect(first.imported.every((host) => host.authKind === 'key')).toBe(true);
    expect(first.skipped).toEqual([{ alias: 'legacy-bastion', reason: 'passphrase-protected-key' }]);

    const names = (await api.listHosts()).map((host) => host.name);
    expect(names).toEqual(expect.arrayContaining(['staging-web', 'db-replica', 'api-01']));

    const second = await api.importSshConfig(null);
    expect(second.imported).toEqual([]);
    expect((await api.listHosts()).filter((host) => host.name === 'staging-web')).toHaveLength(1);
  });
});
