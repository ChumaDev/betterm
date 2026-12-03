//! Restore with the recovery code (ADR 0006). The restoring device writes a successor header under its own writer, and the
//! successor names the header it changes, plus the header it was told to name (ADR 0011, D3). The creation of a vault is in
//! `lifecycle`.

use super::*;

impl Vault {
    /// Restores access with the recovery code and sets a new password (ADR 0006, Restore on a new
    /// device). The Vault Key and the recovery wrap do not change. The KDF salt and costs are kept. The
    /// header revision increases by one, and the password slot is rewritten.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::RecoveryInvalid`] for a malformed code or a code that does not open this
    /// vault, and the errors of [`Vault::open`] for the rest.
    pub fn restore(
        path: &Path,
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<Self, VaultError> {
        Self::restore_naming(path, recovery_code, new_password, writer, None)
    }

    /// As [`Vault::restore`], and the successor also names `published`: the header this device last published to a
    /// sync folder (ADR 0011, D3). Without it, a folder that holds a newer header of this writer keeps two leaves of
    /// that writer after the restore. A header equal to the restored file's own header is not named twice.
    ///
    /// # Errors
    ///
    /// As [`Vault::restore`].
    pub fn restore_naming(
        path: &Path,
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
        published: Option<HeaderId>,
    ) -> Result<Self, VaultError> {
        let file = file::parse(&file::read(path)?)?;
        let recovery_key =
            decode_recovery_key(&recovery_code).map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_code);
        // The successor is written by the restoring device, as `writer`. It names the header it changes, and the header
        // this device published last (ADR 0011, D2 and D3). A copy of the vault file must never keep the writer of the
        // device that made it.
        let mut parents = vec![file.header.header_id];
        parents.extend(published.filter(|id| *id != file.header.header_id));
        Self::restore_with_key(
            path,
            file,
            recovery_key,
            new_password,
            writer,
            parents,
            false,
        )
    }
}
