// The dialog that asks for one name, for a new folder or a rename, in the SFTP side panel (docs/DESIGN.md section 5.10).
// The name may not be empty, hold a slash, or be a dot segment. A problem shows only after the first submit.
import { useId, useState, type FormEvent } from 'react';
import { useI18n } from '../i18n/loader';
import { Dialog } from './Dialog';
import { Icon } from './primitives';

interface SftpNameDialogProps {
  title: string;
  initial: string;
  confirmLabel: string;
  onCancel: () => void;
  onConfirm: (name: string) => void;
}

export function SftpNameDialog({ title, initial, confirmLabel, onCancel, onConfirm }: SftpNameDialogProps) {
  const { t } = useI18n();
  const ids = useId();
  const headingId = `${ids}-title`;
  const inputId = `${ids}-name`;
  const errorId = `${ids}-error`;
  const [name, setName] = useState(initial);
  const [submitted, setSubmitted] = useState(false);
  const trimmed = name.trim();
  const problem: 'sftp-name-required' | 'error-invalid-path' | null =
    trimmed === '' ? 'sftp-name-required' : trimmed.includes('/') || trimmed === '.' || trimmed === '..' ? 'error-invalid-path' : null;
  const shown = submitted && problem !== null;

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitted(true);
    if (problem === null) onConfirm(trimmed);
  }

  return (
    <Dialog labelledBy={headingId} onClose={onCancel}>
      <form onSubmit={submit} noValidate>
        <div className="dialog-body">
          <h2 id={headingId} className="dialog-title">
            {title}
          </h2>
          <div className="field">
            <label htmlFor={inputId}>{t('sftp-name-label')}</label>
            <input
              id={inputId}
              data-initial-focus
              value={name}
              onChange={(event) => setName(event.target.value)}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={shown ? true : undefined}
              aria-describedby={shown ? errorId : undefined}
            />
            {shown && problem !== null && (
              <p id={errorId} className="field-error">
                <Icon name="alert" className="field-error-icon" />
                {t(problem)}
              </p>
            )}
          </div>
        </div>
        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            {t('action-cancel')}
          </button>
          <button type="submit" className="btn btn-primary">
            {confirmLabel}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
