//! Joining a folder vault from the core (M1 exit test; ADR 0011, D3 and D10). The slot opens the vault that the vault
//! crate joins, and the facade runs the folder passes around it.

use betterm_sync::WriterId;

use super::*;

impl VaultSlot {
    /// Joins the folder vault at the configured path, which must not hold a file, and opens it. The headers are the
    /// folder's header bytes. See `betterm_vault::Vault::join_folder`.
    pub(crate) fn join_folder(
        &self,
        headers: &[Vec<u8>],
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<(), CoreError> {
        let mut open = locked(&self.open);
        let path = self.existing_path()?;
        *open = Some(
            Vault::join_folder(path, headers, recovery_code, new_password, writer)
                .map_err(open_error)?,
        );
        Ok(())
    }
}
