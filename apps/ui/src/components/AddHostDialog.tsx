// The host slide-over (docs/DESIGN.md section 5.5). It adds a host, or edits one when `editing` is set. An edit starts
// from the saved fields. Its secret fields stay empty, and an empty secret keeps the stored one. Validation runs on blur
// and on submit. The password and the key text live only in this component's state, and they are dropped when it
// closes. Nothing is written to disk.
import { useId, useState, type FormEvent, type KeyboardEvent } from 'react';
import { toCoreError } from '../api/errors';
import { useApi } from '../api/ApiContext';
import type { HostView } from '../api/types';
import { failureText } from '../i18n/failure';
import type { TranslateFn } from '../i18n/loader';
import { useI18n } from '../i18n/loader';
import {
  ADD_MODE,
  addTag,
  emptyHostForm,
  formFromHost,
  isFormDirty,
  toHostInput,
  validateHostForm,
  type FieldErrorId,
  type HostForm,
  type HostFormField,
  type HostFormMode,
} from '../state/hostForm';
import { ConfirmBody } from './ConfirmDialog';
import { Dialog } from './Dialog';
import { Icon, IconButton, cx } from './primitives';

interface AddHostDialogProps {
  /** The label a new host starts with, such as the text typed in the palette. */
  presetName: string;
  groups: string[];
  /** Called with the saved host: the new one for an add, the updated one for an edit. */
  onCreated: (host: HostView) => void;
  onClose: () => void;
  /** The host being edited. Unset means a new host. */
  editing?: HostView;
}

/** The order the fields appear in. Submit moves focus to the first field that has an error. */
const FIELD_ORDER: HostFormField[] = ['name', 'hostname', 'port', 'username', 'password', 'keyPem'];

export function AddHostDialog({ presetName, groups, onCreated, onClose, editing }: AddHostDialogProps) {
  const { t } = useI18n();
  const api = useApi();
  const ids = useId();
  // The baseline is what the form held when it opened. Closing asks before it discards any change from it.
  const [baseline] = useState<HostForm>(() => (editing ? formFromHost(editing) : emptyHostForm()));
  const [form, setForm] = useState<HostForm>(() => (editing ? formFromHost(editing) : emptyHostForm(presetName)));
  const mode: HostFormMode = editing ? { kind: 'edit', storedAuth: editing.authKind } : ADD_MODE;
  const [touched, setTouched] = useState<Partial<Record<HostFormField, boolean>>>({});
  const [submitted, setSubmitted] = useState(false);
  const [tagDraft, setTagDraft] = useState('');
  const [saving, setSaving] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  const errors = validateHostForm(form, mode);
  const headingId = `${ids}-title`;
  const fieldId = (name: string) => `${ids}-${name}`;
  const errorId = (field: string) => `${fieldId(field)}-error`;
  const hintId = (field: string) => `${fieldId(field)}-hint`;

  /** The message for a field, shown once the user has left it or tried to submit. */
  const errorFor = (field: HostFormField): FieldErrorId | undefined =>
    touched[field] || submitted ? errors[field] : undefined;

  /** aria-describedby for a field: its hint, then its error when one shows. */
  const describedBy = (field: HostFormField, withHint: boolean): string | undefined => {
    const parts = [withHint ? hintId(field) : null, errorFor(field) ? errorId(field) : null].filter(Boolean);
    return parts.length > 0 ? parts.join(' ') : undefined;
  };

  function update<K extends keyof HostForm>(key: K, value: HostForm[K]) {
    setForm((current) => ({ ...current, [key]: value }));
  }

  function blur(field: HostFormField) {
    setTouched((current) => ({ ...current, [field]: true }));
  }

  function handleClose() {
    if (confirming) {
      setConfirming(false);
      return;
    }
    if (isFormDirty(form, baseline)) {
      setConfirming(true);
      return;
    }
    onClose();
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitted(true);
    const current = validateHostForm(form, mode);
    const first = FIELD_ORDER.find((field) => current[field] !== undefined);
    if (first !== undefined) {
      document.getElementById(fieldId(first))?.focus();
      return;
    }
    setSaving(true);
    setFailure(null);
    try {
      const input = toHostInput(form, mode);
      const host = editing ? await api.updateHost(editing.id, input) : await api.addHost(input);
      onCreated(host);
    } catch (thrown) {
      setFailure(failureText(t, toCoreError(thrown).code, form.name.trim()));
      setSaving(false);
    }
  }

  function handleTagKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter') {
      event.preventDefault();
      update('tags', addTag(form.tags, tagDraft));
      setTagDraft('');
    } else if (event.key === 'Backspace' && tagDraft === '' && form.tags.length > 0) {
      update('tags', form.tags.slice(0, -1));
    }
  }

  if (confirming) {
    return (
      <Dialog labelledBy={headingId} onClose={handleClose} variant="panel">
        <ConfirmBody
          titleId={headingId}
          title={t('add-host-discard-title')}
          body={editing ? t('edit-host-discard-body') : t('add-host-discard-body')}
          cancelLabel={t('action-keep-editing')}
          confirmLabel={t('action-discard-changes')}
          onCancel={() => setConfirming(false)}
          onConfirm={onClose}
        />
      </Dialog>
    );
  }

  return (
    <Dialog labelledBy={headingId} onClose={handleClose} variant="panel">
      <form className="panel-form" onSubmit={submit} noValidate>
        <header className="panel-head">
          <h2 id={headingId} className="dialog-title">
            {editing ? t('edit-host-title') : t('add-host-title')}
          </h2>
          <IconButton icon="close" label={t('action-close')} onClick={handleClose} />
        </header>

        <div className="panel-body">
          <p className="muted small">{t('add-host-memory-note')}</p>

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

          <div className="field">
            <label htmlFor={fieldId('group')}>{t('field-group')}</label>
            <input
              id={fieldId('group')}
              value={form.group}
              onChange={(event) => update('group', event.target.value)}
              list={`${ids}-groups`}
              aria-describedby={hintId('group')}
              autoComplete="off"
            />
            <datalist id={`${ids}-groups`}>
              {groups.map((group) => (
                <option key={group} value={group} />
              ))}
            </datalist>
            <p id={hintId('group')} className="field-hint">
              {t('field-group-hint')}
            </p>
          </div>

          <div className="field">
            <label htmlFor={fieldId('tags')}>{t('field-tags')}</label>
            <div className="chip-input">
              {form.tags.map((tag) => (
                <span key={tag} className="chip">
                  {tag}
                  <button
                    type="button"
                    className="chip-remove"
                    aria-label={t('tag-remove', { tag })}
                    onClick={() => update('tags', form.tags.filter((item) => item !== tag))}
                  >
                    <Icon name="close" />
                  </button>
                </span>
              ))}
              <input
                id={fieldId('tags')}
                className="chip-draft"
                value={tagDraft}
                onChange={(event) => setTagDraft(event.target.value)}
                onKeyDown={handleTagKey}
                aria-describedby={hintId('tags')}
                autoComplete="off"
              />
            </div>
            <p id={hintId('tags')} className="field-hint">
              {t('field-tags-hint')}
            </p>
          </div>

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
              {(editing === undefined || form.keyPem !== '') && (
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

          {failure !== null && (
            <div className="banner banner-danger" role="alert">
              <Icon name="alert" className="banner-icon" />
              <p>{failure}</p>
            </div>
          )}
        </div>

        <footer className="panel-foot">
          <button type="button" className="btn btn-ghost" onClick={handleClose}>
            {t('action-cancel')}
          </button>
          <button type="submit" className={cx('btn', 'btn-primary')} disabled={saving}>
            {t('action-save-host')}
          </button>
        </footer>
      </form>
    </Dialog>
  );
}

function FieldError({ id, message, t }: { id: string; message: FieldErrorId | undefined; t: TranslateFn }) {
  if (message === undefined) return null;
  return (
    <p id={id} className="field-error">
      <Icon name="alert" className="field-error-icon" />
      {t(message)}
    </p>
  );
}
