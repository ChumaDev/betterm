//! Restore with the recovery code on this device (ADR 0006). The header that the restore replaces is kept as pending until a
//! folder pass publishes it, so the successor never names a header that no device can fetch (ADR 0011, D3).

use super::*;

impl VaultSlot {
    /// Opens the vault with its recovery code and sets a new password. On error the state does not change: a wrong code
    /// writes nothing, not even a writer file.
    ///
    /// # Errors
    ///
    /// Returns `recovery-invalid` for a code that is malformed or does not open this vault, `vault-absent` when there is
    /// no file, and the other codes of [`VaultSlot::unlock`] for the rest.
    pub(crate) fn restore(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let path = self.existing_path()?;
        if !path.exists() {
            return Err(CoreError::of(ErrorCode::VaultAbsent));
        }
        // The code is checked before anything is written, so a wrong code keeps the state and the writer file as they were.
        let (replaced, replaced_bytes) =
            Vault::folder_header_of_file(path, &recovery_code).map_err(open_error)?;
        let writer = self.device_writer()?;
        let published = self.published_header()?;
        self.queue_pending(replaced, &replaced_bytes)?;
        let mut open = locked(&self.open);
        // The file is about to be replaced, and a second handle to it is refused. The open handle, if any, is released
        // first. A failure after this point leaves the vault locked.
        *open = None;
        *open = Some(
            Vault::restore_naming(path, recovery_code, new_password, writer, published)
                .map_err(open_error)?,
        );
        Ok(())
    }
}
