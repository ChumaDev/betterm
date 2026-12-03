// The shared pieces of the vault screens. VaultShell is the frame (a centred column with the wordmark, and no sidebar or
// tabs), VaultBanner shows a backend failure, and VaultField is a labelled input with its hint and its error. The Touched
// type records which fields the user has left (blurred), for the screens that show an error after a blur.
import type { ReactNode, Ref } from 'react';
import { useI18n } from '../i18n/loader';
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

export type Touched = Record<string, boolean>;
