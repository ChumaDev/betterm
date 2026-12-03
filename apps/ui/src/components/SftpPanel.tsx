// The SFTP side panel for one tab's host (docs/DESIGN.md section 5.10). It opens its own SSH connection with the stored
// credentials of the host, lists the home folder, and runs the file operations. The host-key flow matches connect:
// an unknown key asks the user to trust it, and a changed key is blocked. The panel owns its session, so the session
// closes when the panel unmounts, which happens when the panel closes or its tab closes.
//
// Native file pickers are used inside Tauri. In the browser they return null, and the panel then uses a fixed file name,
// so the mock records the call without touching a disk.
//
// The session is in useSftpSession.ts and the file operations in useSftpOperations.ts. The parts of the panel are
// modules beside this file, and this file composes them.
import { useEffect } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { hostAddress } from '../state/hosts';
import { HostKeyDialog } from './HostKeyDialog';
import { IconButton } from './primitives';
import { SftpErrorBanner } from './SftpErrorBanner';
import { SftpFileList } from './SftpFileList';
import { SftpOperationDialogs } from './SftpOperationDialogs';
import { SftpPathBar } from './SftpPathBar';
import { SftpToolbar } from './SftpToolbar';
import { useSftpOperations } from './useSftpOperations';
import { useSftpSession } from './useSftpSession';

interface SftpPanelProps {
  host: HostView;
  /** Closes the panel. The session it holds closes with it. */
  onClose: () => void;
  /** Reports when the panel shows a dialog of its own, so the app's shortcuts wait while one is open. */
  onModalChange?: (open: boolean) => void;
  /** Opens the Known hosts screen from the changed-key prompt. */
  onReviewKnownHosts?: () => void;
}

export function SftpPanel({ host, onClose, onModalChange, onReviewKnownHosts }: SftpPanelProps) {
  const { t } = useI18n();
  const { state, dispatch, reconnect, canAct, hasFolder } = useSftpSession(host.id);
  const { overlay, setOverlay, enter, upload, download, createFolder, rename, remove } = useSftpOperations({
    state,
    dispatch,
    canAct,
    hasFolder,
  });
  const showingDialog = overlay !== null || state.phase === 'trust' || state.phase === 'blocked';

  useEffect(() => {
    onModalChange?.(showingDialog);
  }, [onModalChange, showingDialog]);
  useEffect(() => () => onModalChange?.(false), [onModalChange]);

  return (
    <aside className="sftp-panel" aria-label={t('sftp-panel-label', { host: host.name })}>
      <header className="sftp-head">
        <div className="sftp-heading">
          <h2 className="sftp-title">{t('sftp-title')}</h2>
          <span className="sftp-host mono">{hostAddress(host)}</span>
        </div>
        <IconButton icon="close" label={t('action-close')} onClick={onClose} />
      </header>

      {hasFolder && <SftpPathBar path={state.path} canAct={canAct} onCrumb={(path) => dispatch({ type: 'crumb', path })} />}

      <SftpToolbar
        canAct={canAct}
        hasFolder={hasFolder}
        canGoUp={state.path !== '' && state.path !== '/'}
        onParent={() => dispatch({ type: 'parent' })}
        onNewFolder={() => setOverlay({ kind: 'new-folder' })}
        onUpload={() => void upload()}
        onRefresh={() => dispatch({ type: 'refresh' })}
      />

      {state.error !== null && (
        <SftpErrorBanner
          code={state.error}
          hostName={host.name}
          canRetry={state.phase === 'ready'}
          onRetry={() => dispatch({ type: 'retry' })}
          onDismiss={() => dispatch({ type: 'dismiss-error' })}
        />
      )}

      {state.phase === 'opening' && (
        <p className="sftp-status muted" role="status">
          {t('sftp-opening')}
        </p>
      )}
      {state.phase === 'failed' && (
        <div className="sftp-status">
          <button type="button" className="btn btn-primary btn-sm" onClick={() => reconnect(false)}>
            {t('action-retry')}
          </button>
        </div>
      )}
      {state.phase === 'ready' && state.listing && (
        <p className="sftp-status muted" role="status">
          {t('sftp-loading')}
        </p>
      )}
      {state.phase === 'ready' && !state.listing && hasFolder && state.entries.length === 0 && (
        <p className="sftp-status muted">{t('sftp-empty')}</p>
      )}

      {hasFolder && state.entries.length > 0 && (
        <SftpFileList
          entries={state.entries}
          loading={state.listing}
          canAct={canAct}
          onOpen={enter}
          onDownload={(item) => void download(item)}
          onRename={(item) => setOverlay({ kind: 'rename', entry: item })}
          onDelete={(item) => setOverlay({ kind: 'delete', entry: item })}
        />
      )}

      <SftpOperationDialogs
        overlay={overlay}
        onCancel={() => setOverlay(null)}
        onCreateFolder={(name) => void createFolder(name)}
        onRename={(entry, name) => void rename(entry, name)}
        onDelete={(entry) => void remove(entry)}
      />

      {state.phase === 'trust' && (
        <HostKeyDialog
          mode="unknown"
          host={host.name}
          address={`${host.hostname}:${host.port}`}
          fingerprint={state.fingerprint}
          onTrust={() => reconnect(true)}
          onClose={onClose}
        />
      )}
      {state.phase === 'blocked' && (
        <HostKeyDialog
          mode="changed"
          host={host.name}
          address={`${host.hostname}:${host.port}`}
          fingerprint={state.fingerprint}
          onReview={onReviewKnownHosts}
          onClose={onClose}
        />
      )}
    </aside>
  );
}
