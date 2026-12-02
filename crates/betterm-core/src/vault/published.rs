//! The header this device last published to its sync folder (ADR 0011, D3). It is local state, kept in
//! `<vault file>.published` beside the vault file, as 32 lowercase hex digits. A plain restore names it, so the restored
//! header takes its place as the folder's leaf for this device's writer.

use betterm_sync::HeaderId;

use super::device::{from_hex16, to_hex};
use super::folder_path::beside_vault;
use super::state_file::{read_text, write_replace};
use super::*;

impl VaultSlot {
    /// The header this device last published, or `None` when it has published none.
    ///
    /// # Errors
    ///
    /// Returns `vault-integrity` when the file does not hold a header id, and `vault-io` when it cannot be read.
    pub(crate) fn published_header(&self) -> Result<Option<HeaderId>, CoreError> {
        let path = beside_vault(self.path.as_deref(), ".published")?;
        match read_text(&path)? {
            None => Ok(None),
            Some(text) => from_hex16(text.trim())
                .map(|bytes| Some(HeaderId(bytes)))
                .ok_or_else(|| CoreError::of(ErrorCode::VaultIntegrity)),
        }
    }

    /// Records `id` as the header this device published.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be written.
    pub(crate) fn record_published(&self, id: HeaderId) -> Result<(), CoreError> {
        let path = beside_vault(self.path.as_deref(), ".published")?;
        write_replace(&path, &format!("{}\n", to_hex(&id.0)))
    }

    /// Sets `.published` back to `previous`, which is what it held before a header was recorded and then refused by the
    /// folder. `None` removes the record.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be written or removed.
    pub(crate) fn restore_published(&self, previous: Option<HeaderId>) -> Result<(), CoreError> {
        match previous {
            Some(id) => self.record_published(id),
            None => {
                let path = beside_vault(self.path.as_deref(), ".published")?;
                match std::fs::remove_file(&path) {
                    Ok(()) => Ok(()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(_) => Err(CoreError::of(ErrorCode::VaultIo)),
                }
            }
        }
    }
}
