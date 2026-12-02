//! Joining a folder vault, or restoring from one, on a device (M1 exit test; ADR 0011, D3 and D10). The device reads the
//! folder's headers, opens the vault with its recovery code, and writes its own successor header under the device's writer.
//! The successor is complete once written. The records come from a folder pass after the join.

use betterm_secret::SecretString;
use betterm_sync::SyncBackend;

use super::Betterm;
use super::folder::folder_error;
use crate::error::CoreError;

impl Betterm {
    /// Joins the folder vault at the configured path, which must not hold a file. The device's writer is used (see
    /// `Betterm::device_writer`), and `backend` should be built with it. The vault is open afterwards, without records: run
    /// [`Betterm::folder_sync_pass`] to pull them. A pass that fails after the join does not undo it.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is already at the path, `recovery-invalid` when the code opens no verified header
    /// of the folder, `vault-integrity` when the verified headers do not select one, and `unreachable` when the folder cannot
    /// be read, or the call runs past the pass deadline. A failed join leaves no file, so the device can try again.
    pub async fn join_folder_vault(
        &self,
        backend: &impl SyncBackend,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        self.within_deadline(async {
            let _gate = self.folder_gate.lock().await;
            let headers = self.folder_headers(backend).await?;
            self.on_vault_blocking(move |vault| {
                vault.join_folder(&headers, recovery_code, new_password)
            })
            .await
        })
        .await
    }

    /// Restores the vault at the configured path with the recovery code, in the context of the folder. The successor names every
    /// leaf the folder shows that this device verifies, so a fork the folder holds is closed by the next folder pass. Run
    /// [`Betterm::folder_sync_pass`] afterwards to publish it.
    ///
    /// # Errors
    ///
    /// As [`Betterm::restore_vault`], and `unreachable` when the folder cannot be read, or the call runs past the pass deadline.
    pub async fn restore_vault_in_folder(
        &self,
        backend: &impl SyncBackend,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        self.within_deadline(async {
            let _gate = self.folder_gate.lock().await;
            // The kept headers go first, then this device's header, so the successor never names a header the folder lacks.
            let (id, bytes) = self.vault.folder_header_of_file(&recovery_code)?;
            self.publish_pending(backend).await?;
            let mut headers = self.folder_headers(backend).await?;
            if !headers
                .iter()
                .any(|known| betterm_vault::Vault::folder_header_id(known) == Some(id))
            {
                backend
                    .put_header(id, &bytes, 0)
                    .await
                    .map_err(folder_error)?;
                headers.push(bytes);
            }
            // The folder holds this header now, so it is the last header this device published (ADR 0011, D3).
            self.vault.record_published(id)?;
            self.on_vault_blocking(move |vault| {
                vault.restore_in_folder(&headers, recovery_code, new_password)
            })
            .await
        })
        .await
    }

    /// The bytes of the folder's header files, each under its own name only: a copy under another name is not offered (ADR 0011,
    /// D10).
    async fn folder_headers(&self, backend: &impl SyncBackend) -> Result<Vec<Vec<u8>>, CoreError> {
        let mut headers = Vec::new();
        for id in backend.list_headers().await.map_err(folder_error)? {
            let Some(bytes) = backend.get_header(id).await.map_err(folder_error)? else {
                continue;
            };
            if betterm_vault::Vault::folder_header_id(&bytes) == Some(id) {
                headers.push(bytes);
            }
        }
        Ok(headers)
    }
}
