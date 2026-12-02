//! The header this device last published to its sync folder (ADR 0011, D3). It is local state, kept in
//! `<vault file>.published` beside the vault file, as 32 lowercase hex digits. A plain restore names it, so the restored
//! header takes its place as the folder's leaf for this device's writer.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use betterm_sync::HeaderId;

use super::device::{from_hex16, to_hex};
use super::folder_path::beside_vault;
use super::*;

impl VaultSlot {
    /// The header this device last published, or `None` when it has published none.
    ///
    /// # Errors
    ///
    /// Returns `vault-integrity` when the file does not hold a header id, and `vault-io` when it cannot be read.
    pub(crate) fn published_header(&self) -> Result<Option<HeaderId>, CoreError> {
        let path = beside_vault(self.path.as_deref(), ".published")?;
        match fs::read_to_string(&path) {
            Ok(text) => from_hex16(text.trim())
                .map(|bytes| Some(HeaderId(bytes)))
                .ok_or_else(|| CoreError::of(ErrorCode::VaultIntegrity)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(_) => Err(CoreError::of(ErrorCode::VaultIo)),
        }
    }

    /// Records `id` as the header this device published. The text goes to a temporary file that is renamed into place,
    /// so a crash leaves the old value or the new one.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be written.
    pub(crate) fn record_published(&self, id: HeaderId) -> Result<(), CoreError> {
        let path = beside_vault(self.path.as_deref(), ".published")?;
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        fs::write(&temp, format!("{}\n", to_hex(&id.0)))
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|_| CoreError::of(ErrorCode::VaultIo))
    }
}
