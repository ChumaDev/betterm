// The labels of the conflict review (docs/DESIGN.md section 5.14). Every field name and enumerated value that the core's
// fields.rs can produce has a message key that en-US defines, so no core name reaches the screen as it came. A name this
// build does not know reads as it came.
import { describe, expect, it } from 'vitest';
import { forkFieldText, forkItemText, forkValueText } from '../src/components/forkMessages';
import type { TranslateFn } from '../src/i18n/loader';
import { MESSAGE_IDS } from '../src/i18n/messages.gen';

/** The field names that fields.rs produces, over every item kind, plain and secret. */
const CORE_FIELD_NAMES = [
  'name',
  'hostname',
  'port',
  'tags',
  'username',
  'group',
  'key',
  'auth',
  'label',
  'ssh_key',
  'password',
  'pem',
  'passphrase',
  'body',
  'algorithm',
  'public_key',
  'fingerprint',
  'first_seen',
  'last_verified',
  'replaced_at',
  'host',
  'kind',
  'bind_address',
  'bind_port',
  'target_host',
  'target_port',
  'value',
];

/** A translator that answers with the message id, so a test sees which key a label uses. */
const keyOf = ((id: string) => id) as unknown as TranslateFn;

describe('fork review labels', () => {
  it('gives every field name the core produces a message key that en-US defines', () => {
    for (const name of CORE_FIELD_NAMES) {
      const key = forkFieldText(keyOf, name);
      expect(key, name).not.toBe(name);
      expect(MESSAGE_IDS, name).toContain(key);
    }
  });

  it('gives each enumerated value its own key, and leaves every other value as it came', () => {
    expect(forkValueText(keyOf, 'auth', 'prompt')).toBe('fork-auth-prompt');
    expect(forkValueText(keyOf, 'auth', 'agent')).toBe('fork-auth-agent');
    expect(forkValueText(keyOf, 'auth', 'password')).toBe('fork-auth-password');
    expect(forkValueText(keyOf, 'auth', 'key')).toBe('fork-auth-key');
    expect(forkValueText(keyOf, 'kind', 'local')).toBe('fork-forward-local');
    expect(forkValueText(keyOf, 'kind', 'remote')).toBe('fork-forward-remote');
    expect(forkValueText(keyOf, 'hostname', 'password')).toBe('password');
    expect(forkValueText(keyOf, 'auth', 'unknown')).toBe('unknown');
  });

  it('falls back to the raw name for a field name this build does not know', () => {
    expect(forkFieldText(keyOf, 'future_field')).toBe('future_field');
  });

  it('names an item by its name field, and by its type when no content version has one', () => {
    const named = [
      { headId: 'a', deleted: false, fields: [{ name: 'name', value: 'api-01' }], secretFields: [] },
      { headId: 'b', deleted: true, fields: [], secretFields: [] },
    ];
    expect(forkItemText(keyOf, 'host', named)).toBe('api-01');
    // A deleted version never names the item, and a blank name does not either.
    const blank = [{ headId: 'a', deleted: false, fields: [{ name: 'name', value: '  ' }], secretFields: [] }];
    expect(forkItemText(keyOf, 'host', blank)).toBe('fork-kind-host');
    const label = [{ headId: 'a', deleted: false, fields: [{ name: 'label', value: 'ops' }], secretFields: [] }];
    expect(forkItemText(keyOf, 'identity', label)).toBe('fork-kind-identity');
  });
});
