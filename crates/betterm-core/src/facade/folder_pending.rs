//! Publishing the headers this device replaced without publishing them (ADR 0011, D3). The kept headers are in
//! `vault::pending`. A folder pass publishes them first, oldest first, so that no header in the folder names a parent the
//! folder lacks.

use betterm_sync::{SyncBackend, SyncError};

use super::Betterm;
use super::folder::folder_error;
use crate::error::CoreError;

impl Betterm {
    /// Publishes the kept headers, oldest first. The pass stops at the first put that fails, so no header that names one of
    /// them is published either.
    ///
    /// # Errors
    ///
    /// Returns `unreachable` when a put fails for a folder reason, and `vault-io` when the kept list cannot be written.
    pub(super) async fn publish_pending(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<(), CoreError> {
        for (id, bytes) in self.vault.pending_headers()? {
            match backend.put_header(id, &bytes, 0).await {
                Ok(_) => self.vault.clear_pending(id)?,
                // The folder holds another file under this name, so this copy cannot be published. It is forgotten, and
                // the listing shows the other file as refused.
                Err(SyncError::Integrity) => self.vault.clear_pending(id)?,
                Err(error) => return Err(folder_error(error)),
            }
        }
        Ok(())
    }
}
