//! The header store of this vault (ADR 0011, D3 and D13). `<vault file>.pending` holds one line per header, its id and its
//! bytes as lowercase hex. It keeps the headers this device replaced, and the headers that a folder pass verified, so that
//! a folder this device switches to gets the chain it needs. Entries are never removed: the store is the chain of this vault
//! as this device has seen it. A damaged line is skipped, and the next write drops it.

use std::fmt::Write as _;

use betterm_sync::HeaderId;

use super::device::{from_hex_bytes, from_hex16, to_hex};
use super::folder_path::beside_vault;
use super::state_file::{read_text, write_replace};
use super::*;

impl VaultSlot {
    /// Stores a header that this device replaced, or that it must make sure the folder holds. A header stored already is not
    /// stored twice.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read or written.
    pub(crate) fn queue_pending(&self, id: HeaderId, bytes: &[u8]) -> Result<(), CoreError> {
        self.store_headers(&[(id, bytes.to_vec())])
    }

    /// Stores the headers that a folder pass verified, so that a folder this device switches to gets them as well.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read or written.
    pub(crate) fn observe_headers(&self, headers: &[(HeaderId, Vec<u8>)]) -> Result<(), CoreError> {
        self.store_headers(headers)
    }

    /// The stored headers, oldest first. A line that does not hold a header of this vault is skipped.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read.
    pub(crate) fn pending_headers(&self) -> Result<Vec<(HeaderId, Vec<u8>)>, CoreError> {
        let path = beside_vault(self.path.as_deref(), ".pending")?;
        Ok(read_text(&path)?
            .map(|text| text.lines().filter_map(parse_line).collect())
            .unwrap_or_default())
    }

    /// Adds the headers that are not stored yet. The file is written only when one was added, under the store lock, so two
    /// callers do not drop each other's entries.
    fn store_headers(&self, headers: &[(HeaderId, Vec<u8>)]) -> Result<(), CoreError> {
        let _guard = locked(&self.pending_lock);
        let mut entries = self.pending_headers()?;
        let before = entries.len();
        for (id, bytes) in headers {
            if !entries.iter().any(|(known, _)| known == id) {
                entries.push((*id, bytes.clone()));
            }
        }
        if entries.len() == before {
            return Ok(());
        }
        let path = beside_vault(self.path.as_deref(), ".pending")?;
        let mut text = String::new();
        for (id, bytes) in &entries {
            let _ = writeln!(text, "{} {}", to_hex(&id.0), to_hex(bytes));
        }
        write_replace(&path, &text)
    }
}

/// One stored header. The bytes must be a header of the id on the line.
fn parse_line(line: &str) -> Option<(HeaderId, Vec<u8>)> {
    let (id, bytes) = line.split_once(' ')?;
    let id = HeaderId(from_hex16(id)?);
    let bytes = from_hex_bytes(bytes)?;
    (betterm_vault::Vault::folder_header_id(&bytes) == Some(id)).then_some((id, bytes))
}
