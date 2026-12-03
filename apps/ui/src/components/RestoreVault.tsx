// The restore screen: a recovery code and a new master password. The code is checked for its form before any request, and
// a code that does not match the vault shows the recovery-invalid message on the code field. A backend failure shows in
// the same words as the rest of the app (failureText). The code and the passwords live only in component state.
import { useId, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { checkNewPassword, checkRecoveryCodeForm, normalizeRecoveryCode } from '../state/vault';
import { VaultBanner, VaultField, VaultShell, type Touched } from './VaultPrimitives';

interface RestoreVaultProps {
  onRestored: () => void;
  onBack: () => void;
  /** Opens the restore from the sync folder, for a vault whose local copy cannot be restored here. */
  onRestoreFromFolder: () => void;
  /** Called when the vault no longer exists, so the gate reads the status again. */
  onStatusChanged: () => void;
}

/**
 * Restores the vault with a recovery code and a new master password. The code is checked for its form before any
 * request. A code that does not match the vault shows the recovery-invalid message on the code field.
 */
export function RestoreVault({ onRestored, onBack, onRestoreFromFolder, onStatusChanged }: RestoreVaultProps) {
  const { t } = useI18n();
  const api = useApi();
  const ids = useId();
  const codeId = `${ids}-code`;
  const passwordId = `${ids}-password`;
  const confirmId = `${ids}-confirm`;
  const [codeInput, setCodeInput] = useState('');
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [touched, setTouched] = useState<Touched>({});
  const [submitted, setSubmitted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [codeRejected, setCodeRejected] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const codeProblem = checkRecoveryCodeForm(codeInput);
  const passwordProblem = checkNewPassword(password, confirmation);
  const showCode = touched.code || submitted;
  const codeError = codeRejected
    ? failureText(t, 'recovery-invalid', '')
    : showCode && codeProblem === 'required'
      ? t('error-recovery-code-required')
      : showCode && codeProblem === 'typing'
        ? t('error-recovery-code-typing')
        : null;
  const passwordError =
    (touched.password || submitted) && passwordProblem === 'too-short' ? t('error-password-too-short') : null;
  const confirmError =
    (touched.confirmation || submitted) && passwordProblem === 'mismatch' ? t('error-password-mismatch') : null;

  function blur(field: string) {
    setTouched((current) => ({ ...current, [field]: true }));
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    setSubmitted(true);
    setFailure(null);
    setCodeRejected(false);
    if (codeProblem !== null) {
      document.getElementById(codeId)?.focus();
      return;
    }
    if (passwordProblem !== null) {
      document.getElementById(passwordProblem === 'too-short' ? passwordId : confirmId)?.focus();
      return;
    }
    setBusy(true);
    try {
      await api.restoreVault(normalizeRecoveryCode(codeInput), password);
      setCodeInput('');
      setPassword('');
      setConfirmation('');
      onRestored();
    } catch (thrown) {
      const code = toCoreError(thrown).code;
      setBusy(false);
      if (code === 'vault-absent') {
        onStatusChanged();
      } else if (code === 'recovery-invalid') {
        setCodeRejected(true);
        document.getElementById(codeId)?.focus();
      } else {
        setFailure(failureText(t, code, ''));
      }
    }
  }

  return (
    <VaultShell>
      <form className="vault-form" onSubmit={submit} noValidate>
        <h1 className="vault-title">{t('restore-title')}</h1>
        <p className="muted">{t('restore-intro')}</p>
        <VaultField
          id={codeId}
          label={t('recovery-code-label')}
          mono
          autoComplete="off"
          autoCapitalize="characters"
          value={codeInput}
          onChange={(value) => {
            setCodeInput(value);
            setCodeRejected(false);
          }}
          onBlur={() => blur('code')}
          hint={t('recovery-code-hint')}
          error={codeError}
          autoFocus
        />
        <VaultField
          id={passwordId}
          label={t('restore-password-label')}
          type="password"
          autoComplete="new-password"
          value={password}
          onChange={setPassword}
          onBlur={() => blur('password')}
          hint={t('vault-password-hint')}
          error={passwordError}
        />
        <VaultField
          id={confirmId}
          label={t('restore-confirm-label')}
          type="password"
          autoComplete="new-password"
          value={confirmation}
          onChange={setConfirmation}
          onBlur={() => blur('confirmation')}
          error={confirmError}
        />
        {failure !== null && <VaultBanner message={failure} />}
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? t('action-restoring') : t('action-restore-vault')}
        </button>
        <button type="button" className="btn btn-ghost" onClick={onRestoreFromFolder}>
          {t('action-restore-from-folder')}
        </button>
        <button type="button" className="btn btn-ghost" onClick={onBack}>
          {t('action-back-to-unlock')}
        </button>
      </form>
    </VaultShell>
  );
}
