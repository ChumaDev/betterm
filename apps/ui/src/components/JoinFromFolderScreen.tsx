// The join screen for a device that has no vault yet (ADR 0011). The user gives the sync folder that holds the vault, its
// recovery code and a new master password. The folder is saved on this device first, because the join reads it from
// there. It sits on the create screen, because a new device has no unlocked app where Settings could hold it.
import { useId, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { checkNewPassword, checkRecoveryCodeForm, normalizeRecoveryCode } from '../state/vault';
import { VaultBanner, VaultField, VaultShell } from './VaultScreens';
import { syncFailureText } from './syncMessages';

interface JoinFromFolderScreenProps {
  /** Called once the vault is joined and open. */
  onJoined: () => void;
  onBack: () => void;
  /** Called when the vault exists already, so the gate reads the status again and shows Unlock. */
  onStatusChanged: () => void;
}

export function JoinFromFolderScreen({ onJoined, onBack, onStatusChanged }: JoinFromFolderScreenProps) {
  const { t } = useI18n();
  const api = useApi();
  const ids = useId();
  const folderId = `${ids}-folder`;
  const codeId = `${ids}-code`;
  const passwordId = `${ids}-password`;
  const confirmId = `${ids}-confirm`;
  const [folder, setFolder] = useState('');
  const [codeInput, setCodeInput] = useState('');
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [touched, setTouched] = useState<Record<string, boolean>>({});
  const [submitted, setSubmitted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [codeRejected, setCodeRejected] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const folderMissing = folder.trim() === '';
  const codeProblem = checkRecoveryCodeForm(codeInput);
  const passwordProblem = checkNewPassword(password, confirmation);
  const shown = (field: string) => submitted || touched[field] === true;

  const folderError = shown('folder') && folderMissing ? t('join-folder-required') : null;
  const codeError = codeRejected
    ? failureText(t, 'recovery-invalid', '')
    : shown('code') && codeProblem === 'required'
      ? t('error-recovery-code-required')
      : shown('code') && codeProblem === 'typing'
        ? t('error-recovery-code-typing')
        : null;
  const passwordError = shown('password') && passwordProblem === 'too-short' ? t('error-password-too-short') : null;
  const confirmError = shown('confirmation') && passwordProblem === 'mismatch' ? t('error-password-mismatch') : null;

  function blur(field: string) {
    setTouched((current) => ({ ...current, [field]: true }));
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    setSubmitted(true);
    setFailure(null);
    setCodeRejected(false);
    if (folderMissing) {
      document.getElementById(folderId)?.focus();
      return;
    }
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
      await api.setSyncFolder(folder.trim());
      await api.joinFromSyncFolder(normalizeRecoveryCode(codeInput), password);
      setCodeInput('');
      setPassword('');
      setConfirmation('');
      onJoined();
    } catch (thrown) {
      setBusy(false);
      const code = toCoreError(thrown).code;
      if (code === 'vault-exists') {
        onStatusChanged();
      } else if (code === 'recovery-invalid') {
        setCodeRejected(true);
        document.getElementById(codeId)?.focus();
      } else {
        setFailure(syncFailureText(t, thrown));
      }
    }
  }

  return (
    <VaultShell>
      <form className="vault-form" onSubmit={submit} noValidate>
        <h1 className="vault-title">{t('sync-join-title')}</h1>
        <p className="muted">{t('sync-join-body')}</p>
        <VaultField
          id={folderId}
          label={t('join-folder-label')}
          mono
          autoComplete="off"
          value={folder}
          onChange={setFolder}
          onBlur={() => blur('folder')}
          hint={t('join-folder-hint')}
          error={folderError}
          autoFocus
        />
        <VaultField
          id={codeId}
          label={t('sync-join-code')}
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
        />
        <VaultField
          id={passwordId}
          label={t('sync-join-password')}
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
          {busy ? t('action-joining') : t('sync-join-submit')}
        </button>
        <button type="button" className="btn btn-ghost" onClick={onBack}>
          {t('action-back')}
        </button>
      </form>
    </VaultShell>
  );
}
