// Maps a contract error code to the sentence a user reads (docs/DESIGN.md section 5.9). The copy names what happened,
// what Betterm did, and the next step, and it never blames the user. The host name is the display name only. The SFTP
// codes carry no name: their detail is null by contract, so the copy never shows a file name either.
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
    case 'sftp-failed':
      return t('error-sftp-failed');
    // A UI-only code: a folder that the server refuses to remove, which the server reports as sftp-failed.
    case 'sftp-folder-not-removed':
      return t('error-sftp-folder-not-removed');
    case 'path-exists':
      return t('error-path-exists');
    case 'permission-denied':
      return t('error-permission-denied');
    case 'sftp-closed':
      return t('error-sftp-closed');
    case 'invalid-path':
      return t('error-invalid-path');
    case 'vault-locked':
      return t('error-vault-locked');
    case 'vault-absent':
      return t('error-vault-absent');
    case 'vault-exists':
      return t('error-vault-exists');
    case 'vault-busy':
      return t('error-vault-busy');
    case 'wrong-password':
      return t('error-wrong-password');
    case 'recovery-invalid':
      return t('error-recovery-invalid');
    case 'vault-integrity':
      return t('error-vault-integrity');
    case 'vault-fork':
      return t('error-vault-fork');
    case 'fork-changed':
      return t('error-fork-changed');
    case 'vault-io':
      return t('error-vault-io');
    default:
      return t('error-unknown');
  }
}

/** The sentence that says why an entry in the SSH config was not imported (the import result dialog). */
export function skipReasonText(t: TranslateFn, reason: string): string {
  switch (reason) {
    case 'no-hostname':
      return t('skip-no-hostname');
    case 'passphrase-protected-key':
      return t('skip-passphrase-protected-key');
    case 'key-unreadable':
      return t('skip-key-unreadable');
    case 'include-not-supported':
      return t('skip-include-not-supported');
    case 'match-not-supported':
      return t('skip-match-not-supported');
    default:
      return t('skip-unknown');
  }
}
