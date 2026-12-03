// The login section of the host form: the authentication choice, then either the password or the private key with its
// passphrase. An edit may keep the stored secret, so its secret fields start empty (see state/hostForm.ts).
import { FieldError, type HostFieldProps } from './AddHostFieldParts';

interface AddHostLoginFieldsProps {
  fields: HostFieldProps;
  /** True when AddHostDialog is editing a saved host. */
  editing: boolean;
}

export function AddHostLoginFields({ fields, editing }: AddHostLoginFieldsProps) {
  const { t, form, update, blur, errorFor, describedBy, ids, fieldId, errorId, hintId } = fields;
  return (
    <>
      <fieldset className="field-set">
        <legend>{t('field-auth')}</legend>
        <label className="choice">
          <input
            type="radio"
            name={`${ids}-auth`}
            checked={form.auth === 'password'}
            onChange={() => update('auth', 'password')}
          />
          {t('auth-password')}
        </label>
        <label className="choice">
          <input
            type="radio"
            name={`${ids}-auth`}
            checked={form.auth === 'key'}
            onChange={() => update('auth', 'key')}
          />
          {t('auth-key')}
        </label>
      </fieldset>

      {form.auth === 'password' ? (
        <div className="field">
          <label htmlFor={fieldId('password')}>{t('field-password')}</label>
          <input
            id={fieldId('password')}
            type="password"
            value={form.password}
            onChange={(event) => update('password', event.target.value)}
            onBlur={() => blur('password')}
            autoComplete="new-password"
            placeholder={editing ? t('field-password-keep') : undefined}
            aria-invalid={errorFor('password') ? true : undefined}
            aria-describedby={describedBy('password', false)}
          />
          <FieldError id={errorId('password')} message={errorFor('password')} t={t} />
        </div>
      ) : (
        <>
          <div className="field">
            <label htmlFor={fieldId('keyPem')}>{t('field-key')}</label>
            <textarea
              id={fieldId('keyPem')}
              className="mono key-input"
              rows={6}
              value={form.keyPem}
              onChange={(event) => update('keyPem', event.target.value)}
              onBlur={() => blur('keyPem')}
              spellCheck={false}
              autoComplete="off"
              placeholder={editing ? t('field-key-keep') : undefined}
              aria-invalid={errorFor('keyPem') ? true : undefined}
              aria-describedby={describedBy('keyPem', true)}
            />
            <p id={hintId('keyPem')} className="field-hint">
              {t('field-key-hint')}
            </p>
            <FieldError id={errorId('keyPem')} message={errorFor('keyPem')} t={t} />
          </div>
          {/* An edit that keeps the stored key has no passphrase to give, so the field appears with a new key. */}
          {(!editing || form.keyPem !== '') && (
            <div className="field">
              <label htmlFor={fieldId('passphrase')}>{t('field-passphrase')}</label>
              <input
                id={fieldId('passphrase')}
                type="password"
                value={form.passphrase}
                onChange={(event) => update('passphrase', event.target.value)}
                autoComplete="new-password"
                aria-describedby={hintId('passphrase')}
              />
              <p id={hintId('passphrase')} className="field-hint">
                {t('field-passphrase-hint')}
              </p>
            </div>
          )}
        </>
      )}
    </>
  );
}
