//! The manifest of a vault version: the sealed list of each item's heads (ADR 0007, Manifest; ADR 0011, D8).
//!
//! A manifest records the heads its writer saw. It chooses no head: the records do. It does two things. A head that a
//! current-epoch manifest lists and this vault does not hold is a missing reference (ADR 0007, Missing references). And
//! the next manifest's sequence follows the highest one, which is a write precondition and never a rollback mark
//! (ADR 0011, D8).

use std::cmp::Ordering;
use std::collections::HashSet;

use zeroize::Zeroize;

use betterm_crypto::{Sealed, derive_manifest_key, open as aead_open, seal as aead_seal};
use betterm_sync::RecordId;

use super::*;
use crate::codec::Writer;
use crate::file::KEY_EPOCH;

mod layout;

use layout::{Entries, decode_body, encode_body, manifest_aad, plain_fields};

/// What the checks that need no key say about the manifests the backend holds, and the decisions that follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestCheck {
    /// The highest sequence any manifest file carries, read from its plain field. `None` when there is no manifest.
    pub highest_sequence: Option<u64>,
    /// Manifests of a later key epoch. They are PENDING and are not decrypted (ADR 0007).
    pub pending: usize,
    /// Current-epoch manifests that do not decrypt or have the wrong layout. They are refused, and the check goes on
    /// (ADR 0007, Integrity errors).
    pub refused: usize,
    /// Heads that a current-epoch manifest lists and this vault does not hold, sorted (ADR 0007, Missing references).
    pub missing: Vec<RecordId>,
    /// True when this device should write a manifest now: one of its heads is listed by no current-epoch manifest (ADR
    /// 0011, D11).
    pub write_due: bool,
}

/// One manifest after the checks that need no decryption (ADR 0007, Verification of a manifest, step 1).
enum Opened {
    Current { sequence: u64, entries: Entries },
    Pending,
    Superseded,
}

impl Vault {
    /// The items and their heads, sorted by item id: what a manifest of this vault lists.
    pub(super) fn manifest_entries(&self) -> Entries {
        let mut entries: Entries = self
            .entries
            .iter()
            .map(|entry| (entry.item_id, entry.heads.clone()))
            .collect();
        entries.sort_by_key(|entry| entry.0.0);
        entries
    }

    /// Seals the manifest of this vault at `sequence` (ADR 0007, Manifest). The plain fields are `key_epoch`,
    /// `sequence`, the nonce and the ciphertext, in that order.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Crypto`] when the randomness or the cipher fails, and [`VaultError::Format`] when a
    /// count does not fit its width.
    pub fn seal_manifest(&self, sequence: u64) -> Result<Vec<u8>, VaultError> {
        let body = encode_body(sequence, &self.manifest_entries())?;
        let key = self.manifest_key()?;
        let aad = manifest_aad(&self.header.vault_id, KEY_EPOCH, sequence);
        let sealed = aead_seal(&key, &aad, &body)?;

        let mut writer = Writer::new();
        writer.u32(KEY_EPOCH);
        writer.u64(sequence);
        writer.raw(&sealed.nonce);
        writer.raw(&sealed.ciphertext);
        Ok(writer.finish())
    }

    /// Checks the manifests a backend holds, and reports what the sync pass must do about them (ADR 0007, Manifest and
    /// Missing references; ADR 0011, D8 and D11). Nothing is applied here.
    ///
    /// A manifest that does not decrypt, or that has the wrong layout, is refused, and the check goes on. One damaged file
    /// in the folder must not stop every device from writing. A later epoch is PENDING, and its plain sequence is not read,
    /// because nothing in it is authenticated yet.
    ///
    /// # Errors
    ///
    /// Returns the errors of the vault itself, such as a failed key derivation. A damaged manifest is not an error here.
    pub fn check_manifests(&self, manifests: &[Vec<u8>]) -> Result<ManifestCheck, VaultError> {
        let mut current: Vec<(u64, Entries)> = Vec::new();
        let mut pending = 0;
        let mut refused = 0;
        for bytes in manifests {
            match self.open_manifest(bytes) {
                Ok(Opened::Current { sequence, entries }) => current.push((sequence, entries)),
                Ok(Opened::Pending) => pending += 1,
                Ok(Opened::Superseded) => {}
                Err(VaultError::Integrity | VaultError::Format) => refused += 1,
                Err(other) => return Err(other),
            }
        }

        // The next sequence follows verified manifests only. Nothing that is not authenticated can move it.
        let highest_sequence = current.iter().map(|(sequence, _)| *sequence).max();

        // Every head that some current-epoch manifest lists. This union only grows, because this code never removes a
        // manifest. So a device writes until each of its heads is in the union, and then it stops (ADR 0011, D11).
        let listed: HashSet<RecordId> = current
            .iter()
            .flat_map(|(_, entries)| entries.iter().flat_map(|(_, heads)| heads.iter().copied()))
            .collect();
        let held: HashSet<RecordId> = self.records.iter().map(|record| record.record_id).collect();
        let mut missing: Vec<RecordId> = listed
            .iter()
            .filter(|id| !held.contains(id))
            .copied()
            .collect();
        missing.sort_by_key(|id| id.0);
        let write_due = self
            .manifest_entries()
            .iter()
            .flat_map(|(_, heads)| heads.iter())
            .any(|head| !listed.contains(head));

        Ok(ManifestCheck {
            highest_sequence,
            pending,
            refused,
            missing,
            write_due,
        })
    }

    /// The Manifest Key of this epoch, as a `VaultKey` for the AEAD call. The slot keys use the same copy.
    fn manifest_key(&self) -> Result<VaultKey, VaultError> {
        let key = derive_manifest_key(&self.vault_key)?;
        // The bytes move into the cipher's key type. The local copy is wiped, so no stack copy of the key survives.
        let mut bytes = *key.expose_bytes();
        let vault_key = VaultKey::from_bytes(bytes);
        bytes.zeroize();
        Ok(vault_key)
    }

    /// Opens one manifest. A later epoch is PENDING and is not decrypted; a lower one is superseded history.
    fn open_manifest(&self, bytes: &[u8]) -> Result<Opened, VaultError> {
        let (key_epoch, sequence, nonce, ciphertext) = plain_fields(bytes)?;
        match key_epoch.cmp(&KEY_EPOCH) {
            Ordering::Greater => return Ok(Opened::Pending),
            Ordering::Less => return Ok(Opened::Superseded),
            Ordering::Equal => {}
        }
        let key = self.manifest_key()?;
        let aad = manifest_aad(&self.header.vault_id, key_epoch, sequence);
        let sealed = Sealed {
            nonce,
            ciphertext: ciphertext.to_vec(),
        };
        let plaintext = aead_open(&key, &aad, &sealed).map_err(|_| VaultError::Integrity)?;
        let (body_sequence, entries) = decode_body(plaintext.expose_secret())?;
        if body_sequence != sequence {
            return Err(VaultError::Integrity);
        }
        Ok(Opened::Current { sequence, entries })
    }
}
