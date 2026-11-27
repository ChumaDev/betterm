// The Add host form: its state, its validation and its conversion to the HostInput contract (docs/DESIGN.md 5.5).
// Validation runs on blur and on submit. Messages are Fluent message IDs, so the form shows the same text in each locale.
import type { HostInput } from '../api/types';

export type AuthChoice = 'password' | 'key';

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

export function validateHostField(form: HostForm, field: HostFormField): FieldErrorId | undefined {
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
      return form.auth === 'password' && form.password === '' ? 'error-password-required' : undefined;
    case 'keyPem': {
      if (form.auth !== 'key') return undefined;
      if (form.keyPem.trim() === '') return 'error-key-required';
      return form.keyPem.includes('PRIVATE KEY') ? undefined : 'error-key-format';
    }
  }
}

/** Every field that has an error. An empty result means the form can be sent. */
export function validateHostForm(form: HostForm): HostFormErrors {
  const fields: HostFormField[] = ['name', 'hostname', 'port', 'username', 'password', 'keyPem'];
  const errors: HostFormErrors = {};
  for (const field of fields) {
    const message = validateHostField(form, field);
    if (message) errors[field] = message;
  }
  return errors;
}

/** Adds a tag typed into the tag field. Blank and repeated tags are ignored. */
export function addTag(tags: readonly string[], draft: string): string[] {
  const tag = draft.trim();
  if (tag === '' || tags.includes(tag)) return [...tags];
  return [...tags, tag];
}

/** Builds the HostInput for the contract. Call it only after validateHostForm returns no errors. */
export function toHostInput(form: HostForm): HostInput {
  const group = form.group.trim();
  const auth: HostInput['auth'] =
    form.auth === 'password'
      ? { kind: 'password', password: form.password }
      : { kind: 'key', keyPem: form.keyPem, passphrase: form.passphrase === '' ? null : form.passphrase };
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

/** True when the user has entered anything, so closing the form should ask before it discards the entry. */
export function isFormDirty(form: HostForm): boolean {
  const blank = emptyHostForm();
  return (Object.keys(blank) as Array<keyof HostForm>).some((key) => {
    const current = form[key];
    const initial = blank[key];
    if (Array.isArray(current) || Array.isArray(initial)) {
      return JSON.stringify(current) !== JSON.stringify(initial);
    }
    return current !== initial;
  });
}
