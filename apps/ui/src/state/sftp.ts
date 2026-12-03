// The SFTP side panel's state as a pure reducer (docs/DESIGN.md section 5.10). The panel asks the backend for a folder
// through `target`. A listing that fails keeps the last readable folder in `path`, so the breadcrumb stays on it. The
// helpers here work on POSIX remote paths, and basenameOf also takes a local path, which can use backslashes.
import type { SftpEntry } from '../api/types';

export type SftpPhase = 'opening' | 'trust' | 'blocked' | 'ready' | 'failed';

export interface SftpPanelState {
  phase: SftpPhase;
  sftpId: string | null;
  /** The folder the listing shows. It changes only after a folder loads. */
  path: string;
  /** The folder to load next. Enter, Parent, a breadcrumb and Refresh set it, and it clears when the load ends. */
  target: string | null;
  /** The home folder the session opened in. Retry loads it again when no folder has loaded yet. */
  home: string;
  /** The entries of `path`, folders first. */
  entries: SftpEntry[];
  /** True while a folder loads. */
  listing: boolean;
  /** True while a file operation runs: create, rename, delete, upload or download. */
  busy: boolean;
  /** The failure code of the last failed step, shown as text. Null when there is none. */
  error: string | null;
  /** The fingerprint the server presented, for a host-key prompt. Never a secret. */
  fingerprint: string | null;
}

export const initialSftpState: SftpPanelState = {
  phase: 'opening',
  sftpId: null,
  path: '',
  target: null,
  home: '',
  entries: [],
  listing: false,
  busy: false,
  error: null,
  fingerprint: null,
};

export type SftpAction =
  | { type: 'opening' }
  | { type: 'opened'; sftpId: string; home: string }
  | { type: 'trust-needed'; fingerprint: string | null }
  | { type: 'blocked'; fingerprint: string | null }
  | { type: 'open-failed'; code: string }
  | { type: 'enter'; entry: SftpEntry }
  | { type: 'parent' }
  | { type: 'crumb'; path: string }
  | { type: 'refresh' }
  | { type: 'retry' }
  | { type: 'listing' }
  | { type: 'listed'; path: string; entries: SftpEntry[] }
  | { type: 'list-failed'; code: string }
  | { type: 'busy' }
  | { type: 'op-finished'; code: string | null }
  | { type: 'dismiss-error' };

/** The folder above a remote path. The root is its own parent. A trailing slash is ignored. */
export function parentPath(path: string): string {
  const trimmed = path.replace(/\/+$/, '');
  const at = trimmed.lastIndexOf('/');
  if (at <= 0) return '/';
  return trimmed.slice(0, at);
}

/** The path of a name inside a folder, for a remote folder. */
export function joinPath(folder: string, name: string): string {
  return `${folder.replace(/\/+$/, '')}/${name}`;
}

/** The last part of a path. It takes either separator, so it works on a local path from a native dialog. */
export function basenameOf(path: string): string {
  return path.split(/[\\/]/).filter((part) => part !== '').pop() ?? '';
}

export interface Crumb {
  name: string;
  /** The folder the crumb opens. Null for the collapsed middle, which does nothing when chosen. */
  path: string | null;
}

/**
 * The breadcrumb of a folder: the root, then each folder down to it. With more than `maxParts` folders below the root,
 * the middle collapses to an ellipsis and the last two folders stay.
 */
export function breadcrumbSegments(path: string, maxParts = 3): Crumb[] {
  const parts = path.split('/').filter((part) => part !== '');
  const crumbs: Crumb[] = [{ name: '/', path: '/' }];
  const upTo = (index: number) => `/${parts.slice(0, index + 1).join('/')}`;
  if (parts.length <= maxParts) {
    parts.forEach((name, index) => crumbs.push({ name, path: upTo(index) }));
    return crumbs;
  }
  crumbs.push({ name: '…', path: null });
  const start = parts.length - 2;
  parts.slice(start).forEach((name, offset) => crumbs.push({ name, path: upTo(start + offset) }));
  return crumbs;
}

/** Folders first, then the rest, each group in name order. Returns a new array. */
export function sortEntries(entries: readonly SftpEntry[]): SftpEntry[] {
  return [...entries].sort((a, b) => {
    const folderOrder = Number(b.kind === 'dir') - Number(a.kind === 'dir');
    if (folderOrder !== 0) return folderOrder;
    return a.name.localeCompare(b.name);
  });
}

const SIZE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

/** A size for the list: bytes as a whole number, larger sizes with one decimal below 10. Null when there is no size. */
export function formatSize(size: number | null): string | null {
  if (size === null || !Number.isFinite(size) || size < 0) return null;
  let value = size;
  let unit = 0;
  while (value >= 1024 && unit < SIZE_UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 10 ? 0 : 1;
  return `${value.toFixed(digits)} ${SIZE_UNITS[unit]}`;
}

export function sftpReducer(state: SftpPanelState, action: SftpAction): SftpPanelState {
  switch (action.type) {
    case 'opening':
      return { ...initialSftpState, phase: 'opening' };

    case 'opened':
      return { ...state, phase: 'ready', sftpId: action.sftpId, home: action.home, target: action.home, error: null, fingerprint: null };

    case 'trust-needed':
      return { ...state, phase: 'trust', sftpId: null, fingerprint: action.fingerprint };

    case 'blocked':
      return { ...state, phase: 'blocked', sftpId: null, fingerprint: action.fingerprint };

    case 'open-failed':
      return { ...state, phase: 'failed', sftpId: null, error: action.code };

    case 'enter':
      // Only a folder can be entered. Anything else leaves the state as it is.
      if (state.phase !== 'ready' || action.entry.kind !== 'dir') return state;
      return { ...state, target: action.entry.path, error: null };

    case 'parent':
      if (state.phase !== 'ready' || state.path === '' || state.path === '/') return state;
      return { ...state, target: parentPath(state.path), error: null };

    case 'crumb':
      if (state.phase !== 'ready') return state;
      return { ...state, target: action.path, error: null };

    case 'refresh':
      if (state.phase !== 'ready' || state.path === '') return state;
      return { ...state, target: state.path, error: null };

    case 'retry': {
      // Loads again the folder that failed: the last readable one, or the home folder when none has loaded yet.
      const target = state.path !== '' ? state.path : state.home;
      if (state.phase !== 'ready' || target === '' || state.busy) return state;
      return { ...state, target, error: null };
    }

    case 'listing':
      return { ...state, listing: true };

    case 'listed':
      return {
        ...state,
        path: action.path,
        entries: sortEntries(action.entries),
        listing: false,
        error: null,
        target: state.target === action.path ? null : state.target,
      };

    case 'list-failed':
      // The path stays on the last readable folder. The target clears, so the panel does not ask again by itself.
      return { ...state, listing: false, target: null, error: action.code };

    case 'busy':
      return { ...state, busy: true, error: null };

    case 'op-finished':
      // A finished file operation reloads the folder it ran in. A failed one only shows its code.
      return {
        ...state,
        busy: false,
        error: action.code,
        target: action.code === null && state.path !== '' ? state.path : state.target,
      };

    case 'dismiss-error':
      return { ...state, error: null };
  }
}
