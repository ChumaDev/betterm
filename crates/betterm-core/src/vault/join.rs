//! Joining a folder vault, or restoring from one, from the core (M1 exit test; ADR 0011, D3 and D10). The slot opens the
//! vault that the vault crate joins or restores, written by this device's writer.

use super::*;

impl VaultSlot {
    /// Joins the folder vault at the configured path, which must not hold a file, and opens it. The headers are the
    /// folder's verified bytes. See `betterm_vault::Vault::join_folder`.
    pub(crate) fn join_folder(
        &self,
        headers: &[Vec<u8>],
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let path = self.existing_path()?;
        if path.exists() {
            return Err(CoreError::of(ErrorCode::VaultExists));
        }
        let writer = self.device_writer()?;
        let mut open = locked(&self.open);
        *open = Some(
            Vault::join_folder(path, headers, recovery_code, new_password, writer)
                .map_err(open_error)?,
        );
        Ok(())
    }

    /// The folder header file of the vault at the configured path, for the recovery code. See
    /// `betterm_vault::Vault::folder_header_of_file`.
    pub(crate) fn folder_header_of_file(
        &self,
        recovery_code: &SecretString,
    ) -> Result<(betterm_sync::HeaderId, Vec<u8>), CoreError> {
        let path = self.existing_path()?;
        Vault::folder_header_of_file(path, recovery_code).map_err(open_error)
    }

    /// Restores the vault at the configured path with the recovery code, naming every leaf that the folder's headers show.
    /// See `betterm_vault::Vault::restore_with_folder_headers`.
    pub(crate) fn restore_in_folder(
        &self,
        headers: &[Vec<u8>],
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        let path = self.existing_path()?;
        if !path.exists() {
            return Err(CoreError::of(ErrorCode::VaultAbsent));
        }
        // The code is checked before the open handle is released, so a wrong code keeps an open vault open.
        Vault::folder_header_of_file(path, &recovery_code).map_err(open_error)?;
        let writer = self.device_writer()?;
        let mut open = locked(&self.open);
        *open = None;
        *open = Some(
            Vault::restore_with_folder_headers(path, headers, recovery_code, new_password, writer)
                .map_err(open_error)?,
        );
        Ok(())
    }
}
