// The toolbar above the SFTP file list (docs/DESIGN.md section 5.10): up one folder, new folder, upload, and refresh.
// Every action waits while the panel cannot act. New folder, upload and refresh also need a loaded folder, and up
// needs a folder above the current one.
import { useI18n } from '../i18n/loader';
import { Icon, IconButton } from './primitives';

interface SftpToolbarProps {
  canAct: boolean;
  hasFolder: boolean;
  /** False at the root, where there is no folder above to go to. */
  canGoUp: boolean;
  onParent: () => void;
  onNewFolder: () => void;
  onUpload: () => void;
  onRefresh: () => void;
}

export function SftpToolbar({ canAct, hasFolder, canGoUp, onParent, onNewFolder, onUpload, onRefresh }: SftpToolbarProps) {
  const { t } = useI18n();
  return (
    <div className="sftp-toolbar">
      <button type="button" className="btn btn-ghost btn-sm" disabled={!canAct || !canGoUp} onClick={onParent}>
        <Icon name="arrow-up" className="btn-icon" />
        {t('sftp-parent')}
      </button>
      <button type="button" className="btn btn-ghost btn-sm" disabled={!canAct || !hasFolder} onClick={onNewFolder}>
        <Icon name="plus" className="btn-icon" />
        {t('sftp-action-new-folder')}
      </button>
      <button type="button" className="btn btn-ghost btn-sm" disabled={!canAct || !hasFolder} onClick={onUpload}>
        <Icon name="upload" className="btn-icon" />
        {t('sftp-action-upload')}
      </button>
      <IconButton
        icon="reconnect"
        label={t('action-refresh')}
        className="sftp-refresh"
        disabled={!canAct || !hasFolder}
        onClick={onRefresh}
      />
    </div>
  );
}
