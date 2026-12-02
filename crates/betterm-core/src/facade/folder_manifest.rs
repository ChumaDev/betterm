//! Manifest sync against a folder (ADR 0007, Manifest and Missing references; ADR 0011, D8). The open vault reads every
//! manifest the folder holds, and it reports the heads that a current-epoch manifest lists and the vault lacks. When
//! one of the vault's heads is listed by no current-epoch manifest, it writes one manifest at the next sequence (the union
//! rule of ADR 0011, D11). No rollback mark is kept (ADR 0011, D8).

use betterm_sync::{RecordId, SyncBackend, SyncError};

use crate::vault::missing::unix_now;

use super::Betterm;
use super::folder::folder_error;
use crate::error::{CoreError, ErrorCode};

/// How many sequences a manifest write tries when a name is taken (see `manifest_pass`).
const MANIFEST_TRIES: u64 = 3;

/// The outcome of one folder manifest sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderManifestSync {
    /// The sequence of the manifest this sync wrote, or `None` when every head of this vault is already listed by a
    /// current-epoch manifest (ADR 0011, D11).
    pub written: Option<u64>,
    /// Manifests of a later key epoch. They are PENDING and are not decrypted (ADR 0007).
    pub pending: usize,
    /// Manifests that the folder holds for this epoch, and that do not verify. They are refused and not applied.
    pub refused: usize,
    /// Heads that a current-epoch manifest lists and this vault does not hold (ADR 0007, Missing references).
    pub missing: usize,
    /// Missing heads that have been missing for 24 hours. They are an integrity error for their items, which are kept, not
    /// deleted (ADR 0007, item 21). The count restarts only when the head stops being missing, and it survives a restart.
    pub expired: Vec<RecordId>,
}

impl Betterm {
    /// Reads the folder's manifests, then writes one manifest when a head of this vault is listed by none of them (ADR 0011,
    /// D11). The sequence is the highest verified sequence plus one.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `vault-integrity` for a current-epoch
    /// manifest that does not verify, and `unreachable` when the folder cannot be read or written.
    pub async fn folder_manifest_sync(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderManifestSync, CoreError> {
        self.folder_manifest_sync_at(backend, unix_now()).await
    }

    /// The manifest sync at `now`, in seconds since the epoch. The public entry passes the clock. The tests pass times to run
    /// the 24-hour rule without waiting.
    pub(crate) async fn folder_manifest_sync_at(
        &self,
        backend: &impl SyncBackend,
        now: u64,
    ) -> Result<FolderManifestSync, CoreError> {
        self.within_deadline(async {
            let _gate = self.folder_gate.lock().await;
            self.manifest_pass(backend, now).await
        })
        .await
    }

    /// The body of [`Betterm::folder_manifest_sync`]. The caller holds the folder gate.
    pub(super) async fn manifest_pass(
        &self,
        backend: &impl SyncBackend,
        now: u64,
    ) -> Result<FolderManifestSync, CoreError> {
        let manifests = backend.get_manifests().await.map_err(folder_error)?;
        let check = self
            .vault
            .with_open(|vault| vault.check_manifests(&manifests).map_err(CoreError::from))?;
        // The missing heads are recorded at this time, and the ones that have waited the whole limit are reported.
        let expired = self.vault.update_missing(&check.missing, now)?;

        let written = if check.write_due {
            let first = match check.highest_sequence {
                None => 1,
                Some(highest) => highest
                    .checked_add(1)
                    .ok_or_else(|| CoreError::of(ErrorCode::VaultIntegrity))?,
            };
            // The expected sequence is the highest verified one this sync read, or 0. A folder cannot check it (ADR 0011, D8).
            let expected = check.highest_sequence.unwrap_or(0);
            // A name that another file took is skipped for the next sequence: a damaged file, or a call that a deadline cut
            // and that is still running. Nothing is overwritten. After the tries, the pass fails.
            let mut written = None;
            for offset in 0..MANIFEST_TRIES {
                let Some(sequence) = first.checked_add(offset) else {
                    break;
                };
                let bytes = self
                    .vault
                    .with_open(|vault| vault.seal_manifest(sequence).map_err(CoreError::from))?;
                match backend.put_manifest(sequence, &bytes, expected).await {
                    Ok(_) => {
                        written = Some(sequence);
                        break;
                    }
                    Err(SyncError::Integrity) => continue,
                    Err(error) => return Err(folder_error(error)),
                }
            }
            Some(written.ok_or_else(|| CoreError::of(ErrorCode::VaultIntegrity))?)
        } else {
            None
        };

        Ok(FolderManifestSync {
            written,
            pending: check.pending,
            refused: check.refused,
            missing: check.missing.len(),
            expired,
        })
    }
}
