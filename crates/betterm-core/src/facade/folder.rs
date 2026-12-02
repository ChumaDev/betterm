//! Header sync against a folder (ADR 0011, D3, D4 and D10). The open vault publishes its current header, reads every
//! header the folder holds, verifies each one, and selects among the verified headers. Nothing is applied: the vault
//! state does not change. Record sync is in `folder_records`, and the pass that runs them in order is in `folder_pass`.

use std::collections::HashSet;

use betterm_sync::{HeaderId, SelectError, Selection, SyncBackend, SyncError, select_header};

use super::Betterm;
use crate::error::{CoreError, ErrorCode};

/// The outcome of one folder header sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderHeaderSync {
    /// The header the device uses, or `None` when the folder holds no verified header.
    pub selected: Option<HeaderId>,
    /// Headers whose MAC or layout does not verify under this vault's key. They are not applied (THREAT_MODEL I49).
    pub refused: Vec<HeaderId>,
}

impl Betterm {
    /// Puts the stored headers the folder lacks and this vault's current header, verifies every header the backend holds,
    /// and selects among the verified headers (ADR 0011, D3).
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `vault-integrity` when the folder holds a
    /// malformed set of headers, and `unreachable` when the folder cannot be read or written, or the call runs past the
    /// pass deadline.
    pub async fn folder_header_sync(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderHeaderSync, CoreError> {
        self.within_deadline(async {
            let _gate = self.folder_gate.lock().await;
            self.header_pass(backend).await
        })
        .await
    }

    /// The body of [`Betterm::folder_header_sync`]. The caller holds the folder gate.
    ///
    /// The order matters. The stored headers that the folder lacks go first, oldest first. Then this device's header is stored
    /// and recorded as published before it is put, so a put that a deadline cuts leaves a record that the next pass completes
    /// (ARCHITECTURE section 5.4; ADR 0011, D13).
    pub(super) async fn header_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderHeaderSync, CoreError> {
        let listed: HashSet<HeaderId> = backend
            .list_headers()
            .await
            .map_err(folder_error)?
            .into_iter()
            .collect();
        self.publish_stored(backend, &listed).await?;

        let (id, bytes) = self
            .vault
            .with_open(|vault| vault.folder_header().map_err(CoreError::from))?;
        self.vault.queue_pending(id, &bytes)?;
        self.vault.record_published(id)?;
        match backend.put_header(id, &bytes, 0).await {
            // A different file under our own name is refused by the listing below, not by this write.
            Ok(_) | Err(SyncError::Integrity) => {}
            Err(error) => return Err(folder_error(error)),
        }

        let mut metas = Vec::new();
        let mut refused = Vec::new();
        let mut verified = Vec::new();
        for header_id in backend.list_headers().await.map_err(folder_error)? {
            // A header removed between the listing and the read is not there to verify.
            let Some(stored) = backend.get_header(header_id).await.map_err(folder_error)? else {
                continue;
            };
            let checked = self
                .vault
                .with_open(|vault| vault.verify_folder_header(&stored).map_err(CoreError::from));
            match checked {
                // A file is accepted under its own name only. A copy of a header under another name verifies too, and
                // selection would then see one id twice, so the copy is refused (ADR 0011, D10).
                Ok(meta) if meta.id == header_id => {
                    verified.push((header_id, stored));
                    metas.push(meta);
                }
                Ok(_) => refused.push(header_id),
                Err(error) if error.code() == ErrorCode::VaultIntegrity => refused.push(header_id),
                Err(error) => return Err(error),
            }
        }
        // The verified headers are stored, so a folder this device switches to gets them as well.
        self.vault.observe_headers(&verified)?;

        let selected = match select_header(&metas).map_err(select_error)? {
            Selection::Selected(id) => Some(id),
            Selection::None => None,
        };
        Ok(FolderHeaderSync { selected, refused })
    }
}

/// A folder integrity failure is `vault-integrity`. Every other folder failure is `unreachable`: the folder could not
/// be read or written, and no other sync failure can come from the folder backend.
pub(super) fn folder_error(error: SyncError) -> CoreError {
    match error {
        SyncError::Integrity => CoreError::of(ErrorCode::VaultIntegrity),
        _ => CoreError::of(ErrorCode::Unreachable),
    }
}

/// A set of headers that breaks rule C (two leaves of one writer, or a repeated id) is malformed, so it is an
/// integrity failure. Selection never guesses between such headers.
fn select_error(error: SelectError) -> CoreError {
    let _ = error;
    CoreError::of(ErrorCode::VaultIntegrity)
}
