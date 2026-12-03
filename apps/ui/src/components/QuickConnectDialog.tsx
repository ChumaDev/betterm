// The Quick connect dialog (docs/DESIGN.md section 5.1). One field takes the address as user@host or user@host:port, and an
// optional password follows it. The dialog checks the format and passes both up. The app then creates a temporary host
// for the connection and removes it once the connection opens, so the dialog never says a host was saved when it was not.
import { useId, useState, type FormEvent } from 'react';
import { useI18n } from '../i18n/loader';
import { parseQuickConnect, type QuickConnectError, type QuickTarget } from '../state/quickConnect';
import { Dialog } from './Dialog';
import { Icon, IconButton } from './primitives';

interface QuickConnectDialogProps {
  /** The address to start from, such as the address of a tab that is being reconnected. Empty for a new one. */
  initial: string;
  /** Starts the connection. An empty password means the host is tried without one. */
  onConnect: (target: QuickTarget, password: string) => void;
  onClose: () => void;
}

export function QuickConnectDialog({ initial, onConnect, onClose }: QuickConnectDialogProps) {
  const { t } = useI18n();
  const ids = useId();
  const headingId = `${ids}-title`;
  const fieldId = `${ids}-address`;
  const hintId = `${ids}-hint`;
  const errorId = `${ids}-error`;
  const passwordId = `${ids}-password`;
  const passwordHintId = `${ids}-password-hint`;
  const [address, setAddress] = useState(initial);
  const [password, setPassword] = useState('');
  const [error, setError] = useState<QuickConnectError | null>(null);

  /** Checks the field. Returns the target when the format is right, and shows the reason when it is not. */
  function check(): QuickTarget | null {
    const result = parseQuickConnect(address);
    if (!result.ok) {
      setError(result.error);
      return null;
    }
    setError(null);
    return result.target;
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const target = check();
    if (target) onConnect(target, password);
  }

  return (
    <Dialog labelledBy={headingId} onClose={onClose} variant="panel">
      <form className="panel-form" onSubmit={submit} noValidate>
        <header className="panel-head">
          <h2 id={headingId} className="dialog-title">
            {t('quick-connect-title')}
          </h2>
          <IconButton icon="close" label={t('action-close')} onClick={onClose} />
        </header>

        <div className="panel-body">
          <p className="muted small">{t('quick-connect-note')}</p>

          <div className="field">
            <label htmlFor={fieldId}>{t('quick-connect-field')}</label>
            <input
              id={fieldId}
              data-initial-focus
              className="mono"
              value={address}
              onChange={(event) => setAddress(event.target.value)}
              onBlur={() => {
                if (address.trim() !== '') check();
              }}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={error !== null ? true : undefined}
              aria-describedby={error !== null ? `${hintId} ${errorId}` : hintId}
            />
            <p id={hintId} className="field-hint">
              {t('quick-connect-hint')}
            </p>
            {error !== null && (
              <p id={errorId} className="field-error">
                <Icon name="alert" className="field-error-icon" />
                {t(error)}
              </p>
            )}
          </div>

          <div className="field">
            <label htmlFor={passwordId}>{t('quick-connect-password')}</label>
            <input
              id={passwordId}
              type="password"
              className="mono"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              autoComplete="new-password"
              spellCheck={false}
              aria-describedby={passwordHintId}
            />
            <p id={passwordHintId} className="field-hint">
              {t('quick-connect-password-hint')}
            </p>
          </div>
        </div>

        <footer className="panel-foot">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            {t('action-cancel')}
          </button>
          <button type="submit" className="btn btn-primary">
            {t('action-connect')}
          </button>
        </footer>
      </form>
    </Dialog>
  );
}
