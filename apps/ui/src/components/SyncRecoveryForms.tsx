// The two forms that take the vault from the sync folder with its recovery code (ADR 0011): joining on a device that has no
// vault, and restoring on a device that has the vault but lost its master password. Each form keeps its own notice and error.
import { useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { useI18n } from '../i18n/loader';
import { Icon } from './primitives';
import { syncFailureText } from './syncMessages';

interface RecoveryFormProps {
  idPrefix: string;
  title: string;
  body: string;
  buttonLabel: string;
  doneText: string;
  /** Runs the call with the code and the password. It resolves when the vault is in place. */
  run: (recoveryCode: string, newPassword: string) => Promise<void>;
}

function RecoveryForm({ idPrefix, title, body, buttonLabel, doneText, run }: RecoveryFormProps) {
  const { t } = useI18n();
  const [code, setCode] = useState('');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function send(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await run(code, password);
      setCode('');
      setPassword('');
      setNotice(doneText);
    } catch (thrown) {
      setError(syncFailureText(t, thrown));
    }
    setBusy(false);
  }

  return (
    <>
      <h2 className="panel-subtitle">{title}</h2>
      <p className="muted">{body}</p>
      <form className="vault-form" onSubmit={send}>
        <div className="field">
          <label htmlFor={`${idPrefix}-code`}>{t('sync-join-code')}</label>
          <input
            id={`${idPrefix}-code`}
            type="text"
            value={code}
            onChange={(event) => setCode(event.target.value)}
            spellCheck={false}
            autoComplete="off"
            className="mono"
            disabled={busy}
          />
        </div>
        <div className="field">
          <label htmlFor={`${idPrefix}-password`}>{t('sync-join-password')}</label>
          <input
            id={`${idPrefix}-password`}
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            autoComplete="new-password"
            disabled={busy}
          />
        </div>
        <button
          type="submit"
          className="btn btn-ghost"
          disabled={busy || code.trim() === '' || password === ''}
        >
          {buttonLabel}
        </button>
      </form>
      {notice && <p className="muted small">{notice}</p>}
      {error && (
        <p className="field-error" role="alert">
          <Icon name="alert" className="field-error-icon" /> {error}
        </p>
      )}
    </>
  );
}

export function SyncRecoveryForms() {
  const api = useApi();
  const { t } = useI18n();
  return (
    <>
      <RecoveryForm
        idPrefix="sync-join"
        title={t('sync-join-title')}
        body={t('sync-join-body')}
        buttonLabel={t('sync-join-submit')}
        doneText={t('sync-joined')}
        run={(code, password) => api.joinFromSyncFolder(code, password)}
      />
      <RecoveryForm
        idPrefix="sync-restore"
        title={t('sync-restore-title')}
        body={t('sync-restore-body')}
        buttonLabel={t('sync-restore-submit')}
        doneText={t('sync-restored')}
        run={(code, password) => api.restoreFromSyncFolder(code, password)}
      />
    </>
  );
}
