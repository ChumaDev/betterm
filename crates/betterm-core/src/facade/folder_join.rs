//! Joining a folder vault from a device that has no vault file (M1 exit test; ADR 0011, D3 and D10). The device reads the
//! folder's headers, opens the vault with its recovery code, writes its own successor header, and then runs a folder pass
//! to pull every record.

use betterm_secret::SecretString;
use betterm_sync::{SyncBackend, WriterId};

use super::Betterm;
use super::folder::folder_error;
use super::folder_pass::FolderSyncPass;
use crate::error::CoreError;

impl Betterm {
    /// Joins the folder vault at the configured path. The path must not hold a file. `writer` is the device's writer
    /// identifier, and `backend` must be built with the same writer. The vault then holds the folder's records.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is already at the path, `recovery-invalid` when the code opens no verified
    /// header of the folder, `vault-integrity` when the verified headers do not select one, and `unreachable` when the
    /// folder cannot be read or written. A failed join leaves no file, so the device can try again.
    pub async fn join_folder_vault(
        &self,
        backend: &impl SyncBackend,
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<FolderSyncPass, CoreError> {
        let mut headers = Vec::new();
        for id in backend.list_headers().await.map_err(folder_error)? {
            if let Some(bytes) = backend.get_header(id).await.map_err(folder_error)? {
                headers.push(bytes);
            }
        }
        self.vault
            .join_folder(&headers, recovery_code, new_password, writer)?;
        self.folder_sync_pass(backend).await
    }
}
