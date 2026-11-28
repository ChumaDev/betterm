//! The vault commands of the facade: status, create, unlock, lock and restore.

use betterm_secret::SecretString;
use betterm_vault::RecoveryCode;

use crate::error::CoreError;
use crate::vault::VaultStatus;

use super::Betterm;

impl Betterm {
    /// Whether the vault is absent, locked, or unlocked.
    #[must_use]
    pub fn vault_status(&self) -> VaultStatus {
        self.vault.status()
    }

    /// Creates the vault at the configured path with `password`, and opens it. It returns the recovery code, which
    /// the caller shows once. The core keeps no copy of it.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is at the path, and `vault-io` when the file cannot be written or no path
    /// is configured. Nothing changes on error.
    pub fn create_vault(&self, password: SecretString) -> Result<RecoveryCode, CoreError> {
        self.vault.create(password)
    }

    /// Opens the vault with `password`. An open vault stays open, and its password is not checked again.
    ///
    /// # Errors
    ///
    /// Returns `wrong-password` when the password does not open the vault, `vault-absent` when there is no vault,
    /// `vault-integrity` when the file fails its check, and `vault-io` when it cannot be read.
    pub fn unlock_vault(&self, password: SecretString) -> Result<(), CoreError> {
        self.vault.unlock(password)
    }

    /// Closes the vault and drops its key, which zeroizes. The open shells and SFTP sessions stay open.
    pub fn lock_vault(&self) {
        self.vault.lock();
    }

    /// Opens the vault with its recovery code and sets a new password. The records do not change, and the old
    /// password stops working.
    ///
    /// # Errors
    ///
    /// Returns `recovery-invalid` when the code is malformed or does not open this vault, and `vault-absent` when
    /// there is no vault. On error the vault keeps its state.
    pub fn restore_vault(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        self.vault.restore(recovery_code, new_password)
    }
}
