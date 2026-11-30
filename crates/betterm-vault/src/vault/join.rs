//! Joining a folder vault from a device that has no vault file (ADR 0011, D3 and D10; the M1 exit test). The recovery
//! code opens the vault's headers, the device starts from the header the folder selects, and it writes its own
//! successor under its own writer.

use std::fs;

use betterm_crypto::RecoveryKey;
use betterm_sync::{HeaderMeta, Selection, WriterId, select_header};

use super::slots::{unwrap_slot, verify_header};
use super::*;
use crate::file;

impl Vault {
    /// Joins the folder vault at `path`, which must not exist. `folder_headers` are the bytes of the folder's header
    /// files, in any order. The device verifies each header it can open with `recovery_code`, selects among them, and
    /// starts from the selected one. A password change then writes this device's successor, as `writer`, and the vault
    /// is open. The records come from a folder pass after the join (ADR 0007, Verification).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::AlreadyExists`] when anything is at `path`, [`VaultError::RecoveryInvalid`] when the code
    /// opens no verified header of the folder, [`VaultError::Integrity`] when the verified headers do not select one
    /// (for example, a successor whose parent the folder does not hold yet), and the errors of the restore step. A
    /// failed join leaves no file at `path`.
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
        let selected = select_folder_header(folder_headers, &recovery_key)?;
        file::write_atomic(path, &header_only_file(&selected))?;
        let result = file::parse(&file::read(path)?).and_then(|file| {
            Self::restore_with_key(path, file, recovery_key, new_password, writer)
        });
        if result.is_err() {
            // Nothing is joined, so the file the join wrote must not stay behind and block the next attempt.
            let _ = fs::remove_file(path);
        }
        result
    }
}

/// The header the joining device starts from: the selected header among the folder's headers that the recovery key
/// opens and whose MAC verifies. A header that does not parse, that another vault wrote, or whose MAC fails is refused,
/// not selected (ADR 0011, D3; ADR 0007, Fail closed).
fn select_folder_header(
    folder_headers: &[Vec<u8>],
    recovery_key: &RecoveryKey,
) -> Result<Vec<u8>, VaultError> {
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
    let index = verified
        .iter()
        .find(|(meta, _)| meta.id == selected)
        .map(|(_, index)| *index)
        .ok_or(VaultError::Integrity)?;
    folder_headers
        .get(index)
        .cloned()
        .ok_or(VaultError::Integrity)
}

/// The local file of a vault with no records: the folder header bytes and a record count of zero. Its header MAC is the
/// folder header's, because both cover a count of zero (ADR 0011, D2).
fn header_only_file(folder_header: &[u8]) -> Vec<u8> {
    let mut bytes = folder_header.to_vec();
    bytes.extend_from_slice(&0u32.to_be_bytes());
    bytes
}
