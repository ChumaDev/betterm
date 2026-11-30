//! Joining a folder vault from a device that has no vault file (ADR 0011, D3 and D10; the M1 exit test). The recovery
//! code opens the vault's headers. The device verifies them, starts from the one the folder selects, and writes its own
//! successor under its own writer. That successor names every leaf the device verified, so it closes every fork it saw.

use betterm_crypto::RecoveryKey;
use betterm_sync::{HeaderId, HeaderMeta, Selection, WriterId, leaf_ids, select_header};

use super::slots::{unwrap_slot, verify_header};
use super::*;
use crate::file::{self, VaultFile};

impl Vault {
    /// Joins the folder vault at `path`, which must not exist. `folder_headers` are the bytes of the folder's header
    /// files, in any order. The device verifies each header that the recovery code opens, selects among them, and
    /// writes its successor as `writer`, naming every leaf it verified. The file is written once, with the successor,
    /// so a failed join leaves nothing at `path`. The records come from a folder pass after the join (ADR 0007).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::AlreadyExists`] when anything is at `path`, [`VaultError::RecoveryInvalid`] when the code
    /// opens no verified header of the folder, [`VaultError::Integrity`] when the verified headers do not select one
    /// (for example, a successor whose parent the folder does not hold yet), and the errors of the restore step.
    pub fn join_folder(
        path: &Path,
        folder_headers: &[Vec<u8>],
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<Self, VaultError> {
        if file::exists(path)? {
            return Err(VaultError::AlreadyExists);
        }
        let recovery_key =
            decode_recovery_key(&recovery_code).map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_code);
        let (selected, leaves) = select_folder_header(folder_headers, &recovery_key)?;
        // The vault is built in memory from the selected header. The only write is the successor, so no file holds
        // another device's writer at any point (ADR 0011, D2).
        let file = VaultFile {
            header: file::parse_header(&selected)?,
            records: Vec::new(),
        };
        Self::restore_with_key(path, file, recovery_key, new_password, writer, leaves, true)
    }
}

/// The bytes of the header a joining device starts from, and every leaf of the verified headers, which the successor
/// names. A verified header is one the recovery key opens and whose MAC verifies. A header that does not parse, that
/// another vault wrote, or whose MAC fails is refused, not selected (ADR 0011, D3; ADR 0007, Fail closed).
fn select_folder_header(
    folder_headers: &[Vec<u8>],
    recovery_key: &RecoveryKey,
) -> Result<(Vec<u8>, Vec<HeaderId>), VaultError> {
    let mut verified: Vec<(HeaderMeta, usize)> = Vec::new();
    for (index, bytes) in folder_headers.iter().enumerate() {
        let Ok(header) = file::parse_header(bytes) else {
            continue;
        };
        let Ok(vault_key) = unwrap_slot(
            recovery_key.expose_bytes(),
            SLOT_LABEL_RECOVERY,
            &header,
            &header.recovery_wrap,
        ) else {
            continue;
        };
        // A folder header holds no records, so its MAC covers a count of zero (ADR 0011, D2).
        if verify_header(&vault_key, &header, 0).is_err() {
            continue;
        }
        verified.push((header.selection_meta(), index));
    }
    if verified.is_empty() {
        return Err(VaultError::RecoveryInvalid);
    }

    let metas: Vec<HeaderMeta> = verified.iter().map(|(meta, _)| meta.clone()).collect();
    let selected = match select_header(&metas) {
        Ok(Selection::Selected(id)) => id,
        Ok(Selection::None) | Err(_) => return Err(VaultError::Integrity),
    };
    let leaves = leaf_ids(&metas).map_err(|_| VaultError::Integrity)?;
    let index = verified
        .iter()
        .find(|(meta, _)| meta.id == selected)
        .map(|(_, index)| *index)
        .ok_or(VaultError::Integrity)?;
    let bytes = folder_headers
        .get(index)
        .cloned()
        .ok_or(VaultError::Integrity)?;
    Ok((bytes, leaves))
}
