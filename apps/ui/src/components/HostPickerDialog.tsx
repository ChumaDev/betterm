// The host picker for a new tab (docs/DESIGN.md section 5.9). The host chosen here opens in a new tab. With no hosts, the
// dialog says so and offers the way to add one. The first host takes focus, so Enter opens it.
import { useId } from 'react';
import type { HostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { hostAddress } from '../state/hosts';
import { Dialog } from './Dialog';

interface HostPickerDialogProps {
  hosts: HostView[];
  onPick: (host: HostView) => void;
  onNewHost: () => void;
  onClose: () => void;
}

export function HostPickerDialog({ hosts, onPick, onNewHost, onClose }: HostPickerDialogProps) {
  const { t } = useI18n();
  const ids = useId();
  const headingId = `${ids}-title`;

  return (
    <Dialog labelledBy={headingId} onClose={onClose} variant="center">
      <div className="dialog-body">
        <h2 id={headingId} className="dialog-title">
          {t('host-picker-title')}
        </h2>

        {hosts.length === 0 ? (
          <>
            <p>{t('host-picker-empty')}</p>
            <div className="dialog-actions">
              <button type="button" className="btn btn-ghost" onClick={onClose}>
                {t('action-cancel')}
              </button>
              <button type="button" className="btn btn-primary" onClick={onNewHost}>
                {t('action-new-host')}
              </button>
            </div>
          </>
        ) : (
          <>
            <p className="muted small">{t('host-picker-body')}</p>
            <ul className="picker-list">
              {hosts.map((host, index) => (
                <li key={host.id}>
                  <button
                    type="button"
                    className="picker-item"
                    data-initial-focus={index === 0 ? '' : undefined}
                    onClick={() => onPick(host)}
                  >
                    <span className="host-name">{host.name}</span>
                    <span className="host-addr mono">{hostAddress(host)}</span>
                  </button>
                </li>
              ))}
            </ul>
            <div className="dialog-actions">
              <button type="button" className="btn btn-ghost" onClick={onClose}>
                {t('action-cancel')}
              </button>
            </div>
          </>
        )}
      </div>
    </Dialog>
  );
}
