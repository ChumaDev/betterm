//! The vault slot: the open vault, if there is one, and the rules for create, unlock, lock, and restore.
//!
//! The slot is shared by the facade and by the host key verifiers, so a host command and a key check see the same
//! state. Every method takes the lock, and none awaits while it holds it. A closure given to [`VaultSlot::with_open`]
//! must not call back into the slot, or it deadlocks.
//!
//! The vault path is set at construction. It is never logged, and no error or view carries it (CLAUDE.md rule 5).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use betterm_crypto::KdfParams;
use betterm_secret::SecretString;
use betterm_vault::{RecoveryCode, Vault, VaultError};
use serde::Serialize;

use crate::error::{CoreError, ErrorCode};
use crate::session::locked;

/// Whether a vault exists and whether it is open. It serializes as `"absent"`, `"locked"`, or `"unlocked"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VaultStatus {
    /// No vault file is at the configured path, or no path is configured.
    Absent,
    /// A vault file exists and is not open. Hosts and known hosts cannot be read or written.
    Locked,
    /// The vault is open.
    Unlocked,
}

/// The vault file at a configured path, and the open vault. The KDF costs are the ones a new vault is created with.
pub(crate) struct VaultSlot {
    path: Option<PathBuf>,
    kdf: KdfParams,
    open: Mutex<Option<Vault>>,
}

impl VaultSlot {
    /// A slot for the file at `path`, or a slot with no file when `path` is `None`. Nothing is read here.
    pub(crate) fn new(path: Option<PathBuf>, kdf: KdfParams) -> Self {
        Self {
            path,
            kdf,
            open: Mutex::new(None),
        }
    }

    /// Whether a vault exists, and whether it is open.
    pub(crate) fn status(&self) -> VaultStatus {
        if locked(&self.open).is_some() {
            VaultStatus::Unlocked
        } else if self.file_exists() {
            VaultStatus::Locked
        } else {
            VaultStatus::Absent
        }
    }

    /// Creates the vault file with `password`, opens it, and returns the recovery code. The code is returned once.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is at the path, and `vault-io` when the file cannot be written or no path
    /// is configured. Nothing changes on error.
    pub(crate) fn create(&self, password: SecretString) -> Result<RecoveryCode, CoreError> {
        let mut open = locked(&self.open);
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| CoreError::of(ErrorCode::VaultIo))?;
        let (vault, code) =
            Vault::create_with_kdf(path, password, self.kdf).map_err(CoreError::from)?;
        *open = Some(vault);
        Ok(code)
    }

    /// Opens the vault with `password`. An open vault stays open, and the password is not checked again.
    ///
    /// # Errors
    ///
    /// Returns `wrong-password` for a password that does not open the vault, `vault-absent` when there is no file,
    /// `vault-integrity` for a file that fails its check, and `vault-io` for a read failure.
    pub(crate) fn unlock(&self, password: SecretString) -> Result<(), CoreError> {
        let mut open = locked(&self.open);
        if open.is_some() {
            return Ok(());
        }
        let path = self.existing_path()?;
        *open = Some(Vault::open(path, password).map_err(open_error)?);
        Ok(())
    }

    /// Closes the vault. Dropping it drops the Vault Key, which zeroizes. Open sessions stay open.
    pub(crate) fn lock(&self) {
        drop(locked(&self.open).take());
    }

    /// Opens the vault with its recovery code and sets a new password (ADR 0006). On error the state does not change.
    ///
    /// # Errors
    ///
    /// Returns `recovery-invalid` for a code that is malformed or does not open this vault, `vault-absent` when
    /// there is no file, and the other codes of [`VaultSlot::unlock`] for the rest.
    pub(crate) fn restore(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let mut open = locked(&self.open);
        let path = self.existing_path()?;
        *open = Some(Vault::restore(path, recovery_code, new_password).map_err(open_error)?);
        Ok(())
    }

    /// Runs `action` on the open vault. While the vault is locked or absent, `action` does not run, and the error
    /// is `vault-locked` or `vault-absent`.
    ///
    /// # Errors
    ///
    /// Returns the gate error, or the error of `action`.
    pub(crate) fn with_open<T>(
        &self,
        action: impl FnOnce(&mut Vault) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let mut open = locked(&self.open);
        match open.as_mut() {
            Some(vault) => action(vault),
            None => Err(self.closed_error()),
        }
    }

    /// The path, when there is one. Without a path there is no vault, so the answer is `vault-absent`.
    fn existing_path(&self) -> Result<&Path, CoreError> {
        self.path
            .as_deref()
            .ok_or_else(|| CoreError::of(ErrorCode::VaultAbsent))
    }

    /// The error of a host command while no vault is open: `vault-locked` when a file exists, `vault-absent`
    /// otherwise.
    fn closed_error(&self) -> CoreError {
        if self.file_exists() {
            CoreError::of(ErrorCode::VaultLocked)
        } else {
            CoreError::of(ErrorCode::VaultAbsent)
        }
    }

    /// Whether a file is at the path. A check that fails counts as present, so the lock is reported and a later
    /// unlock reports the real error.
    fn file_exists(&self) -> bool {
        self.path
            .as_deref()
            .is_some_and(|path| path.try_exists().unwrap_or(true))
    }
}

/// Maps an error of opening or restoring. A file that is not there is `vault-absent`, not a missing item.
fn open_error(error: VaultError) -> CoreError {
    match error {
        VaultError::NotFound => CoreError::of(ErrorCode::VaultAbsent),
        other => CoreError::from(other),
    }
}

/// The lowest-cost Argon2id values that the crypto crate accepts (ADR 0009). The tests use them so that they run
/// quickly. They come from the constants module, so they stay within the bounds.
#[cfg(test)]
pub(crate) fn test_kdf() -> KdfParams {
    use betterm_crypto::constants::{
        ARGON2ID_FLOOR_ITERATIONS, ARGON2ID_FLOOR_MEMORY_KIB, ARGON2ID_FLOOR_PARALLELISM,
    };
    KdfParams {
        memory_kib: ARGON2ID_FLOOR_MEMORY_KIB,
        iterations: ARGON2ID_FLOOR_ITERATIONS,
        parallelism: ARGON2ID_FLOOR_PARALLELISM,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_without_a_path_is_absent_and_has_no_vault() {
        let slot = VaultSlot::new(None, test_kdf());
        assert_eq!(slot.status(), VaultStatus::Absent);
        let error = slot.with_open(|_| Ok(())).expect_err("nothing is open");
        assert_eq!(error.code(), ErrorCode::VaultAbsent);
        let error = slot
            .unlock(SecretString::new("pw".to_owned()))
            .expect_err("no file");
        assert_eq!(error.code(), ErrorCode::VaultAbsent);
    }

    #[test]
    fn the_status_serializes_as_its_contract_string() {
        assert_eq!(
            serde_json::to_value(VaultStatus::Absent).expect("serializes"),
            serde_json::json!("absent")
        );
        assert_eq!(
            serde_json::to_value(VaultStatus::Locked).expect("serializes"),
            serde_json::json!("locked")
        );
        assert_eq!(
            serde_json::to_value(VaultStatus::Unlocked).expect("serializes"),
            serde_json::json!("unlocked")
        );
    }
}
