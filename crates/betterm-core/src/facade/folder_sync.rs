//! The sync folder as this device keeps it: the folder path is local state, and the folder backend is built with the device's
//! writer, so a caller does not name either (ADR 0011, D13; ARCHITECTURE section 5.5).

use std::path::PathBuf;

use betterm_secret::SecretString;
use betterm_sync::FileBackend;

use super::Betterm;
use crate::error::{CoreError, ErrorCode};

impl Betterm {
    /// Sets the sync folder of this device. The folder need not be reachable now.
    ///
    /// # Errors
    ///
    /// Returns `invalid-input` for a path that is not valid text, and `vault-io` when the setting cannot be written.
    pub fn set_sync_folder(&self, folder: impl Into<PathBuf>) -> Result<(), CoreError> {
        self.vault.set_sync_folder(&folder.into())
    }

    /// The sync folder of this device, or `None` when none is set.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the setting cannot be read.
    pub fn sync_folder(&self) -> Result<Option<PathBuf>, CoreError> {
        self.vault.sync_folder()
    }

    /// Runs a folder sync pass against the sync folder of this device, as this device (see `folder_sync_pass`).
    ///
    /// # Errors
    ///
    /// Returns `unreachable` when no sync folder is set, and the errors of `folder_sync_pass`.
    pub async fn sync_now(&self) -> Result<super::FolderSyncPass, CoreError> {
        let backend = self.sync_backend()?;
        self.folder_sync_pass(&backend).await
    }

    /// Joins the vault from the sync folder (see `join_folder_vault`). The joined device pulls the records with `sync_now`.
    ///
    /// # Errors
    ///
    /// As `join_folder_vault`, and `unreachable` when no sync folder is set.
    pub async fn join_from_sync_folder(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let backend = self.sync_backend()?;
        self.join_folder_vault(&backend, recovery_code, new_password)
            .await
    }

    /// Restores the vault from the sync folder (see `restore_vault_in_folder`).
    ///
    /// # Errors
    ///
    /// As `restore_vault_in_folder`, and `unreachable` when no sync folder is set.
    pub async fn restore_from_sync_folder(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let backend = self.sync_backend()?;
        self.restore_vault_in_folder(&backend, recovery_code, new_password)
            .await
    }

    /// A folder backend for the sync folder, written as this device. No sync folder is `unreachable`: nothing can be reached.
    fn sync_backend(&self) -> Result<FileBackend, CoreError> {
        let folder = self
            .vault
            .sync_folder()?
            .ok_or_else(|| CoreError::of(ErrorCode::Unreachable))?;
        Ok(FileBackend::new(folder, self.device_writer()?))
    }
}
