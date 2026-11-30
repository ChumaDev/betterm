//! The vault commands of the facade: status, create, unlock, lock and restore.

use std::time::Instant;

use betterm_secret::SecretString;
use betterm_vault::RecoveryCode;
use uuid::Uuid;

use crate::error::CoreError;
use crate::session::locked;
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

    /// Closes the vault and drops its key, which zeroizes. It leaves the open shells and SFTP sessions alone. Callers
    /// that lock for the user go through [`Betterm::lock_closing_sessions`] instead.
    pub fn lock_vault(&self) {
        self.vault.lock();
    }

    /// Closes every open shell and SFTP session, then locks the vault. The screen that shows the tabs leaves when the
    /// vault locks, so a session left open could be neither seen nor closed. The user's lock and the auto-lock both
    /// use this (ADR 0011, ruling 3A; docs/DESIGN.md section 5.3).
    pub async fn lock_closing_sessions(&self) {
        let shells: Vec<String> = locked(&self.sessions).keys().map(Uuid::to_string).collect();
        for id in shells {
            // A session that already ended may fail to close; the lock goes ahead regardless.
            let _ = self.session_close(&id).await;
        }
        for id in self.sftp.ids() {
            let _ = self.sftp_close(&id).await;
        }
        self.lock_vault();
    }

    /// Records that the user was active. The auto-lock count starts again from now (docs/DESIGN.md section 5.15).
    pub fn report_activity(&self) {
        locked(&self.idle).touch(Instant::now());
    }

    /// Locks the vault when auto-lock is due at `now`, and says whether it did. The lock closes the sessions first, as
    /// [`Betterm::lock_closing_sessions`] does.
    pub async fn auto_lock_at(&self, now: Instant) -> bool {
        let unlocked = matches!(self.vault_status(), VaultStatus::Unlocked);
        if !unlocked || !locked(&self.idle).is_due(now) {
            return false;
        }
        self.lock_closing_sessions().await;
        true
    }

    /// The auto-lock check that the shell runs on a timer. See [`Betterm::auto_lock_at`].
    pub async fn auto_lock(&self) -> bool {
        self.auto_lock_at(Instant::now()).await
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
