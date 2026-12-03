// The SFTP panel's reducer and its path helpers. The panel's breadcrumb, Parent button and folder entry all run through
// these, so each rule is checked here without a DOM.
import { describe, expect, it } from 'vitest';
import type { SftpEntry } from '../src/api/types';
import {
  basenameOf,
  breadcrumbSegments,
  formatSize,
  initialSftpState,
  joinPath,
  parentPath,
  sftpReducer,
  sortEntries,
  type SftpPanelState,
} from '../src/state/sftp';

const folder = (name: string, path: string): SftpEntry => ({ name, path, kind: 'dir', size: null, modifiedMs: null });
const file = (name: string, path: string): SftpEntry => ({ name, path, kind: 'file', size: 10, modifiedMs: 0 });

function readyAt(path: string, overrides: Partial<SftpPanelState> = {}): SftpPanelState {
  return { ...initialSftpState, phase: 'ready', sftpId: 's1', path, ...overrides };
}

describe('path helpers', () => {
  it('finds the parent of a folder, and the root is its own parent', () => {
    expect(parentPath('/home/deploy/app')).toBe('/home/deploy');
    expect(parentPath('/home')).toBe('/');
    expect(parentPath('/')).toBe('/');
    expect(parentPath('/home/deploy/app/')).toBe('/home/deploy');
  });

  it('joins a name to a folder without a doubled slash', () => {
    expect(joinPath('/home/deploy', 'notes.txt')).toBe('/home/deploy/notes.txt');
    expect(joinPath('/', 'etc')).toBe('/etc');
    expect(joinPath('/home/deploy/', 'app')).toBe('/home/deploy/app');
  });

  it('takes the last part of a local path, with either separator', () => {
    expect(basenameOf('/Users/ops/report.pdf')).toBe('report.pdf');
    expect(basenameOf('C:\\Users\\ops\\report.pdf')).toBe('report.pdf');
    expect(basenameOf('/')).toBe('');
  });

  it('lists the root and each folder down to the current one as breadcrumbs', () => {
    expect(breadcrumbSegments('/home/deploy')).toEqual([
      { name: '/', path: '/' },
      { name: 'home', path: '/home' },
      { name: 'deploy', path: '/home/deploy' },
    ]);
    expect(breadcrumbSegments('/')).toEqual([{ name: '/', path: '/' }]);
  });

  it('collapses the middle of a deep breadcrumb to an ellipsis that does nothing', () => {
    const crumbs = breadcrumbSegments('/home/deploy/app/releases');
    expect(crumbs.map((crumb) => crumb.name)).toEqual(['/', '…', 'app', 'releases']);
    expect(crumbs[1]?.path).toBeNull();
    expect(crumbs[3]?.path).toBe('/home/deploy/app/releases');
  });

  it('puts folders first, then files, each group in name order', () => {
    const sorted = sortEntries([file('README.md', '/h/README.md'), folder('logs', '/h/logs'), file('a.txt', '/h/a.txt'), folder('app', '/h/app')]);
    expect(sorted.map((entry) => entry.name)).toEqual(['app', 'logs', 'a.txt', 'README.md']);
  });

  it('formats a size in bytes, KB, MB or GB, and leaves an unknown size empty', () => {
    expect(formatSize(512)).toBe('512 B');
    expect(formatSize(2048)).toBe('2.0 KB');
    expect(formatSize(40960)).toBe('40 KB');
    expect(formatSize(5 * 1024 * 1024)).toBe('5.0 MB');
    expect(formatSize(null)).toBeNull();
  });
});

describe('SFTP panel reducer', () => {
  it('asks for the home folder once the session opens, and loads it next', () => {
    const next = sftpReducer(initialSftpState, { type: 'opened', sftpId: 's1', home: '/home/deploy' });
    expect(next.phase).toBe('ready');
    expect(next.sftpId).toBe('s1');
    expect(next.target).toBe('/home/deploy');
  });

  it('enters a folder by setting it as the next target, and ignores a file', () => {
    const state = readyAt('/home/deploy');
    const entered = sftpReducer(state, { type: 'enter', entry: folder('app', '/home/deploy/app') });
    expect(entered.target).toBe('/home/deploy/app');
    expect(entered.path).toBe('/home/deploy');
    expect(sftpReducer(state, { type: 'enter', entry: file('README.md', '/home/deploy/README.md') })).toBe(state);
  });

  it('moves to the parent folder, and does nothing at the root', () => {
    expect(sftpReducer(readyAt('/home/deploy/app'), { type: 'parent' }).target).toBe('/home/deploy');
    const root = readyAt('/');
    expect(sftpReducer(root, { type: 'parent' })).toBe(root);
  });

  it('follows a breadcrumb to the folder it names', () => {
    const next = sftpReducer(readyAt('/home/deploy/app'), { type: 'crumb', path: '/home' });
    expect(next.target).toBe('/home');
  });

  it('shows a loaded folder with its entries folders first, and clears the target', () => {
    const requested = sftpReducer(readyAt('/home/deploy'), { type: 'enter', entry: folder('app', '/home/deploy/app') });
    const listed = sftpReducer(requested, {
      type: 'listed',
      path: '/home/deploy/app',
      entries: [file('config.yml', '/home/deploy/app/config.yml'), folder('releases', '/home/deploy/app/releases')],
    });
    expect(listed.path).toBe('/home/deploy/app');
    expect(listed.entries.map((entry) => entry.name)).toEqual(['releases', 'config.yml']);
    expect(listed.target).toBeNull();
    expect(listed.listing).toBe(false);
  });

  it('keeps the last readable folder when a listing fails, and shows the code', () => {
    const requested = sftpReducer(readyAt('/home/deploy'), { type: 'crumb', path: '/root' });
    const failed = sftpReducer(requested, { type: 'list-failed', code: 'permission-denied' });
    expect(failed.path).toBe('/home/deploy');
    expect(failed.error).toBe('permission-denied');
    expect(failed.target).toBeNull();
  });

  it('reloads the folder after a file operation succeeds, and keeps the target on a failure', () => {
    const done = sftpReducer(readyAt('/home/deploy', { busy: true }), { type: 'op-finished', code: null });
    expect(done.busy).toBe(false);
    expect(done.target).toBe('/home/deploy');

    const failed = sftpReducer(readyAt('/home/deploy', { busy: true }), { type: 'op-finished', code: 'path-exists' });
    expect(failed.error).toBe('path-exists');
    expect(failed.target).toBeNull();
  });

  it('moves to the host-key prompt, or the block, without a session', () => {
    expect(sftpReducer(initialSftpState, { type: 'trust-needed', fingerprint: 'SHA256:mock' })).toMatchObject({
      phase: 'trust',
      fingerprint: 'SHA256:mock',
      sftpId: null,
    });
    expect(sftpReducer(initialSftpState, { type: 'blocked', fingerprint: 'SHA256:other' }).phase).toBe('blocked');
    expect(sftpReducer(initialSftpState, { type: 'open-failed', code: 'auth-failed' })).toMatchObject({
      phase: 'failed',
      error: 'auth-failed',
    });
  });
});

describe('sftp reducer: retry', () => {
  it('loads the home folder again when the first listing failed and no folder has loaded', () => {
    let state = sftpReducer(initialSftpState, { type: 'opened', sftpId: 's1', home: '/home/deploy' });
    state = sftpReducer(state, { type: 'listing' });
    state = sftpReducer(state, { type: 'list-failed', code: 'unreachable' });
    expect(state).toMatchObject({ path: '', target: null, error: 'unreachable' });

    const retried = sftpReducer(state, { type: 'retry' });
    expect(retried).toMatchObject({ target: '/home/deploy', error: null });
  });

  it('reloads the last readable folder on retry', () => {
    const state = sftpReducer(readyAt('/srv/app', { error: 'sftp-failed', target: null }), { type: 'retry' });
    expect(state).toMatchObject({ target: '/srv/app', error: null });
  });

  it('does nothing while a file operation runs', () => {
    const busy = readyAt('/srv/app', { busy: true, target: null });
    expect(sftpReducer(busy, { type: 'retry' })).toBe(busy);
  });
});
