//! The sync folder of this device (ARCHITECTURE section 5.5). Each device has its own folder path, so the path is local
//! state: it is kept in `<vault file>.folder` beside the vault file, and the vault file does not carry it.

use std::path::{Path, PathBuf};

use super::state_file::{read_text, write_replace};
use super::*;

impl VaultSlot {
    /// The sync folder of this device, or `None` when none is set.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read.
    pub(crate) fn sync_folder(&self) -> Result<Option<PathBuf>, CoreError> {
        let path = beside_vault(self.path.as_deref(), ".folder")?;
        Ok(read_text(&path)?.and_then(|text| {
            let line = text.trim_end_matches(['\r', '\n']);
            (!line.is_empty()).then(|| PathBuf::from(line))
        }))
    }

    /// Sets the sync folder of this device. The folder need not be reachable now: a share that is offline is reported when
    /// it is used.
    ///
    /// # Errors
    ///
    /// Returns `invalid-input` for a path that is not valid text, and `vault-io` when the file cannot be written.
    pub(crate) fn set_sync_folder(&self, folder: &Path) -> Result<(), CoreError> {
        let text = folder
            .to_str()
            .ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?;
        let path = beside_vault(self.path.as_deref(), ".folder")?;
        write_replace(&path, &format!("{text}\n"))
    }
}

/// The file `suffix` names beside the vault file.
pub(crate) fn beside_vault(vault: Option<&Path>, suffix: &str) -> Result<PathBuf, CoreError> {
    let vault = vault.ok_or_else(|| CoreError::of(ErrorCode::VaultIo))?;
    let mut name = vault.as_os_str().to_owned();
    name.push(suffix);
    Ok(PathBuf::from(name))
}
