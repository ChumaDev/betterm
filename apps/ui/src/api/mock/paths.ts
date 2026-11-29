// The SFTP tree of the mock and the path rules of its folders.
import { CoreErrorException } from '../errors';
import { MOCK_MODIFIED_MS } from './data';
import type { MockNode } from './types';

export const MOCK_SFTP_HOME = '/home/deploy';

export function seedSftpTree(): Map<string, MockNode> {
  const tree = new Map<string, MockNode>();
  const dir = (path: string) => tree.set(path, { kind: 'dir', size: null, modifiedMs: MOCK_MODIFIED_MS });
  const file = (path: string, size: number) => tree.set(path, { kind: 'file', size, modifiedMs: MOCK_MODIFIED_MS });
  dir('/');
  dir('/home');
  dir(MOCK_SFTP_HOME);
  dir(`${MOCK_SFTP_HOME}/app`);
  file(`${MOCK_SFTP_HOME}/app/config.yml`, 2048);
  dir(`${MOCK_SFTP_HOME}/logs`);
  file(`${MOCK_SFTP_HOME}/logs/service.log`, 40960);
  dir(`${MOCK_SFTP_HOME}/backups`);
  file(`${MOCK_SFTP_HOME}/README.md`, 512);
  dir('/root');
  return tree;
}

/** The folder above a path, or null for the root. */
export function parentOf(path: string): string | null {
  if (path === '/') return null;
  const at = path.lastIndexOf('/');
  return at === 0 ? '/' : path.slice(0, at);
}

export function basenameOf(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1);
}

/** Returns the absolute form of a remote path. A relative path, or one with a dot segment, is invalid. */
export function normalizePath(raw: string): string {
  if (!raw.startsWith('/')) throw new CoreErrorException('invalid-path', null);
  const parts = raw.split('/').filter((part) => part !== '');
  if (parts.some((part) => part === '.' || part === '..')) throw new CoreErrorException('invalid-path', null);
  return `/${parts.join('/')}`;
}

/** The stand-in for a folder the account cannot read. */
export function isRestricted(path: string): boolean {
  return path === '/root' || path.startsWith('/root/');
}
