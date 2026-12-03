// The screen that takes a vault from the sync folder with its recovery code (ADR 0011). In `join` mode it is for a device
// that has no vault yet, and it opens from the create screen. In `restore` mode it is for a device whose vault is there but
// whose master password is lost, and it opens from the restore screen: the vault is locked then, so Settings is out of
// reach. The user gives the folder, the code and a new master password. The folder is saved on this device first, because
// the call reads it from there.
import { useId, useState, type FormEvent } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import { checkNewPassword, checkRecoveryCodeForm, normalizeRecoveryCode } from '../state/vault';
import { VaultBanner, VaultField, VaultShell } from './VaultScreens';
import { syncFailureText } from './syncMessages';

export type FolderVaultMode = 'join' | 'restore';

interface JoinFromFolderScreenProps {
  mode: FolderVaultMode;
  /** Called once the vault is in place and open. */
  onDone: () => void;
  onBack: () => void;
  /** Called when the vault status changed under the screen (it now exists, or it is gone), so the gate reads it again. */
  onStatusChanged: () => void;
}

export function JoinFromFolderScreen({ mode, onDone, onBack, onStatusChanged }: JoinFromFolderScreenProps) {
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
      const code = normalizeRecoveryCode(codeInput);
      if (mode === 'join') await api.joinFromSyncFolder(code, password);
      else await api.restoreFromSyncFolder(code, password);
      setCodeInput('');
      setPassword('');
      setConfirmation('');
      onDone();
    } catch (thrown) {
      setBusy(false);
      const code = toCoreError(thrown).code;
      // The vault now exists (join) or no longer does (restore): either way the gate reads the status again.
      if (code === 'vault-exists' || code === 'vault-absent') {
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
        <h1 className="vault-title">{t(mode === 'join' ? 'sync-join-title' : 'sync-restore-title')}</h1>
        <p className="muted">{t(mode === 'join' ? 'sync-join-body' : 'sync-restore-body')}</p>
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
          {busy ? t(mode === 'join' ? 'action-joining' : 'action-restoring') : t(mode === 'join' ? 'sync-join-submit' : 'sync-restore-submit')}
        </button>
        <button type="button" className="btn btn-ghost" onClick={onBack}>
          {t(mode === 'join' ? 'action-back' : 'action-back-to-unlock')}
        </button>
      </form>
    </VaultShell>
  );
}
