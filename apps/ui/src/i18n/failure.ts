// Maps a contract error code to the sentence a user reads (docs/DESIGN.md section 5.9). The copy names what happened,
// what Betterm did, and the next step, and it never blames the user. The host name is the display name only.
import type { TranslateFn } from './loader';

export function failureText(t: TranslateFn, code: string, host: string): string {
  switch (code) {
    case 'auth-failed':
      return t('error-auth-failed', { host });
    case 'unreachable':
      return t('error-unreachable', { host });
    case 'host-key-changed':
      return t('error-host-key-changed', { host });
    case 'host-key-rejected':
      return t('error-host-key-rejected', { host });
    case 'session-closed':
      return t('error-session-closed');
    case 'not-found':
      return t('error-not-found');
    case 'invalid-input':
      return t('error-invalid-input');
    case 'not-implemented':
      return t('error-not-implemented');
    default:
      return t('error-unknown');
  }
}
