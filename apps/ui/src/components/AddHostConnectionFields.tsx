// The connection section of the host form: the name, then the address, the port and the user name. It renders from the
// props AddHostDialog passes down and holds no state of its own.
import { FieldError, type HostFieldProps } from './AddHostFieldParts';

export function AddHostConnectionFields({ fields }: { fields: HostFieldProps }) {
  const { t, form, update, blur, errorFor, describedBy, fieldId, errorId, hintId } = fields;
  return (
    <>
      <div className="field">
        <label htmlFor={fieldId('name')}>{t('field-name')}</label>
        <input
          id={fieldId('name')}
          data-initial-focus
          value={form.name}
          onChange={(event) => update('name', event.target.value)}
          onBlur={() => blur('name')}
          autoComplete="off"
          aria-invalid={errorFor('name') ? true : undefined}
          aria-describedby={describedBy('name', false)}
        />
        <FieldError id={errorId('name')} message={errorFor('name')} t={t} />
      </div>

      <div className="field-row">
        <div className="field field-grow">
          <label htmlFor={fieldId('hostname')}>{t('field-hostname')}</label>
          <input
            id={fieldId('hostname')}
            value={form.hostname}
            onChange={(event) => update('hostname', event.target.value)}
            onBlur={() => blur('hostname')}
            autoComplete="off"
            spellCheck={false}
            className="mono"
            aria-invalid={errorFor('hostname') ? true : undefined}
            aria-describedby={describedBy('hostname', true)}
          />
          <p id={hintId('hostname')} className="field-hint">
            {t('field-hostname-hint')}
          </p>
          <FieldError id={errorId('hostname')} message={errorFor('hostname')} t={t} />
        </div>
        <div className="field field-port">
          <label htmlFor={fieldId('port')}>{t('field-port')}</label>
          <input
            id={fieldId('port')}
            value={form.port}
            onChange={(event) => update('port', event.target.value)}
            onBlur={() => blur('port')}
            inputMode="numeric"
            className="mono"
            aria-invalid={errorFor('port') ? true : undefined}
            aria-describedby={describedBy('port', false)}
          />
          <FieldError id={errorId('port')} message={errorFor('port')} t={t} />
        </div>
      </div>

      <div className="field">
        <label htmlFor={fieldId('username')}>{t('field-username')}</label>
        <input
          id={fieldId('username')}
          value={form.username}
          onChange={(event) => update('username', event.target.value)}
          onBlur={() => blur('username')}
          autoComplete="off"
          spellCheck={false}
          aria-invalid={errorFor('username') ? true : undefined}
          aria-describedby={describedBy('username', false)}
        />
        <FieldError id={errorId('username')} message={errorFor('username')} t={t} />
      </div>
    </>
  );
}
