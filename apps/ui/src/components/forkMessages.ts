// The words of the fork review (docs/DESIGN.md section 5.14): the names of the kinds of forked item, the label of each field
// name that the core's fields.rs produces, the words of its enumerated values, and the name a confirmation gives an item.
// The core sends kebab-case kinds and snake_case field names. A name or value this build does not know reads as it came.
import type { ForkHeadView, ForkKind } from '../api/types';
import type { TranslateFn } from '../i18n/loader';

export function forkKindText(t: TranslateFn, kind: ForkKind): string {
  switch (kind) {
    case 'group':
      return t('fork-kind-group');
    case 'host':
      return t('fork-kind-host');
    case 'identity':
      return t('fork-kind-identity');
    case 'ssh-key':
      return t('fork-kind-ssh-key');
    case 'snippet':
      return t('fork-kind-snippet');
    case 'known-host':
      return t('fork-kind-known-host');
    case 'port-forward':
      return t('fork-kind-port-forward');
    case 'setting':
      return t('fork-kind-setting');
    default:
      return t('fork-kind-other');
  }
}

/** The label of a field name, as fields.rs names it. A name this build does not know reads as it came. */
export function forkFieldText(t: TranslateFn, name: string): string {
  switch (name) {
    case 'name':
      return t('fork-field-name');
    case 'hostname':
      return t('fork-field-hostname');
    case 'port':
      return t('fork-field-port');
    case 'tags':
      return t('fork-field-tags');
    case 'username':
      return t('fork-field-username');
    case 'group':
      return t('fork-field-group');
    case 'key':
      return t('fork-field-key');
    case 'auth':
      return t('fork-field-auth');
    case 'label':
      return t('fork-field-label');
    case 'ssh_key':
      return t('fork-field-ssh-key');
    case 'password':
      return t('fork-field-password');
    case 'pem':
      return t('fork-field-pem');
    case 'passphrase':
      return t('fork-field-passphrase');
    case 'body':
      return t('fork-field-body');
    case 'algorithm':
      return t('fork-field-algorithm');
    case 'public_key':
      return t('fork-field-public-key');
    case 'fingerprint':
      return t('fork-field-fingerprint');
    case 'first_seen':
      return t('fork-field-first-seen');
    case 'last_verified':
      return t('fork-field-last-verified');
    case 'replaced_at':
      return t('fork-field-replaced-at');
    case 'host':
      return t('fork-field-host');
    case 'kind':
      return t('fork-field-kind');
    case 'bind_address':
      return t('fork-field-bind-address');
    case 'bind_port':
      return t('fork-field-bind-port');
    case 'target_host':
      return t('fork-field-target-host');
    case 'target_port':
      return t('fork-field-target-port');
    case 'value':
      return t('fork-field-value');
    default:
      return name;
  }
}

/** The word of an enumerated value. Only `auth` and the port-forward `kind` are enumerated; any other value reads as it came. */
export function forkValueText(t: TranslateFn, field: string, value: string): string {
  if (field === 'auth') {
    switch (value) {
      case 'prompt':
        return t('fork-auth-prompt');
      case 'agent':
        return t('fork-auth-agent');
      case 'password':
        return t('fork-auth-password');
      case 'key':
        return t('fork-auth-key');
      default:
        return value;
    }
  }
  if (field === 'kind') {
    switch (value) {
      case 'local':
        return t('fork-forward-local');
      case 'remote':
        return t('fork-forward-remote');
      default:
        return value;
    }
  }
  return value;
}

/**
 * The name a confirmation gives an item: the name field of a version that has content, or else the type of the item when
 * no content version has a name, as an identity or a port forward has none.
 */
export function forkItemText(t: TranslateFn, kind: ForkKind, heads: readonly ForkHeadView[]): string {
  for (const head of heads) {
    if (head.deleted) continue;
    const name = head.fields.find((field) => field.name === 'name')?.value;
    if (name !== undefined && name.trim() !== '') return name;
  }
  return forkKindText(t, kind);
}
