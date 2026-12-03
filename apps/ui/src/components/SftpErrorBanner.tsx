// The alert banner for a failed step of the SFTP side panel (docs/DESIGN.md section 5.10). It shows the failure as text,
// offers a retry only in the ready phase, where a folder or an operation failed, and can be dismissed.
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { Icon } from './primitives';

interface SftpErrorBannerProps {
  /** The failure code, which the banner shows as text. */
  code: string;
  hostName: string;
  canRetry: boolean;
  onRetry: () => void;
  onDismiss: () => void;
}

export function SftpErrorBanner({ code, hostName, canRetry, onRetry, onDismiss }: SftpErrorBannerProps) {
  const { t } = useI18n();
  return (
    <div className="banner banner-danger sftp-error" role="alert">
      <Icon name="alert" className="banner-icon" />
      <p>{failureText(t, code, hostName)}</p>
      {canRetry && (
        <button type="button" className="btn btn-ghost btn-sm" onClick={onRetry}>
          {t('action-retry')}
        </button>
      )}
      <button type="button" className="btn btn-ghost btn-sm" onClick={onDismiss}>
        {t('action-close')}
      </button>
    </div>
  );
}
