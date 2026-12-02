//! Putting the stored headers into a folder (ADR 0011, D3 and D13). A folder pass puts every stored header that the folder
//! does not list, oldest first, so no header in the folder names a parent that the folder lacks, and a folder this device
//! switches to gets the whole chain.

use std::collections::HashSet;

use betterm_sync::{HeaderId, SyncBackend, SyncError};

use super::Betterm;
use super::folder::folder_error;
use crate::error::CoreError;

impl Betterm {
    /// Puts the stored headers that `listed` does not show, oldest first. A header under a name that another file holds is
    /// not put again: the listing then shows that file as refused.
    ///
    /// # Errors
    ///
    /// Returns `unreachable` when a put fails for a folder reason, and `vault-io` when the store cannot be read.
    pub(super) async fn publish_stored(
        &self,
        backend: &impl SyncBackend,
        listed: &HashSet<HeaderId>,
    ) -> Result<(), CoreError> {
        for (id, bytes) in self.vault.pending_headers()? {
            if listed.contains(&id) {
                continue;
            }
            match backend.put_header(id, &bytes, 0).await {
                Ok(_) | Err(SyncError::Integrity) => {}
                Err(error) => return Err(folder_error(error)),
            }
        }
        Ok(())
    }
}
