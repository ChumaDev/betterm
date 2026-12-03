// The host slide-over (docs/DESIGN.md section 5.5). It adds a host, or edits one when `editing` is set. An edit starts
// from the saved fields. Its secret fields stay empty, and an empty secret keeps the stored one. Validation runs on blur
// and on submit. The password and the key text live only in this component's state, and they are dropped when it
// closes. Nothing is written to disk. The fields are rendered by AddHostConnectionFields, AddHostLabelFields and
// AddHostLoginFields. All of the state stays here.
import { useId, useState, type FormEvent } from 'react';
import { toCoreError } from '../api/errors';
import { useApi } from '../api/ApiContext';
import type { HostView } from '../api/types';
import { failureText } from '../i18n/failure';
import { useI18n } from '../i18n/loader';
import {
  ADD_MODE,
  emptyHostForm,
  formFromHost,
  isFormDirty,
  validateHostForm,
  type FieldErrorId,
  type HostForm,
  type HostFormField,
  type HostFormMode,
} from '../state/hostForm';
import { firstInvalidField, saveHostForm } from '../state/hostFormSubmit';
import { ConfirmBody } from './ConfirmDialog';
import { Dialog } from './Dialog';
import type { HostFieldProps } from './AddHostFieldParts';
import { AddHostConnectionFields } from './AddHostConnectionFields';
import { AddHostLabelFields } from './AddHostLabelFields';
import { AddHostLoginFields } from './AddHostLoginFields';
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
    const first = firstInvalidField(validateHostForm(form, mode));
    if (first !== undefined) {
      document.getElementById(fieldId(first))?.focus();
      return;
    }
    setSaving(true);
    setFailure(null);
    try {
      onCreated(await saveHostForm(api, form, mode, editing?.id));
    } catch (thrown) {
      setFailure(failureText(t, toCoreError(thrown).code, form.name.trim()));
      setSaving(false);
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

  const fields: HostFieldProps = {
    t,
    ids,
    form,
    update,
    blur,
    errorFor,
    describedBy,
    fieldId,
    errorId,
    hintId,
  };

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
          <AddHostConnectionFields fields={fields} />
          <AddHostLabelFields fields={fields} groups={groups} tagDraft={tagDraft} setTagDraft={setTagDraft} />
          <AddHostLoginFields fields={fields} editing={editing !== undefined} />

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
