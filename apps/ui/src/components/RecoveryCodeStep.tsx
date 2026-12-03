// The recovery code step of the create flow, rendered by CreateVault. The code is shown once: CreateVault drops it when
// this step closes. The master password and the recovery code live only in component state.
import { useId, useState, type FormEvent } from 'react';
import { useI18n } from '../i18n/loader';
import { formatRecoveryCode } from '../state/vault';
import { Icon } from './primitives';
import { VaultShell } from './VaultPrimitives';

interface RecoveryCodeStepProps {
  code: string;
  onContinue: () => void;
}

/**
 * The one-time recovery code (ADR 0006). The code is shown in a monospace box, with a Copy button. Continue needs the
 * confirmation checkbox. The parent drops the code when this step closes.
 */
export function RecoveryCodeStep({ code, onContinue }: RecoveryCodeStepProps) {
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
