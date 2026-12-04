// The one object the UI calls. Inside Tauri it uses invoke and listen. Elsewhere (the browser, tests) it uses the
// in-memory mock. The UI never imports @tauri-apps/api directly: everything goes through this module.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { toCoreError } from './errors';
import { createMockBackend } from './mock';
import {
  SESSION_EVENT,
  SYNC_STATUS_EVENT,
  VAULT_LOCKED_EVENT,
  type BettermApi,
  type HostInput,
  type HostView,
  type ForkReview,
  type ForkSummary,
  type ImportResult,
  type KnownHostView,
  type RecoveryCodeView,
  type SyncPassView,
  type SyncStatusView,
  type SessionEvent,
  type SftpEntry,
  type VaultStatus,
} from './types';

/** True when the page runs inside a Tauri webview. Tauri sets this global before the page scripts run. */
export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (thrown) {
    throw toCoreError(thrown);
  }
}

/**
 * Listens for a Tauri event and returns the function that stops listening. Stopping before the listener is registered
 * stops it as soon as it is.
 */
function subscribe<T>(event: string, handler: (payload: T) => void): () => void {
  let unlisten: UnlistenFn | null = null;
  let stopped = false;
  void listen<T>(event, (received) => handler(received.payload)).then((fn) => {
    if (stopped) fn();
    else unlisten = fn;
  });
  return () => {
    stopped = true;
    unlisten?.();
  };
}

/** The backend for a Tauri webview. Argument names are camelCase here and snake_case on the Rust side. */
export function createTauriBackend(): BettermApi {
  return {
    listHosts: () => call<HostView[]>('list_hosts'),
    addHost: (input: HostInput) => call<HostView>('add_host', { input }),
    updateHost: (hostId, input) => call<HostView>('update_host', { hostId, input }),
    removeHost: (hostId) => call<void>('remove_host', { hostId }),
    stageQuickConnect: (input: HostInput) => call<HostView>('stage_quick_connect', { input }),
    discardQuickConnect: (hostId) => call<void>('discard_quick_connect', { hostId }),
    importSshConfig: (path) => call<ImportResult>('import_ssh_config', { path }),
    connect: (hostId, trustHostKey, cols, rows) =>
      call<string>('connect', { hostId, trustHostKey, cols, rows }),
    sessionWrite: (sessionId, dataB64) => call<void>('session_write', { sessionId, dataB64 }),
    sessionResize: (sessionId, cols, rows) => call<void>('session_resize', { sessionId, cols, rows }),
    sessionClose: (sessionId) => call<void>('session_close', { sessionId }),
    sftpOpen: (hostId, trustHostKey) => call<string>('sftp_open', { hostId, trustHostKey }),
    sftpHome: (sftpId) => call<string>('sftp_home', { sftpId }),
    sftpList: (sftpId, path) => call<SftpEntry[]>('sftp_list', { sftpId, path }),
    sftpDownload: (sftpId, remotePath, localPath) =>
      call<void>('sftp_download', { sftpId, remotePath, localPath }),
    sftpUpload: (sftpId, localPath, remotePath) => call<void>('sftp_upload', { sftpId, localPath, remotePath }),
    sftpMkdir: (sftpId, path) => call<void>('sftp_mkdir', { sftpId, path }),
    sftpRemove: (sftpId, path, isDir) => call<void>('sftp_remove', { sftpId, path, isDir }),
    sftpRename: (sftpId, fromPath, toPath) => call<void>('sftp_rename', { sftpId, fromPath, toPath }),
    sftpClose: (sftpId) => call<void>('sftp_close', { sftpId }),
    vaultStatus: () => call<VaultStatus>('vault_status'),
    createVault: (password) => call<RecoveryCodeView>('create_vault', { password }),
    unlockVault: (password) => call<void>('unlock_vault', { password }),
    lockVault: () => call<void>('lock_vault'),
    restoreVault: (recoveryCode, newPassword) => call<void>('restore_vault', { recoveryCode, newPassword }),
    getSyncFolder: () => call<string | null>('get_sync_folder'),
    getSyncStatus: () => call<SyncStatusView | null>('get_sync_status'),
    setSyncFolder: (path) => call<void>('set_sync_folder', { path }),
    syncNow: () => call<SyncPassView>('sync_now'),
    joinFromSyncFolder: (recoveryCode, newPassword) =>
      call<void>('join_from_sync_folder', { recoveryCode, newPassword }),
    restoreFromSyncFolder: (recoveryCode, newPassword) =>
      call<void>('restore_from_sync_folder', { recoveryCode, newPassword }),
    listForks: () => call<ForkSummary[]>('list_forks'),
    forkReview: (itemId) => call<ForkReview>('fork_review', { itemId }),
    resolveFork: (itemId, seenHeads, chosenHead) => call<void>('resolve_fork', { itemId, seenHeads, chosenHead }),
    listKnownHosts: () => call<KnownHostView[]>('list_known_hosts'),
    resetKnownHost: (knownId) => call<void>('reset_known_host', { knownId }),
    removeKnownHost: (knownId) => call<void>('remove_known_host', { knownId }),
    reportActivity: () => call<void>('report_activity'),
    onVaultLocked: (handler) => subscribe<null>(VAULT_LOCKED_EVENT, () => handler()),
    onSessionEvent: (handler) => subscribe<SessionEvent>(SESSION_EVENT, handler),
    onSyncStatus: (handler) => subscribe<SyncStatusView>(SYNC_STATUS_EVENT, handler),
  };
}

/**
 * The backend the app uses by default. The runtime is detected once, when this module loads, because Tauri sets its
 * global before the page scripts run. Tests replace this value through ApiProvider.
 */
export const api: BettermApi = isTauriRuntime() ? createTauriBackend() : createMockBackend({ vault: 'locked' });
