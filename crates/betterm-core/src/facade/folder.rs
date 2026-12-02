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
    /// The vault's header is read first, without a change. Its parents were stored before it was written, so the stored
    /// headers that the folder lacks are put before it. This device's header is recorded in `.published` only after the
    /// folder has answered the listing (see [`Betterm::put_own_header`]).
    pub(super) async fn header_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderHeaderSync, CoreError> {
        let (id, bytes) = self
            .vault
            .with_open(|vault| vault.folder_header().map_err(CoreError::from))?;
        let listed: HashSet<HeaderId> = backend
            .list_headers()
            .await
            .map_err(folder_error)?
            .into_iter()
            .collect();
        self.publish_stored(backend, &listed).await?;
        self.put_own_header(backend, id, &bytes).await?;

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

    /// Stores and records this device's header, then puts it (ADR 0011, D13). `.published` names the header before the put, so
    /// that a put which a deadline cuts is completed by the next pass: the header is in the store, and the next pass puts it
    /// before anything that names it. A folder that already holds another file under this name refuses the put, and then
    /// `.published` goes back to what it was, so that a plain restore never names a header the folder refuses.
    ///
    /// Returns whether the folder took the header. `false` means it holds another file under this name.
    pub(super) async fn put_own_header(
        &self,
        backend: &impl SyncBackend,
        id: HeaderId,
        bytes: &[u8],
    ) -> Result<bool, CoreError> {
        let previous = self.vault.published_header()?;
        self.vault.queue_pending(id, bytes)?;
        self.vault.record_published(id)?;
        match backend.put_header(id, bytes, 0).await {
            Ok(_) => Ok(true),
            // A different file under our own name is refused by the listing of the pass, which shows it as refused.
            Err(SyncError::Integrity) => {
                self.vault.restore_published(previous)?;
                Ok(false)
            }
            Err(error) => Err(folder_error(error)),
        }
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
