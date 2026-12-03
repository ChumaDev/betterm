// The dialogs of the SFTP side panel's file operations (docs/DESIGN.md section 5.10): a name for a new folder or a rename,
// and a named confirmation before a delete. The overlay from useSftpOperations says which one is open. The handlers run
// the operation, and the dialogs only ask.
import type { SftpEntry } from '../api/types';
import { useI18n } from '../i18n/loader';
import { ConfirmDialog } from './ConfirmDialog';
import { SftpNameDialog } from './SftpNameDialog';
import type { SftpOverlay } from './useSftpOperations';

interface SftpOperationDialogsProps {
  overlay: SftpOverlay;
  onCancel: () => void;
  onCreateFolder: (name: string) => void;
  onRename: (entry: SftpEntry, name: string) => void;
  onDelete: (entry: SftpEntry) => void;
}

export function SftpOperationDialogs({ overlay, onCancel, onCreateFolder, onRename, onDelete }: SftpOperationDialogsProps) {
  const { t } = useI18n();
  return (
    <>
      {overlay?.kind === 'new-folder' && (
        <SftpNameDialog
          title={t('sftp-new-folder-title')}
          initial=""
          confirmLabel={t('action-create-folder')}
          onCancel={onCancel}
          onConfirm={onCreateFolder}
        />
      )}
      {overlay?.kind === 'rename' && (
        <SftpNameDialog
          title={t('sftp-rename-title', { name: overlay.entry.name })}
          initial={overlay.entry.name}
          confirmLabel={t('action-rename')}
          onCancel={onCancel}
          onConfirm={(name) => onRename(overlay.entry, name)}
        />
      )}
      {overlay?.kind === 'delete' && (
        <ConfirmDialog
          id="sftp-delete"
          title={t('sftp-delete-title', { name: overlay.entry.name })}
          body={overlay.entry.kind === 'dir' ? t('sftp-delete-folder-body') : t('sftp-delete-file-body')}
          cancelLabel={t('action-cancel')}
          confirmLabel={t('action-delete')}
          onCancel={onCancel}
          onConfirm={() => onDelete(overlay.entry)}
        />
      )}
    </>
  );
}
