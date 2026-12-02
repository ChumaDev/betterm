//! Joining a folder vault, or restoring from one, on a device (ADR 0011, D3 and D10; the M1 exit test). The recovery code
//! opens the folder's headers. The device verifies them, and its successor names every leaf it verified, so the folder has
//! one leaf after the successor is published.

use betterm_crypto::RecoveryKey;
use betterm_sync::{HeaderId, HeaderMeta, Selection, WriterId, leaf_ids, select_header};

use super::slots::{seal_header, unwrap_slot, verify_header};
use super::*;
use crate::file::{self, VaultFile};

impl Vault {
    /// Joins the folder vault at `path`, which must not exist. `folder_headers` are the bytes of the folder's header files,
    /// in any order. The device verifies each header that the recovery code opens, selects among them, and writes its
    /// successor as `writer`, naming every leaf it verified. The file is written once, with the successor, so a failed join
    /// leaves nothing at `path`. The records come from a folder pass after the join (ADR 0007).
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
        let verified = verified_folder_headers(folder_headers, &recovery_key);
        if verified.is_empty() {
            return Err(VaultError::RecoveryInvalid);
        }
        let (selected, leaves) = select_among(&verified)?;
        // The vault is built in memory from the selected header. The only write is the successor, so no file holds
        // another device's writer at any point (ADR 0011, D2).
        let file = VaultFile {
            header: file::parse_header(&selected)?,
            records: Vec::new(),
        };
        Self::restore_with_key(path, file, recovery_key, new_password, writer, leaves, true)
    }

    /// The folder header file of the vault file at `path`: its header, sealed for a count of zero, under the id that names the
    /// file. The recovery code unwraps the vault key that the seal needs. A device publishes this before it restores in a
    /// folder, so that the successor never names a header that no other device can fetch (ADR 0011, D3).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::RecoveryInvalid`] when the code does not open the file, and the I/O and format errors of reading it.
    pub fn folder_header_of_file(
        path: &Path,
        recovery_code: &SecretString,
    ) -> Result<(HeaderId, Vec<u8>), VaultError> {
        let file = file::parse(&file::read(path)?)?;
        let recovery_key =
            decode_recovery_key(recovery_code).map_err(|_| VaultError::RecoveryInvalid)?;
        let vault_key = unwrap_slot(
            recovery_key.expose_bytes(),
            SLOT_LABEL_RECOVERY,
            &file.header,
            &file.header.recovery_wrap,
        )
        .map_err(|_| VaultError::RecoveryInvalid)?;
        // The header is published only when its MAC verifies under the vault key, as the sync cycle requires (ARCHITECTURE
        // section 5.4, step 1). A header that fails here is not sent to the folder.
        verify_header(&vault_key, &file.header, file.records.len())?;
        let mut header = file.header;
        seal_header(&vault_key, &mut header, 0)?;
        Ok((header.header_id, file::encode_header(&header)?))
    }

    /// Restores the vault file at `path` with the recovery code, in the context of a folder. The successor names the leaves
    /// that the folder's verified headers show (ADR 0011, D3 rule 1). A header of this file that the folder does not hold is
    /// not named: a parent that no other device can fetch would leave the successor waiting for ever. When the folder holds
    /// no verified header, the successor names this file's header. Without the folder, a password change names only this
    /// file's header.
    ///
    /// # Errors
    ///
    /// As [`Vault::restore`], and [`VaultError::Integrity`] when the leaves do not form a valid set.
    pub fn restore_with_folder_headers(
        path: &Path,
        folder_headers: &[Vec<u8>],
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<Self, VaultError> {
        let file = file::parse(&file::read(path)?)?;
        let recovery_key =
            decode_recovery_key(&recovery_code).map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_code);
        let metas: Vec<HeaderMeta> = verified_folder_headers(folder_headers, &recovery_key)
            .into_iter()
            .map(|(meta, _)| meta)
            .collect();
        let folder_leaves = if metas.is_empty() {
            Vec::new()
        } else {
            leaf_ids(&metas).map_err(|_| VaultError::Integrity)?
        };
        let leaves = if folder_leaves.is_empty() {
            vec![file.header.header_id]
        } else {
            folder_leaves
        };
        Self::restore_with_key(
            path,
            file,
            recovery_key,
            new_password,
            writer,
            leaves,
            false,
        )
    }
}

/// The folder's headers that the recovery key opens and whose MAC verifies, with their bytes. A header that does not
/// parse, that another vault wrote, or whose MAC fails is refused, not selected (ADR 0011, D3; ADR 0007, Fail closed).
fn verified_folder_headers(
    folder_headers: &[Vec<u8>],
    recovery_key: &RecoveryKey,
) -> Vec<(HeaderMeta, Vec<u8>)> {
    let mut verified = Vec::new();
    for bytes in folder_headers {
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
        verified.push((header.selection_meta(), bytes.clone()));
    }
    verified
}

/// The bytes of the header a device starts from, and every leaf of the verified headers, which its successor names.
fn select_among(
    verified: &[(HeaderMeta, Vec<u8>)],
) -> Result<(Vec<u8>, Vec<HeaderId>), VaultError> {
    let metas: Vec<HeaderMeta> = verified.iter().map(|(meta, _)| meta.clone()).collect();
    let selected = match select_header(&metas) {
        Ok(Selection::Selected(id)) => id,
        Ok(Selection::None) | Err(_) => return Err(VaultError::Integrity),
    };
    let leaves = leaf_ids(&metas).map_err(|_| VaultError::Integrity)?;
    let bytes = verified
        .iter()
        .find(|(meta, _)| meta.id == selected)
        .map(|(_, bytes)| bytes.clone())
        .ok_or(VaultError::Integrity)?;
    Ok((bytes, leaves))
}
