// The vault methods of the mock backend.
import { CoreErrorException } from '../errors';
import type { BettermApi, RecoveryCodeView } from '../types';
import type { MockHelpers } from './helpers';
import { MOCK_RECOVERY_CODE, type MockState } from './state';
import { canonicalRecoveryCode, invalid } from './validate';

export function vaultMethods(state: MockState, helpers: MockHelpers): Pick<BettermApi, 'vaultStatus' | 'createVault' | 'unlockVault' | 'lockVault' | 'restoreVault'> {
  const { requireVault, cancelConnecting, forgetStaged } = helpers;
  return {
    async vaultStatus() {
      return state.vault.status;
    },
    async createVault(password) {
      if (state.vault.status !== 'absent') throw new CoreErrorException('vault-exists', null);
      if (password === '') invalid();
      state.vault.password = password;
      state.vault.status = 'unlocked';
      const view: RecoveryCodeView = { code: MOCK_RECOVERY_CODE };
      return view;
    },
    async unlockVault(password) {
      requireVault();
      if (state.vault.status === 'unlocked') return;
      if (password !== state.vault.password) throw new CoreErrorException('wrong-password', null);
      state.vault.status = 'unlocked';
    },
    async lockVault() {
      requireVault();
      state.vault.status = 'locked';
      // Like the core, a lock ends every connection still connecting, with vault-locked, and forgets every staged
      // Quick connect target.
      cancelConnecting(null, 'vault-locked');
      for (const host of [...state.hosts.values()]) forgetStaged(host);
    },
    async restoreVault(recoveryCode, newPassword) {
      requireVault();
      if (canonicalRecoveryCode(recoveryCode) !== MOCK_RECOVERY_CODE) {
        throw new CoreErrorException('recovery-invalid', null);
      }
      if (newPassword === '') invalid();
      state.vault.password = newPassword;
      state.vault.status = 'unlocked';
    },
  };
}
