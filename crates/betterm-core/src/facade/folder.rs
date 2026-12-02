//! Header sync against a folder (ADR 0011, D3, D4 and D10). The open vault publishes its current header, reads every
//! header the folder holds, verifies each one, and selects among the verified headers. Nothing is applied: the vault
//! state does not change. Record sync is in `folder_records`, and the pass that runs them in order is in `folder_pass`.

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
    /// Publishes the kept headers and the open vault's current header to `backend`, verifies every header the backend
    /// holds, and selects among the verified headers (ADR 0011, D3).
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
    pub(super) async fn header_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderHeaderSync, CoreError> {
        self.publish_pending(backend).await?;
        let (id, bytes) = self
            .vault
            .with_open(|vault| vault.folder_header().map_err(CoreError::from))?;
        match backend.put_header(id, &bytes, 0).await {
            // The folder holds this header now, so a plain restore may name it (ADR 0011, D3).
            Ok(_) => self.vault.record_published(id)?,
            // A different file under our own name is refused by the listing below, not by this write.
            Err(SyncError::Integrity) => {}
            Err(error) => return Err(folder_error(error)),
        }

        let mut metas = Vec::new();
        let mut refused = Vec::new();
        for header_id in backend.list_headers().await.map_err(folder_error)? {
            // A header removed between the listing and the read is not there to verify.
            let Some(stored) = backend.get_header(header_id).await.map_err(folder_error)? else {
                continue;
            };
            let verified = self
                .vault
                .with_open(|vault| vault.verify_folder_header(&stored).map_err(CoreError::from));
            match verified {
                // A file is accepted under its own name only. A copy of a header under another name verifies too, and
                // selection would then see one id twice, so the copy is refused (ADR 0011, D10).
                Ok(meta) if meta.id == header_id => metas.push(meta),
                Ok(_) => refused.push(header_id),
                Err(error) if error.code() == ErrorCode::VaultIntegrity => refused.push(header_id),
                Err(error) => return Err(error),
            }
        }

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
