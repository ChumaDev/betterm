// The vault screens that replace the app shell until the vault is unlocked (docs/DESIGN.md sections 5.2 to 5.4): create,
// unlock and restore with a recovery code. Each screen validates before any request, and it shows a backend failure in
// the same words the rest of the app uses (failureText). The master password and the recovery code live only in these
// components' state. The create screen drops the code when the user continues, so the code is shown once.
import { useId, useRef, useState, type FormEvent, type ReactNode, type Ref } from 'react';
import { useApi } from '../api/ApiContext';
import { toCoreError } from '../api/errors';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import {
  checkNewPassword,
  checkRecoveryCodeForm,
  formatRecoveryCode,
  normalizeRecoveryCode,
} from '../state/vault';
import { Icon, cx } from './primitives';

/** The frame of a vault screen: a centred column with the wordmark, and no sidebar or tabs. */
export function VaultShell({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  return (
    <div className="vault-screen">
      <main className="vault-card" id="main">
        <p className="wordmark vault-wordmark">{t('app-name')}</p>
        {children}
      </main>
    </div>
  );
}

export function VaultBanner({ message }: { message: string }) {
  return (
    <div className="banner banner-danger vault-banner" role="alert">
      <Icon name="alert" className="banner-icon" />
      <p>{message}</p>
    </div>
  );
}

export interface VaultFieldProps {
  id: string;
  label: string;
  value: string;
  onChange: (value: string) => void;
  onBlur?: () => void;
  type?: 'text' | 'password';
  autoComplete: string;
  autoCapitalize?: string;
  hint?: string;
  error?: string | null;
  mono?: boolean;
  autoFocus?: boolean;
  inputRef?: Ref<HTMLInputElement>;
}

/** A labelled input with its hint and its error. The error is tied to the input for screen readers. */
export function VaultField({
  id,
  label,
  value,
  onChange,
  onBlur,
  type = 'text',
  autoComplete,
  autoCapitalize,
  hint,
  error,
  mono,
  autoFocus,
  inputRef,
}: VaultFieldProps) {
  const hintId = hint ? `${id}-hint` : undefined;
  const errorId = error ? `${id}-error` : undefined;
  const describedBy = [hintId, errorId].filter((part) => part !== undefined).join(' ') || undefined;
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        ref={inputRef}
        type={type}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onBlur={onBlur}
        autoComplete={autoComplete}
        autoCapitalize={autoCapitalize}
        autoFocus={autoFocus}
        spellCheck={false}
        className={cx(mono && 'mono')}
        aria-invalid={error ? true : undefined}
        aria-describedby={describedBy}
      />
      {hint && (
        <p id={hintId} className="field-hint">
          {hint}
        </p>
      )}
      {error && (
        <p id={errorId} className="field-error">
          <Icon name="alert" className="field-error-icon" />
          {error}
        </p>
      )}
    </div>
  );
}

type Touched = Record<string, boolean>;

interface RecoveryCodeStepProps {
  code: string;
  onContinue: () => void;
}

/**
 * The one-time recovery code (ADR 0006). The code is shown in a monospace box, with a Copy button. Continue needs the
 * confirmation checkbox. The parent drops the code when this step closes.
 */
function RecoveryCodeStep({ code, onContinue }: RecoveryCodeStepProps) {
  const { t } = useI18n();
  const ids = useId();
  const shown = formatRecoveryCode(code);
  const [stored, setStored] = useState(false);
  const [needsConfirm, setNeedsConfirm] = useState(false);
  const [copy, setCopy] = useState<'idle' | 'copied' | 'failed'>('idle');
  const checkboxId = `${ids}-stored`;
  const errorId = `${ids}-stored-error`;

  async function copyCode() {
    try {
      await navigator.clipboard.writeText(shown);
      setCopy('copied');
    } catch {
      setCopy('failed');
    }
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!stored) {
      setNeedsConfirm(true);
      document.getElementById(checkboxId)?.focus();
      return;
    }
    onContinue();
  }

  const storedError = needsConfirm && !stored;
  const copyMessage = copy === 'copied' ? t('recovery-copied') : copy === 'failed' ? t('recovery-copy-failed') : '';

  return (
    <VaultShell>
      <form className="vault-form" onSubmit={submit} noValidate>
        <h1 className="vault-title">{t('recovery-title')}</h1>
        <p className="muted">{t('recovery-intro')}</p>

        <div className="field">
          <span className="field-label">{t('recovery-code-label')}</span>
          <div className="recovery-box">
            <code className="recovery-code">{shown}</code>
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => void copyCode()}>
              {t('action-copy')}
            </button>
          </div>
          <p className="field-hint" role="status">
            {copyMessage}
          </p>
        </div>

        <div className="check-row">
          <input
            id={checkboxId}
            type="checkbox"
            checked={stored}
            required
            onChange={(event) => {
              setStored(event.target.checked);
              if (event.target.checked) setNeedsConfirm(false);
            }}
            aria-invalid={storedError ? true : undefined}
            aria-describedby={storedError ? errorId : undefined}
          />
          <label htmlFor={checkboxId}>{t('recovery-stored-label')}</label>
        </div>
        {storedError && (
          <p id={errorId} className="field-error">
            <Icon name="alert" className="field-error-icon" />
            {t('recovery-stored-required')}
          </p>
        )}

        <button type="submit" className="btn btn-primary">
          {t('action-continue')}
        </button>
      </form>
    </VaultShell>
  );
}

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
