// The parts every field section of the host form shares: the props AddHostDialog passes down, and the message a field
// shows under its input. The state stays in AddHostDialog. A section renders from these props and reports changes
// back through them.
import type { TranslateFn } from '../i18n/loader';
import type { FieldErrorId, HostForm, HostFormField } from '../state/hostForm';
import { Icon } from './primitives';

/** What AddHostDialog passes to each field section. */
export interface HostFieldProps {
  t: TranslateFn;
  /** The useId value that prefixes every DOM id in the form. */
  ids: string;
  form: HostForm;
  update: <K extends keyof HostForm>(key: K, value: HostForm[K]) => void;
  blur: (field: HostFormField) => void;
  /** The message for a field, shown once the user has left it or tried to submit. */
  errorFor: (field: HostFormField) => FieldErrorId | undefined;
  /** aria-describedby for a field: its hint, then its error when one shows. */
  describedBy: (field: HostFormField, withHint: boolean) => string | undefined;
  fieldId: (name: string) => string;
  errorId: (field: string) => string;
  hintId: (field: string) => string;
}

export function FieldError({ id, message, t }: { id: string; message: FieldErrorId | undefined; t: TranslateFn }) {
  if (message === undefined) return null;
  return (
    <p id={id} className="field-error">
      <Icon name="alert" className="field-error-icon" />
      {t(message)}
    </p>
  );
}
