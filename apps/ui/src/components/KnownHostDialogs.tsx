// The two dialogs of the Known hosts screen. The reset (docs/DESIGN.md section 5.8) asks the user to type the host name,
// so a reset is never one stray click. The remove (section 5.13) is a named confirmation. Both name the host.
import { useId, useState } from 'react';
import type { KnownHostView } from '../api/types';
import { useI18n } from '../i18n/loader';
import { ConfirmDialog } from './ConfirmDialog';
import { Dialog } from './Dialog';
import { formatSavedDate, namesHost } from './knownHostFormat';

interface DialogActions {
  onCancel: () => void;
  onConfirm: () => void;
}

interface ResetDialogProps extends DialogActions {
  record: KnownHostView;
  busy: boolean;
}

export function ResetDialog({ record, busy, onCancel, onConfirm }: ResetDialogProps) {
  const { t, locale } = useI18n();
  const [typed, setTyped] = useState('');
  const titleId = useId();
  const inputId = useId();
  const ready = namesHost(typed, record.hostname);
  return (
    <Dialog labelledBy={titleId} onClose={onCancel} dismissible={!busy}>
      <div className="dialog-body">
        <h2 id={titleId} className="dialog-title">
          {t('known-reset-title', { host: record.hostname })}
        </h2>
        <p className="muted">
          {t('known-reset-body', { date: formatSavedDate(record.firstVerified, locale), host: record.hostname })}
        </p>
        <div className="field">
          <label htmlFor={inputId}>{t('known-reset-type', { host: record.hostname })}</label>
          <input
            id={inputId}
            value={typed}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => setTyped(event.target.value)}
          />
        </div>
      </div>
      <div className="dialog-actions">
        <button type="button" className="btn btn-ghost" autoFocus data-initial-focus onClick={onCancel}>
          {t('action-cancel')}
        </button>
        <button type="button" className="btn btn-danger" disabled={!ready || busy} onClick={onConfirm}>
          {t('known-reset-confirm')}
        </button>
      </div>
    </Dialog>
  );
}

interface RemoveDialogProps extends DialogActions {
  record: KnownHostView;
}

export function RemoveDialog({ record, onCancel, onConfirm }: RemoveDialogProps) {
  const { t } = useI18n();
  const body =
    record.replacedAt === null
      ? t('known-remove-body-current', { host: record.hostname })
      : t('known-remove-body-replaced');
  return (
    <ConfirmDialog
      id="known-remove"
      title={t('known-remove-title', { host: record.hostname })}
      body={body}
      cancelLabel={t('action-cancel')}
      confirmLabel={t('known-remove-confirm')}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
