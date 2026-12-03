// The sftp methods of the mock backend.
import { CoreErrorException } from '../errors';
import type { BettermApi, SftpEntry } from '../types';
import type { MockHelpers } from './helpers';
import { MOCK_SFTP_HOME, basenameOf, isRestricted, normalizePath, parentOf } from './paths';
import type { MockState } from './state';

export function sftpMethods(state: MockState, helpers: MockHelpers): Pick<BettermApi, 'sftpOpen' | 'sftpHome' | 'sftpList' | 'sftpDownload' | 'sftpUpload' | 'sftpMkdir' | 'sftpRemove' | 'sftpRename' | 'sftpClose'> {
  const { sftpSessions, tree, failAuth } = state;
  const { requireUnlocked, requireStoredHost, checkHostKey, record, requireSftp, requireNode, requireParentDir } = helpers;
  return {
    async sftpOpen(hostId, trustHostKey) {
      requireUnlocked();
      // A staged Quick connect target has no SFTP session, as the core refuses it.
      const host = requireStoredHost(hostId);
      checkHostKey(host, trustHostKey);
      if (!host.hasCredential || failAuth.has(hostId)) {
        throw new CoreErrorException('auth-failed', null);
      }
      state.counters.sftp += 1;
      const sftpId = `mock-sftp-${state.counters.sftp}`;
      sftpSessions.set(sftpId, { hostId, open: true });
      record({ op: 'open' });
      return sftpId;
    },
    async sftpHome(sftpId) {
      requireSftp(sftpId);
      record({ op: 'home' });
      return MOCK_SFTP_HOME;
    },
    async sftpList(sftpId, path) {
      requireSftp(sftpId);
      const target = normalizePath(path);
      record({ op: 'list', path: target });
      const node = requireNode(target);
      if (node.kind !== 'dir') throw new CoreErrorException('sftp-failed', null);
      if (isRestricted(target)) throw new CoreErrorException('permission-denied', null);
      const entries: SftpEntry[] = [];
      for (const [key, child] of tree) {
        if (key === '/' || parentOf(key) !== target) continue;
        entries.push({
          name: basenameOf(key),
          path: key,
          kind: child.kind,
          size: child.size,
          modifiedMs: child.modifiedMs,
        });
      }
      return entries;
    },
    async sftpDownload(sftpId, remotePath, localPath) {
      requireSftp(sftpId);
      const target = normalizePath(remotePath);
      record({ op: 'download', path: target, localPath });
      const node = requireNode(target);
      if (node.kind !== 'file') throw new CoreErrorException('sftp-failed', null);
      if (isRestricted(target)) throw new CoreErrorException('permission-denied', null);
    },
    async sftpUpload(sftpId, localPath, remotePath) {
      requireSftp(sftpId);
      const target = normalizePath(remotePath);
      record({ op: 'upload', path: target, localPath });
      if (tree.has(target)) throw new CoreErrorException('path-exists', null);
      requireParentDir(target);
      // The mock never reads the local file. It only adds a file of a fixed size to the tree.
      tree.set(target, { kind: 'file', size: 1024, modifiedMs: Date.now() });
    },
    async sftpMkdir(sftpId, path) {
      requireSftp(sftpId);
      const target = normalizePath(path);
      record({ op: 'mkdir', path: target });
      if (target === '/') throw new CoreErrorException('invalid-path', null);
      if (tree.has(target)) throw new CoreErrorException('path-exists', null);
      requireParentDir(target);
      tree.set(target, { kind: 'dir', size: null, modifiedMs: Date.now() });
    },
    async sftpRemove(sftpId, path, isDir) {
      requireSftp(sftpId);
      const target = normalizePath(path);
      record({ op: 'remove', path: target, isDir });
      if (target === '/') throw new CoreErrorException('invalid-path', null);
      const node = requireNode(target);
      if (isRestricted(target)) throw new CoreErrorException('permission-denied', null);
      if ((node.kind === 'dir') !== isDir) throw new CoreErrorException('sftp-failed', null);
      for (const key of [...tree.keys()]) {
        if (key === target || key.startsWith(`${target}/`)) tree.delete(key);
      }
    },
    async sftpRename(sftpId, fromPath, toPath) {
      requireSftp(sftpId);
      const from = normalizePath(fromPath);
      const to = normalizePath(toPath);
      record({ op: 'rename', path: from, toPath: to });
      if (from === '/' || to === '/') throw new CoreErrorException('invalid-path', null);
      if (to === from || to.startsWith(`${from}/`)) throw new CoreErrorException('invalid-path', null);
      requireNode(from);
      if (isRestricted(from)) throw new CoreErrorException('permission-denied', null);
      if (tree.has(to)) throw new CoreErrorException('path-exists', null);
      requireParentDir(to);
      const moved = [...tree.keys()].filter((key) => key === from || key.startsWith(`${from}/`));
      for (const key of moved) {
        const node = tree.get(key);
        tree.delete(key);
        if (node) tree.set(to + key.slice(from.length), node);
      }
    },
    async sftpClose(sftpId) {
      const session = sftpSessions.get(sftpId);
      if (!session) throw new CoreErrorException('not-found', null);
      if (session.open) {
        session.open = false;
        record({ op: 'close' });
      }
    },
  };
}
