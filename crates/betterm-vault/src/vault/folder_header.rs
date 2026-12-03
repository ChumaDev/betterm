//! The folder form of the header (ADR 0011, D4 and D10): the bytes a folder header file holds, and the verification a
//! device runs before it uses one. The sync crate stores the bytes. Selection among verified headers is `select_header`.

use betterm_sync::{HeaderId, HeaderMeta};

use super::*;

impl Vault {
    /// The header id that a folder header file carries, or `None` when the bytes do not have the header layout. The id is
    /// read without a key, so a caller checks it against the file name before it trusts the bytes (ADR 0011, D10).
    #[must_use]
    pub fn folder_header_id(bytes: &[u8]) -> Option<HeaderId> {
        file::parse_header(bytes)
            .ok()
            .map(|header| header.header_id)
    }

    /// The headers that a folder header file names as its parents, or `None` when the bytes do not have the header layout.
    /// A caller orders the headers it publishes by these, so that a parent is published before the header that names it.
    #[must_use]
    pub fn folder_header_parents(bytes: &[u8]) -> Option<Vec<HeaderId>> {
        file::parse_header(bytes).ok().map(|header| header.parents)
    }

    /// The current header as a folder header file holds it, with the id that names the file (ADR 0011, D4).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Format`] when a field cannot be encoded.
    pub fn folder_header(&self) -> Result<(HeaderId, Vec<u8>), VaultError> {
        // A folder header file holds no records, so its MAC covers a count of zero (ADR 0011, D2).
        let mut header = self.header.clone();
        seal_header(&self.vault_key, &mut header, 0)?;
        Ok((header.header_id, file::encode_header(&header)?))
    }

    /// Verifies a folder header file under this vault's key and returns what selection reads from it (ADR 0011, D3
    /// and D10). Nothing is applied here: the caller selects among the verified headers.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Format`] for bytes that do not have the header layout, and [`VaultError::Integrity`]
    /// when the header MAC does not verify under this vault's key.
    pub fn verify_folder_header(&self, bytes: &[u8]) -> Result<HeaderMeta, VaultError> {
        let header = file::parse_header(bytes)?;
        verify_header(&self.vault_key, &header, 0)?;
        Ok(header.selection_meta())
    }
}
