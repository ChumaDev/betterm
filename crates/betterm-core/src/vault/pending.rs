//! Headers this device replaced without publishing them (ADR 0011, D3). A plain restore names the header it replaces as a
//! parent. That header may never have reached the folder, and then no device could fetch the parent, so the successor
//! would wait for ever. The restore keeps a copy of the replaced header in `<vault file>.pending`, and the next folder
//! pass publishes every kept header before it publishes anything that names one. One line per header: its id and its
//! bytes, as lowercase hex.

use std::fmt::Write as _;

use betterm_sync::HeaderId;

use super::device::{from_hex_bytes, from_hex16, to_hex};
use super::folder_path::beside_vault;
use super::state_file::{read_text, write_replace};
use super::*;

impl VaultSlot {
    /// Keeps a copy of a header that this device replaced. A header that is kept already is not kept twice.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read or written, and `vault-integrity` when it holds a malformed line.
    pub(crate) fn queue_pending(&self, id: HeaderId, bytes: &[u8]) -> Result<(), CoreError> {
        let mut entries = self.pending_headers()?;
        if entries.iter().any(|(known, _)| *known == id) {
            return Ok(());
        }
        entries.push((id, bytes.to_vec()));
        self.store_pending(&entries)
    }

    /// The kept headers, oldest first.
    ///
    /// # Errors
    ///
    /// Returns `vault-integrity` when a line does not hold a header of this layout, and `vault-io` when the file cannot be read.
    pub(crate) fn pending_headers(&self) -> Result<Vec<(HeaderId, Vec<u8>)>, CoreError> {
        let path = beside_vault(self.path.as_deref(), ".pending")?;
        let Some(text) = read_text(&path)? else {
            return Ok(Vec::new());
        };
        text.lines().map(parse_line).collect()
    }

    /// Forgets the kept header `id`, after it was published or when the folder holds another file under its name.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be written, and the errors of [`VaultSlot::pending_headers`].
    pub(crate) fn clear_pending(&self, id: HeaderId) -> Result<(), CoreError> {
        let mut entries = self.pending_headers()?;
        let before = entries.len();
        entries.retain(|(known, _)| *known != id);
        if entries.len() == before {
            return Ok(());
        }
        self.store_pending(&entries)
    }

    fn store_pending(&self, entries: &[(HeaderId, Vec<u8>)]) -> Result<(), CoreError> {
        let path = beside_vault(self.path.as_deref(), ".pending")?;
        let mut text = String::new();
        for (id, bytes) in entries {
            let _ = writeln!(text, "{} {}", to_hex(&id.0), to_hex(bytes));
        }
        write_replace(&path, &text)
    }
}

/// One kept header. The bytes must be a header of the id on the line, so a damaged line is an integrity error and is
/// not published.
fn parse_line(line: &str) -> Result<(HeaderId, Vec<u8>), CoreError> {
    let integrity = || CoreError::of(ErrorCode::VaultIntegrity);
    let (id, bytes) = line.split_once(' ').ok_or_else(integrity)?;
    let id = HeaderId(from_hex16(id).ok_or_else(integrity)?);
    let bytes = from_hex_bytes(bytes).ok_or_else(integrity)?;
    if betterm_vault::Vault::folder_header_id(&bytes) != Some(id) {
        return Err(integrity());
    }
    Ok((id, bytes))
}
