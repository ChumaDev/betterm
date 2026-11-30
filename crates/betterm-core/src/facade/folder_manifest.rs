//! Manifest sync against a folder (ADR 0007, Manifest and Missing references; ADR 0011, D8). The open vault reads every
//! manifest the folder holds, and it reports the heads that a current-epoch manifest lists and the vault lacks. When
//! the vault's heads are not the ones the newest manifest lists, it writes one manifest at the next sequence. No
//! rollback mark is kept (ADR 0011, D8).

use betterm_sync::SyncBackend;

use super::Betterm;
use super::folder::folder_error;
use crate::error::{CoreError, ErrorCode};

/// The outcome of one folder manifest sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderManifestSync {
    /// The sequence of the manifest this sync wrote, or `None` when the newest manifest already lists these heads.
    pub written: Option<u64>,
    /// Manifests of a later key epoch. They are PENDING and are not decrypted (ADR 0007).
    pub pending: usize,
    /// Heads that a current-epoch manifest lists and this vault does not hold (ADR 0007, Missing references). They
    /// become an Integrity error after 24 hours, a rule that is Planned (M1).
    pub missing: usize,
}

impl Betterm {
    /// Reads the folder's manifests, then writes one manifest when this vault's heads differ from the newest manifest's
    /// (ADR 0007, Manifest). The sequence is the highest sequence in the folder plus one.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `vault-integrity` for a current-epoch
    /// manifest that does not verify, and `unreachable` when the folder cannot be read or written.
    pub async fn folder_manifest_sync(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderManifestSync, CoreError> {
        let _gate = self.folder_gate.lock().await;
        self.manifest_pass(backend).await
    }

    /// The body of [`Betterm::folder_manifest_sync`]. The caller holds the folder gate.
    pub(super) async fn manifest_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderManifestSync, CoreError> {
        let manifests = backend.get_manifests().await.map_err(folder_error)?;
        let check = self
            .vault
            .with_open(|vault| vault.check_manifests(&manifests).map_err(CoreError::from))?;

        let written = if check.write_due {
            let sequence = match check.highest_sequence {
                None => 1,
                Some(highest) => highest
                    .checked_add(1)
                    .ok_or_else(|| CoreError::of(ErrorCode::VaultIntegrity))?,
            };
            let bytes = self
                .vault
                .with_open(|vault| vault.seal_manifest(sequence).map_err(CoreError::from))?;
            // The expected sequence is the highest one this sync read, or 0. A folder cannot check it (ADR 0011, D8).
            let expected = check.highest_sequence.unwrap_or(0);
            backend
                .put_manifest(sequence, &bytes, expected)
                .await
                .map_err(folder_error)?;
            Some(sequence)
        } else {
            None
        };

        Ok(FolderManifestSync {
            written,
            pending: check.pending,
            missing: check.missing,
        })
    }
}
