// The unlock screen: the master password, which is required before any request. A wrong password keeps the text in the
// field and returns focus to it. The password lives only in component state.
import { useId, useRef, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { VaultBanner, VaultField, VaultShell } from './VaultPrimitives';

interface UnlockVaultProps {
  onUnlocked: () => void;
  /** Opens the restore screen, for a user who has the recovery code. */
  onRestore: () => void;
  /** Called when the vault no longer exists, so the gate reads the status again and shows Create. */
  onStatusChanged: () => void;
}

/** Unlocks the vault with the master password. A wrong password keeps the text in the field and returns focus to it. */
export function UnlockVault({ onUnlocked, onRestore, onStatusChanged }: UnlockVaultProps) {
  const { t } = useI18n();
  const api = useApi();
  const ids = useId();
  const passwordId = `${ids}-password`;
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    setFailure(null);
    if (password === '') {
      setFieldError(t('error-master-password-required'));
      inputRef.current?.focus();
      return;
    }
    setBusy(true);
    try {
      await api.unlockVault(password);
      setPassword('');
      onUnlocked();
    } catch (thrown) {
      const code = toCoreError(thrown).code;
      setBusy(false);
      if (code === 'vault-absent') {
        onStatusChanged();
        return;
      }
      if (code === 'wrong-password') {
        setFieldError(failureText(t, code, ''));
      } else {
        setFailure(failureText(t, code, ''));
      }
      inputRef.current?.focus();
    }
  }

  return (
    <VaultShell>
      <form className="vault-form" onSubmit={submit} noValidate>
        <h1 className="vault-title">{t('lock-title')}</h1>
        <p className="muted">{t('unlock-intro')}</p>
        {failure !== null && <VaultBanner message={failure} />}
        <VaultField
          id={passwordId}
          inputRef={inputRef}
          label={t('lock-password-label')}
          type="password"
          autoComplete="current-password"
          value={password}
          onChange={(value) => {
            setPassword(value);
            setFieldError(null);
          }}
          error={fieldError}
          autoFocus
        />
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? t('action-unlocking') : t('lock-unlock-button')}
        </button>
        <button type="button" className="btn btn-ghost" onClick={onRestore}>
          {t('action-restore-with-code')}
        </button>
      </form>
    </VaultShell>
  );
}
