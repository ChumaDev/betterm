// Submitting the host form: which field gets focus when the form has errors, and the call that saves a valid form as a
// host. The API is passed in, so this module has no React and no provider.
import type { BettermApi, HostView } from '../api/types';
import { toHostInput, type HostForm, type HostFormErrors, type HostFormField, type HostFormMode } from './hostForm';

/** The order the fields appear in. Submit moves focus to the first field that has an error. */
const FIELD_ORDER: HostFormField[] = ['name', 'hostname', 'port', 'username', 'password', 'keyPem'];

/** The first field, in screen order, that has an error. Undefined when the form can be sent. */
export function firstInvalidField(errors: HostFormErrors): HostFormField | undefined {
  return FIELD_ORDER.find((field) => errors[field] !== undefined);
}

/** Saves the form as a new host when `editingId` is unset, and as an update of that host otherwise. */
export async function saveHostForm(
  api: BettermApi,
  form: HostForm,
  mode: HostFormMode,
  editingId: string | undefined,
): Promise<HostView> {
  const input = toHostInput(form, mode);
  const host = editingId !== undefined ? await api.updateHost(editingId, input) : await api.addHost(input);
  return host;
}
