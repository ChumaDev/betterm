//! Putting the stored headers into a folder (ADR 0011, D3 and D13). A folder pass puts every stored header that the folder
//! does not list, parents first, so no header in the folder names a parent that the folder lacks, and a folder this device
//! switches to gets the whole chain. The order of the store file does not matter: the order is worked out at each pass.

use std::collections::HashSet;

use betterm_sync::{HeaderId, SyncBackend, SyncError};
use betterm_vault::Vault;

use super::Betterm;
use super::folder::folder_error;
use crate::error::CoreError;

impl Betterm {
    /// Puts the stored headers that `listed` does not show, parents first. A header under a name that another file holds is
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
        for (id, bytes) in chain_order(self.vault.pending_headers()?) {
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

/// The headers in an order where each one comes after the stored headers it names as parents. A parent that is not stored
/// is not waited for: it is in the folder already, or it is not this device's to publish. A cycle, which a valid chain does
/// not have, keeps the order it was given.
pub(crate) fn chain_order(entries: Vec<(HeaderId, Vec<u8>)>) -> Vec<(HeaderId, Vec<u8>)> {
    let stored: HashSet<HeaderId> = entries.iter().map(|(id, _)| *id).collect();
    let mut waiting: Vec<(HeaderId, Vec<u8>, Vec<HeaderId>)> = entries
        .into_iter()
        .map(|(id, bytes)| {
            let parents = Vault::folder_header_parents(&bytes).unwrap_or_default();
            (id, bytes, parents)
        })
        .collect();
    let mut placed: HashSet<HeaderId> = HashSet::new();
    let mut ordered = Vec::with_capacity(waiting.len());
    loop {
        let before = waiting.len();
        let mut rest = Vec::new();
        for (id, bytes, parents) in waiting {
            let ready = parents
                .iter()
                .all(|parent| !stored.contains(parent) || placed.contains(parent));
            if ready {
                placed.insert(id);
                ordered.push((id, bytes));
            } else {
                rest.push((id, bytes, parents));
            }
        }
        if rest.is_empty() || rest.len() == before {
            ordered.extend(rest.into_iter().map(|(id, bytes, _)| (id, bytes)));
            return ordered;
        }
        waiting = rest;
    }
}
