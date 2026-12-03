// The file operations of the SFTP side panel (docs/DESIGN.md section 5.10): upload, download, enter a folder, and create,
// rename or delete an entry. Each one that changes the server runs through runOperation, which marks the panel busy and
// reports a failure as a code for the error banner. The hook also holds the overlay, the dialog that asks for a name or
// a confirmation before an operation runs.
import { useState, type Dispatch } from 'react';
import { useApi } from '../api/ApiContext';
import { isNativeDialogAvailable, pickFileToUpload, pickSaveLocation } from '../api/dialog';
import { toCoreError } from '../api/errors';
import type { SftpEntry } from '../api/types';
import { useI18n } from '../i18n/loader';
import { basenameOf, joinPath, parentPath, type SftpAction, type SftpPanelState } from '../state/sftp';

/** The file a browser run uploads, since the browser has no native picker. The mock never reads it. */
const MOCK_UPLOAD_NAME = 'sample-upload.txt';
/** The file name a browser run downloads to, for the same reason. */
const MOCK_DOWNLOAD_NAME = 'sample-download.txt';

/** The dialog the panel shows for an operation, or null when none is open. */
export type SftpOverlay =
  | { kind: 'new-folder' }
  | { kind: 'rename'; entry: SftpEntry }
  | { kind: 'delete'; entry: SftpEntry }
  | null;

interface SftpOperationsInput {
  state: SftpPanelState;
  dispatch: Dispatch<SftpAction>;
  /** From the session: the panel is ready and no operation runs. */
  canAct: boolean;
  /** From the session: a folder has loaded. */
  hasFolder: boolean;
}

export function useSftpOperations({ state, dispatch, canAct, hasFolder }: SftpOperationsInput) {
  const { t } = useI18n();
  const api = useApi();
  const [overlay, setOverlay] = useState<SftpOverlay>(null);
  const { sftpId } = state;

  /** Runs a file operation. The reducer marks the panel busy, and the folder reloads when the operation succeeds. */
  async function runOperation(task: (id: string) => Promise<void>, codeFor: (code: string) => string = (code) => code) {
    if (sftpId === null || state.busy) return;
    dispatch({ type: 'busy' });
    try {
      await task(sftpId);
      dispatch({ type: 'op-finished', code: null });
    } catch (thrown) {
      dispatch({ type: 'op-finished', code: codeFor(toCoreError(thrown).code) });
    }
  }

  async function upload() {
    if (!canAct || !hasFolder) return;
    const folder = state.path;
    const picked = await pickFileToUpload(t('sftp-upload-dialog-title'));
    // A cancel in a native dialog returns null too, so the browser fallback only applies when no native dialog exists.
    if (picked === null && isNativeDialogAvailable()) return;
    const localPath = picked ?? MOCK_UPLOAD_NAME;
    const name = basenameOf(localPath);
    if (name === '') return;
    await runOperation((id) => api.sftpUpload(id, localPath, joinPath(folder, name)));
  }

  async function download(entry: SftpEntry) {
    if (!canAct) return;
    const picked = await pickSaveLocation(entry.name, t('sftp-download-dialog-title'));
    if (picked === null && isNativeDialogAvailable()) return;
    const localPath = picked ?? MOCK_DOWNLOAD_NAME;
    await runOperation((id) => api.sftpDownload(id, entry.path, localPath));
  }

  function enter(entry: SftpEntry) {
    if (!canAct) return;
    dispatch({ type: 'enter', entry });
  }

  async function createFolder(name: string) {
    setOverlay(null);
    const folder = state.path;
    await runOperation((id) => api.sftpMkdir(id, joinPath(folder, name)));
  }

  async function rename(entry: SftpEntry, name: string) {
    setOverlay(null);
    await runOperation((id) => api.sftpRename(id, entry.path, joinPath(parentPath(entry.path), name)));
  }

  async function remove(entry: SftpEntry) {
    setOverlay(null);
    // The server removes a folder only when it is empty, and it refuses a non-empty one with the generic SFTP failure.
    // That case gets its own sentence, which says what to do next.
    const folderCode = (code: string) => (code === 'sftp-failed' ? 'sftp-folder-not-removed' : code);
    await runOperation(
      (id) => api.sftpRemove(id, entry.path, entry.kind === 'dir'),
      entry.kind === 'dir' ? folderCode : undefined,
    );
  }

  return { overlay, setOverlay, enter, upload, download, createFolder, rename, remove };
}
