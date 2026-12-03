// The create screen: the master password with its confirmation, then the recovery code step. Each field is validated before
// any request, and a backend failure shows in the same words as the rest of the app (failureText). The master password
// and the recovery code live only in component state.
import { useId, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { checkNewPassword } from '../state/vault';
import { RecoveryCodeStep } from './RecoveryCodeStep';
import { VaultBanner, VaultField, VaultShell, type Touched } from './VaultPrimitives';

interface CreateVaultProps {
  /** Called once the user has continued past the recovery code. */
  onDone: () => void;
  /** Called when the vault turns out to exist already, so the gate reads the status again. */
  onStatusChanged: () => void;
  /** Opens the join screen, for a device whose vault is already in a sync folder. */
  onJoin?: () => void;
}

/** Creates the vault: the master password with its confirmation, then the recovery code shown once. */
export function CreateVault({ onDone, onStatusChanged, onJoin }: CreateVaultProps) {
  const { t } = useI18n();
  const api = useApi();
  const ids = useId();
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [touched, setTouched] = useState<Touched>({});
  const [submitted, setSubmitted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [code, setCode] = useState<string | null>(null);
  const passwordId = `${ids}-password`;
  const confirmId = `${ids}-confirm`;

  if (code !== null) {
    return (
      <RecoveryCodeStep
        code={code}
        onContinue={() => {
          setCode(null);
          onDone();
        }}
      />
    );
  }

  const problem = checkNewPassword(password, confirmation);
  const showPassword = touched.password || submitted;
  const showConfirm = touched.confirmation || submitted;
  const passwordError = showPassword && problem === 'too-short' ? t('error-password-too-short') : null;
  const confirmError = showConfirm && problem === 'mismatch' ? t('error-password-mismatch') : null;

  function blur(field: string) {
    setTouched((current) => ({ ...current, [field]: true }));
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    setSubmitted(true);
    setFailure(null);
    if (problem !== null) {
      document.getElementById(problem === 'too-short' ? passwordId : confirmId)?.focus();
      return;
    }
    setBusy(true);
    try {
      const view = await api.createVault(password);
      setPassword('');
      setConfirmation('');
      setCode(view.code);
    } catch (thrown) {
      const code = toCoreError(thrown).code;
      if (code === 'vault-exists') {
        // The vault was made elsewhere, so the status decides the next screen (the unlock screen).
        onStatusChanged();
        return;
      }
      setFailure(failureText(t, code, ''));
    }
    setBusy(false);
  }

  return (
    <VaultShell>
      <form className="vault-form" onSubmit={submit} noValidate>
        <h1 className="vault-title">{t('create-title')}</h1>
        <p className="muted">{t('create-intro')}</p>
        <VaultField
          id={passwordId}
          label={t('vault-password-label')}
          type="password"
          autoComplete="new-password"
          value={password}
          onChange={setPassword}
          onBlur={() => blur('password')}
          hint={t('vault-password-hint')}
          error={passwordError}
          autoFocus
        />
        <VaultField
          id={confirmId}
          label={t('vault-confirm-label')}
          type="password"
          autoComplete="new-password"
          value={confirmation}
          onChange={setConfirmation}
          onBlur={() => blur('confirmation')}
          error={confirmError}
        />
        {failure !== null && <VaultBanner message={failure} />}
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? t('action-creating-vault') : t('action-create-vault')}
        </button>
        {onJoin !== undefined && (
          <button type="button" className="btn btn-ghost" onClick={onJoin}>
            {t('action-join-existing-vault')}
          </button>
        )}
      </form>
    </VaultShell>
  );
}
