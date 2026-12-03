//! The vault commands of the facade: status, create, unlock, lock and restore.

use std::time::Instant;

use betterm_secret::SecretString;
use betterm_vault::RecoveryCode;

use crate::error::{CoreError, ErrorCode};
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
        self.create_vault_at(password, Instant::now())
    }

    /// Creates the vault as [`Betterm::create_vault`] does, and starts the auto-lock count at `now`.
    pub(super) fn create_vault_at(
        &self,
        password: SecretString,
        now: Instant,
    ) -> Result<RecoveryCode, CoreError> {
        let code = self.vault.create(password)?;
        locked(&self.idle).touch(now);
        Ok(code)
    }

    /// Opens the vault with `password`. An open vault stays open, and its password is not checked again.
    ///
    /// # Errors
    ///
    /// Returns `wrong-password` when the password does not open the vault, `vault-absent` when there is no vault,
    /// `vault-integrity` when the file fails its check, and `vault-io` when it cannot be read.
    pub fn unlock_vault(&self, password: SecretString) -> Result<(), CoreError> {
        self.unlock_vault_at(password, Instant::now())
    }

    /// Opens the vault as [`Betterm::unlock_vault`] does, and starts the auto-lock count at `now`. Without this, a vault
    /// unlocked after a long lock would be locked again on the next check.
    pub(super) fn unlock_vault_at(
        &self,
        password: SecretString,
        now: Instant,
    ) -> Result<(), CoreError> {
        self.vault.unlock(password)?;
        locked(&self.idle).touch(now);
        Ok(())
    }

    /// Closes the vault and drops its key, which zeroizes. It cancels every connection attempt that is still connecting,
    /// with `vault-locked`, and it forgets the staged Quick connect targets. It leaves the open shells and SFTP sessions
    /// alone. Callers that lock for the user go through [`Betterm::lock_closing_sessions`] instead.
    pub fn lock_vault(&self) {
        self.vault.lock();
        // A lock cancels every attempt that is still connecting, so no password is handed to the SSH layer after it, and
        // it forgets the staged Quick connect targets with the vault's keys.
        self.attempts.cancel_all(ErrorCode::VaultLocked);
        self.forget_all_quick();
    }

    /// Whether the vault is open now. The session tables check it under their own locks.
    pub(super) fn vault_is_open(&self) -> bool {
        matches!(self.vault_status(), VaultStatus::Unlocked)
    }

    /// Locks the vault and closes every open shell and SFTP session (ADR 0011, ruling 3A). The vault locks first, so a
    /// connect that finishes after this point sees the lock under the table lock and closes its own session. The
    /// sessions leave their tables at once and close on tasks of their own, so a stalled remote host cannot stop the lock.
    pub async fn lock_closing_sessions(&self) {
        self.lock_vault();
        let shells: Vec<_> = locked(&self.sessions)
            .drain()
            .filter_map(|(_, entry)| entry.shell)
            .collect();
        for shell in shells {
            tokio::spawn(async move {
                let _ = shell.close().await;
            });
        }
        for client in self.sftp.drain() {
            tokio::spawn(async move {
                let _ = client.close().await;
            });
        }
    }

    /// Records that the user was active. The auto-lock count starts again from now (docs/DESIGN.md section 5.15).
    pub fn report_activity(&self) {
        locked(&self.idle).touch(Instant::now());
    }

    /// Locks the vault when auto-lock is due at `now`, and says whether it did. The lock closes the sessions first, as
    /// [`Betterm::lock_closing_sessions`] does.
    pub async fn auto_lock_at(&self, now: Instant) -> bool {
        if !self.vault_is_open() || !locked(&self.idle).is_due(now) {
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
        self.restore_vault_at(recovery_code, new_password, Instant::now())
    }

    /// Restores the vault as [`Betterm::restore_vault`] does, and starts the auto-lock count at `now`.
    pub(super) fn restore_vault_at(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
        now: Instant,
    ) -> Result<(), CoreError> {
        self.vault.restore(recovery_code, new_password)?;
        locked(&self.idle).touch(now);
        Ok(())
    }
}
