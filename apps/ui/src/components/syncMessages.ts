// The sentence a user reads when a sync call fails (ADR 0011). Each code the sync screens meet has its own line, and any
// other code gets the general line, so an unexpected failure never shows a raw code.
import { toCoreError } from '../api/errors';
import type { TranslateFn } from '../i18n/loader';

export function syncFailureText(t: TranslateFn, thrown: unknown): string {
  switch (toCoreError(thrown).code) {
    case 'unreachable':
      return t('sync-error-unreachable');
    case 'vault-integrity':
      return t('sync-error-integrity');
    case 'recovery-invalid':
      return t('sync-error-recovery-invalid');
    case 'vault-exists':
      return t('sync-error-vault-exists');
    case 'vault-locked':
      return t('sync-error-vault-locked');
    case 'vault-absent':
      return t('sync-error-vault-absent');
    case 'invalid-input':
      return t('sync-error-invalid-input');
    case 'not-implemented':
      return t('sync-error-not-implemented');
    default:
      return t('sync-error-unknown');
  }
}
