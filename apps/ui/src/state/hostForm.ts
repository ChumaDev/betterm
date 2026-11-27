// The host form: its state, its validation and its conversion to the HostInput contract (docs/DESIGN.md 5.5). The same
// form adds a host and edits one. Validation runs on blur and on submit. Messages are Fluent message IDs, so the form
// shows the same text in each locale.
//
// Edit mode keeps the stored secret when the secret field stays empty and the authentication choice is unchanged. Then
// the input carries auth null, which the contract reads as "keep the stored secret" (only update_host accepts null).
import type { AuthKind, HostInput, HostView } from '../api/types';

export type AuthChoice = AuthKind;

export interface HostForm {
  name: string;
  hostname: string;
  port: string;
  username: string;
  group: string;
  tags: string[];
  auth: AuthChoice;
  password: string;
  keyPem: string;
  passphrase: string;
}

export type HostFormField = 'name' | 'hostname' | 'port' | 'username' | 'password' | 'keyPem';

/** The messages a field can show. None of them takes a placeholder, so each can be passed to t() without arguments. */
export type FieldErrorId =
  | 'error-name-required'
  | 'error-address-required'
  | 'error-port-range'
  | 'error-username-required'
  | 'error-password-required'
  | 'error-key-required'
  | 'error-key-format';

export type HostFormErrors = Partial<Record<HostFormField, FieldErrorId>>;

/** Add mode needs a credential. Edit mode may keep the stored one, so it names the stored authentication kind. */
export type HostFormMode = { kind: 'add' } | { kind: 'edit'; storedAuth: AuthKind };

export const ADD_MODE: HostFormMode = { kind: 'add' };

/** The form a host edit starts from: the saved fields, and empty secret fields that mean "keep". */
export function formFromHost(host: HostView): HostForm {
  return {
    name: host.name,
    hostname: host.hostname,
    port: String(host.port),
    username: host.username,
    group: host.group ?? '',
    tags: [...host.tags],
    auth: host.authKind,
    password: '',
    keyPem: '',
    passphrase: '',
  };
}

export function emptyHostForm(presetName = ''): HostForm {
  return {
    name: presetName,
    hostname: '',
    port: '22',
    username: '',
    group: '',
    tags: [],
    auth: 'password',
    password: '',
    keyPem: '',
    passphrase: '',
  };
}

/** A host name or an IPv4 or IPv6 address: letters, digits, dots, colons, hyphens and underscores, with no spaces. */
const ADDRESS_PATTERN = /^[A-Za-z0-9._:-]+$/;

/**
 * True when the form keeps the stored secret: edit mode, the same authentication kind as the host, and the secret
 * field left empty. Such a form sends auth null.
 */
export function keepsStoredSecret(form: HostForm, mode: HostFormMode = ADD_MODE): boolean {
  if (mode.kind === 'add' || form.auth !== mode.storedAuth) return false;
  return form.auth === 'password' ? form.password === '' : form.keyPem === '';
}

export function validateHostField(
  form: HostForm,
  field: HostFormField,
  mode: HostFormMode = ADD_MODE,
): FieldErrorId | undefined {
  switch (field) {
    case 'name':
      return form.name.trim() === '' ? 'error-name-required' : undefined;
    case 'hostname':
      return form.hostname.trim() === '' || !ADDRESS_PATTERN.test(form.hostname.trim())
        ? 'error-address-required'
        : undefined;
    case 'port': {
      const port = Number(form.port);
      return Number.isInteger(port) && port >= 1 && port <= 65535 && form.port.trim() !== ''
        ? undefined
        : 'error-port-range';
    }
    case 'username':
      return form.username.trim() === '' ? 'error-username-required' : undefined;
    case 'password':
      if (form.auth !== 'password' || keepsStoredSecret(form, mode)) return undefined;
      return form.password === '' ? 'error-password-required' : undefined;
    case 'keyPem': {
      if (form.auth !== 'key' || keepsStoredSecret(form, mode)) return undefined;
      if (form.keyPem.trim() === '') return 'error-key-required';
      return form.keyPem.includes('PRIVATE KEY') ? undefined : 'error-key-format';
    }
  }
}

/** Every field that has an error. An empty result means the form can be sent. */
export function validateHostForm(form: HostForm, mode: HostFormMode = ADD_MODE): HostFormErrors {
  const fields: HostFormField[] = ['name', 'hostname', 'port', 'username', 'password', 'keyPem'];
  const errors: HostFormErrors = {};
  for (const field of fields) {
    const message = validateHostField(form, field, mode);
    if (message) errors[field] = message;
  }
  return errors;
}

/** Adds a tag typed into the tag field. Tags are lower case, so a tag is trimmed and lower-cased first. Blank and repeated tags are ignored. */
export function addTag(tags: readonly string[], draft: string): string[] {
  const tag = draft.trim().toLowerCase();
  if (tag === '' || tags.includes(tag)) return [...tags];
  return [...tags, tag];
}

/** Builds the HostInput for the contract. Call it only after validateHostForm returns no errors. */
export function toHostInput(form: HostForm, mode: HostFormMode = ADD_MODE): HostInput {
  const group = form.group.trim();
  let auth: HostInput['auth'];
  if (keepsStoredSecret(form, mode)) {
    auth = null;
  } else if (form.auth === 'password') {
    auth = { kind: 'password', password: form.password };
  } else {
    auth = { kind: 'key', keyPem: form.keyPem, passphrase: form.passphrase === '' ? null : form.passphrase };
  }
  return {
    name: form.name.trim(),
    group: group === '' ? null : group,
    hostname: form.hostname.trim(),
    port: Number(form.port),
    username: form.username.trim(),
    tags: form.tags,
    auth,
  };
}

/**
 * True when the user has changed anything from the baseline. The baseline is the empty form for a new host, and the
 * saved fields for an edit, so closing the form asks before it discards the entry.
 */
export function isFormDirty(form: HostForm, baseline: HostForm = emptyHostForm()): boolean {
  return (Object.keys(baseline) as Array<keyof HostForm>).some((key) => {
    const current = form[key];
    const initial = baseline[key];
    if (Array.isArray(current) || Array.isArray(initial)) {
      return JSON.stringify(current) !== JSON.stringify(initial);
    }
    return current !== initial;
  });
}
