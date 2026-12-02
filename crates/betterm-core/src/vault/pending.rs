//! The header store of this vault (ADR 0011, D3 and D13). `<vault file>.pending` holds one line per header, its id and its
//! bytes as lowercase hex. It keeps the headers this device replaced, and the headers that a folder pass verified, so that
//! a folder this device switches to gets the chain it needs. Entries are never removed. A line that does not hold a header
//! of this vault is not used, but it is kept in the file, so that nothing is lost by a write.

use std::collections::HashSet;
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

    /// The stored headers, in the order they were stored. A line that does not hold a header of this vault is not returned.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read.
    pub(crate) fn pending_headers(&self) -> Result<Vec<(HeaderId, Vec<u8>)>, CoreError> {
        Ok(self
            .pending_lines()?
            .iter()
            .filter_map(|line| parse_line(line))
            .collect())
    }

    /// The lines of the store as they are in the file.
    fn pending_lines(&self) -> Result<Vec<String>, CoreError> {
        let path = beside_vault(self.path.as_deref(), ".pending")?;
        Ok(read_text(&path)?
            .map(|text| {
                text.lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Adds the headers that are not stored yet. The file is written only when one was added, under the store lock, so two
    /// callers do not drop each other's entries. The lines already in the file are written back as they are.
    fn store_headers(&self, headers: &[(HeaderId, Vec<u8>)]) -> Result<(), CoreError> {
        let _guard = locked(&self.pending_lock);
        let mut lines = self.pending_lines()?;
        let mut known: HashSet<HeaderId> = lines
            .iter()
            .filter_map(|line| parse_line(line))
            .map(|(id, _)| id)
            .collect();
        let mut changed = false;
        for (id, bytes) in headers {
            if known.insert(*id) {
                let mut line = String::new();
                let _ = write!(line, "{} {}", to_hex(&id.0), to_hex(bytes));
                lines.push(line);
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        let path = beside_vault(self.path.as_deref(), ".pending")?;
        let mut text = String::new();
        for line in &lines {
            text.push_str(line);
            text.push('\n');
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
