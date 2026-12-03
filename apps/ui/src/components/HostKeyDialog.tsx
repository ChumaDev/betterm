// Host-key prompts (docs/DESIGN.md sections 5.7 and 5.8). An unknown key asks the user to trust it. A changed key is a
// hard block with no trust action. The dialog shows the fingerprint the backend reports and nothing else from it.
import { useI18n } from '../i18n/loader';
import { Dialog } from './Dialog';
import { Icon, cx } from './primitives';

interface HostKeyDialogProps {
  mode: 'unknown' | 'changed';
  /** The display name of the host. */
  host: string;
  /** The address and port, shown in mono. */
  address: string;
  /** The fingerprint the server presented, when the backend sent one. */
  fingerprint: string | null;
  onTrust?: () => void;
  /** Opens the Known hosts screen, where the saved key can be reset. Only the changed-key prompt offers it. */
  onReview?: () => void;
  onClose: () => void;
}

export function HostKeyDialog({ mode, host, address, fingerprint, onTrust, onReview, onClose }: HostKeyDialogProps) {
  const { t } = useI18n();
  const labelId = `hostkey-${mode}-title`;

  if (mode === 'changed') {
    return (
      <Dialog labelledBy={labelId} onClose={onClose} dismissible>
        <div className="dialog-body">
          <div className="banner banner-danger" role="alert">
            <Icon name="alert" className="banner-icon" />
            <h2 id={labelId} className="banner-title">
              {t('host-key-changed-title', { host })}
            </h2>
          </div>
          <p className="muted">{t('host-key-changed-body')}</p>
          <dl className="fact-list">
            <dt>{t('host-key-label-host')}</dt>
            <dd className="mono">{address}</dd>
            {fingerprint !== null && (
              <>
                <dt>{t('host-key-changed-label-presented')}</dt>
                <dd className="mono fingerprint">{fingerprint}</dd>
              </>
            )}
          </dl>
        </div>
        <div className="dialog-actions">
          {onReview !== undefined && (
            <button type="button" className="btn btn-ghost" onClick={onReview}>
              {t('host-key-changed-review')}
            </button>
          )}
          <button type="button" className="btn btn-primary" data-initial-focus onClick={onClose}>
            {t('host-key-changed-close')}
          </button>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog labelledBy={labelId} onClose={onClose}>
      <div className="dialog-body">
        <h2 id={labelId} className="dialog-title">
          {t('host-key-title', { host })}
        </h2>
        <p className="muted">{t('host-key-body')}</p>
        <dl className="fact-list">
          <dt>{t('host-key-label-host')}</dt>
          <dd className="mono">{address}</dd>
          <dt>{t('host-key-label-fingerprint')}</dt>
          <dd className={cx('mono', 'fingerprint')}>{fingerprint ?? ''}</dd>
        </dl>
      </div>
      <div className="dialog-actions">
        <button type="button" className="btn btn-ghost" data-initial-focus onClick={onClose}>
          {t('action-cancel')}
        </button>
        <button type="button" className="btn btn-primary" onClick={onTrust}>
          {t('action-trust-and-connect')}
        </button>
      </div>
    </Dialog>
  );
}
