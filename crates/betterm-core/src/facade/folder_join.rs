//! Joining a folder vault, or restoring from one, on a device (M1 exit test; ADR 0011, D3 and D10). The device reads the
//! folder's headers, opens the vault with its recovery code, and writes its own successor header under the device's writer.
//! The successor is complete once written. The records come from a folder pass after the join.

use std::collections::HashSet;

use betterm_secret::SecretString;
use betterm_sync::{HeaderId, SyncBackend};

use super::Betterm;
use super::folder::folder_error;
use crate::error::{CoreError, ErrorCode};

impl Betterm {
    /// Joins the folder vault at the configured path, which must not hold a file. The device's writer is used (see
    /// `Betterm::device_writer`), and `backend` should be built with it. The vault is open afterwards, without records: run
    /// [`Betterm::folder_sync_pass`] to pull them. A pass that fails after the join does not undo it.
    ///
    /// The folder reads run under the pass deadline. The local step, which runs Argon2id, is not cut: a cut would leave the
    /// join running after the caller had seen `unreachable`.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is already at the path, `recovery-invalid` when the code opens no verified header
    /// of the folder, `vault-integrity` when the verified headers do not select one, and `unreachable` when the folder cannot
    /// be read, or the folder steps run past the pass deadline. A failed join leaves no file, so the device can try again.
    pub async fn join_folder_vault(
        &self,
        backend: &impl SyncBackend,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let _gate = self.gate_within().await?;
        let headers = self.within_deadline(self.folder_headers(backend)).await?;
        self.on_vault_blocking(move |vault| {
            vault.join_folder(&headers, recovery_code, new_password)
        })
        .await
    }

    /// Restores the vault at the configured path with the recovery code, in the context of the folder. The successor names every
    /// leaf the folder shows that this device verifies, so a fork the folder holds is closed by the next folder pass. Run
    /// [`Betterm::folder_sync_pass`] afterwards to publish it.
    ///
    /// This device's header is stored and recorded as published before any folder call, so a cut leaves a record that the next
    /// pass completes. The local step is not cut (see [`Betterm::join_folder_vault`]).
    ///
    /// # Errors
    ///
    /// As [`Betterm::restore_vault`], and `unreachable` when the folder cannot be read, or the folder steps run past the pass
    /// deadline. `vault-integrity` when the folder holds a file under this device's header name that is not this header.
    pub async fn restore_vault_in_folder(
        &self,
        backend: &impl SyncBackend,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let _gate = self.gate_within().await?;
        let (id, bytes) = self.vault.folder_header_of_file(&recovery_code)?;
        self.vault.queue_pending(id, &bytes)?;
        self.vault.record_published(id)?;
        let headers = self
            .within_deadline(self.prepare_restore(backend, id, &bytes))
            .await?;
        self.on_vault_blocking(move |vault| {
            vault.restore_in_folder(&headers, recovery_code, new_password)
        })
        .await
    }

    /// The folder side of a restore in the folder: the stored headers the folder lacks go first, then this device's header
    /// when the folder does not hold it. Returns the folder's headers that the restore names from.
    async fn prepare_restore(
        &self,
        backend: &impl SyncBackend,
        id: HeaderId,
        bytes: &[u8],
    ) -> Result<Vec<Vec<u8>>, CoreError> {
        let listed: HashSet<HeaderId> = backend
            .list_headers()
            .await
            .map_err(folder_error)?
            .into_iter()
            .collect();
        self.publish_stored(backend, &listed).await?;
        let mut headers = self.folder_headers(backend).await?;
        match headers
            .iter()
            .find(|known| betterm_vault::Vault::folder_header_id(known) == Some(id))
            .cloned()
        {
            // The folder holds a file under this name. It must be this header: other bytes under the name are not ours.
            Some(known) if known != bytes => return Err(CoreError::of(ErrorCode::VaultIntegrity)),
            Some(_) => {}
            None => {
                backend
                    .put_header(id, bytes, 0)
                    .await
                    .map_err(folder_error)?;
                headers.push(bytes.to_vec());
            }
        }
        Ok(headers)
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
