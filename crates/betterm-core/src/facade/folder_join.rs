//! Joining a folder vault from a device that has no vault file (M1 exit test; ADR 0011, D3 and D10). The device reads the
//! folder's headers and opens the vault with its recovery code. It writes its own successor header, and the file is
//! complete once that is written. The records come from a folder pass after the join.

use betterm_secret::SecretString;
use betterm_sync::{SyncBackend, WriterId};
use betterm_vault::Vault;

use super::Betterm;
use super::folder::folder_error;
use crate::error::CoreError;

impl Betterm {
    /// Joins the folder vault at the configured path, which must not hold a file. `writer` is the device's writer
    /// identifier, and `backend` must be built with the same writer. The vault is open afterwards, without records:
    /// run [`Betterm::folder_sync_pass`] to pull them. A pass that fails after the join does not undo it.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is already at the path, `recovery-invalid` when the code opens no verified
    /// header of the folder, `vault-integrity` when the verified headers do not select one, and `unreachable` when the
    /// folder cannot be read. A failed join leaves no file, so the device can try again.
    pub async fn join_folder_vault(
        &self,
        backend: &impl SyncBackend,
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<(), CoreError> {
        let _gate = self.folder_gate.lock().await;
        let mut headers = Vec::new();
        for id in backend.list_headers().await.map_err(folder_error)? {
            if let Some(bytes) = backend.get_header(id).await.map_err(folder_error)? {
                // A copy under another name is not offered to the join (ADR 0011, D10).
                if Vault::folder_header_id(&bytes) == Some(id) {
                    headers.push(bytes);
                }
            }
        }
        self.vault
            .join_folder(&headers, recovery_code, new_password, writer)?;
        Ok(())
    }
}
