//! The local vault: create, open, restore, and the item operations (ADR 0002, ADR 0006, ADR 0007).
//!
//! The file holds one header and an append-only list of records. Every write rewrites the file
//! atomically (see `file::write_atomic`). The vault keeps the sealed records and a small index of
//! non-secret facts about each item: its id, its type, its current head, its revision, and whether it is
//! deleted. Secret fields are decrypted per operation and never kept in the index (ADR 0009).
//!
//! Known gaps in this pass, all Planned in the ADRs: the file holds no manifest and no high-water mark,
//! so dropping whole records or rolling the file back is not detected here (ADR 0007, Manifest and
//! High-water marks); key rotation is not implemented (key epoch 0 only). A fork whose heads hold equal
//! bodies is settled on open (`vault/settle.rs`). A fork whose bodies differ is shown by its heads, and the
//! user's choice of a body closes it (`vault/fork_review.rs`).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use betterm_crypto::constants::{
    DESKTOP_KDF_DEFAULTS, KEY_LEN, SLOT_LABEL_PASSWORD, SLOT_LABEL_RECOVERY,
};
use betterm_crypto::{
    CryptoError, KdfParams, NONCE_LEN, Sealed, VaultKey, decode_recovery_key,
    derive_folder_wrap_key, encode_recovery_key, generate_recovery_key, header_mac,
    open as aead_open, seal as aead_seal, validate_kdf_params, verify_header_mac,
};
use betterm_secret::SecretString;
use betterm_sync::{HeaderId, RecordEnvelope, RecordId, VaultId, WriterId};
use zeroize::Zeroize;

use crate::codec::{decode_payload, encode_payload};
use crate::file::{
    self, ATTEMPT_ID_LEN, ENVELOPE_VERSION, HeaderState, KEY_EPOCH, SALT_LEN, VaultFile, WRAP_LEN,
    record_aad, slot_aad,
};
use crate::random::{new_vault_key, random_array};
use crate::{
    Body, Group, Host, HostAuth, Item, ItemId, ItemType, KnownHost, Payload, SshKey, VaultError,
};

/// The recovery code, shown once when the vault is created. It has no `Clone` and no `Display`
/// (CLAUDE.md rule 4). The caller displays it once and drops it.
pub struct RecoveryCode(SecretString);

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The code is a secret, and the struct has no other field, so nothing of it is printed (CLAUDE.md rule 11).
        f.write_str("RecoveryCode")
    }
}

impl RecoveryCode {
    /// Borrows the code text for the one display. Never log or persist it.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        self.0.expose_secret()
    }
}

/// What the index keeps about one item. None of it is secret.
#[derive(Debug, Clone)]
struct Entry {
    item_id: ItemId,
    item_type: ItemType,
    /// The `record_id` of the head. When the item is forked, this is the first head in file order.
    head: RecordId,
    /// The position of that head in `Vault::records`.
    head_index: usize,
    /// Every head of the item, sorted by `record_id`. A manifest lists these (ADR 0007, Manifest).
    heads: Vec<RecordId>,
    /// True when the item has more than one head with different bodies. Reads and writes of a forked item fail
    /// with `VaultError::Fork` until the user resolves it (ADR 0007). Identical-body forks are settled on open.
    forked: bool,
    /// The revision of the head. Reported to the caller; no decision reads it (CLAUDE.md rule 12).
    revision: u64,
    /// False when the head is a tombstone.
    live: bool,
}

/// An open local vault. While it lives, it holds the Vault Key, which zeroizes on drop.
pub struct Vault {
    path: PathBuf,
    header: HeaderState,
    vault_key: VaultKey,
    records: Vec<RecordEnvelope>,
    entries: Vec<Entry>,
    /// Held while the vault lives, so no other handle writes the file (see `file::lock`).
    _lock: file::VaultLock,
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault")
            .field("items", &self.entries.len())
            .field("records", &self.records.len())
            .finish_non_exhaustive()
    }
}

mod accept;
mod folder_header;
mod fork_review;
mod join;
mod manifest;

pub use accept::AcceptOutcome;
pub use fork_review::{ForkHead, ForkedItem};
pub use manifest::ManifestCheck;
mod index;
mod items;
mod lifecycle;
mod queries;
mod records;
mod restore;
mod settle;
mod slots;

use self::index::{index_records, open_record};
use self::slots::{seal_header, unwrap_slot, verify_header, wrap_slot};

impl Vault {
    /// Opens the vault at `path` with its password. Runs Argon2id once, then verifies the header MAC
    /// and every record.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::WrongPassword`] when the password slot does not open, [`VaultError::Integrity`]
    /// when the header MAC or a record fails, [`VaultError::Format`] for a malformed file,
    /// [`VaultError::NotFound`] when there is no file, and [`VaultError::Io`] for other read failures.
    pub fn open(path: &Path, password: SecretString) -> Result<Self, VaultError> {
        let file = file::parse(&file::read(path)?)?;
        let vault_key = {
            let wrap_key = derive_folder_wrap_key(&password, &file.header.salt, &file.header.kdf)?;
            unwrap_slot(
                wrap_key.expose_bytes(),
                SLOT_LABEL_PASSWORD,
                &file.header,
                &file.header.password_wrap,
            )
            .map_err(|_| VaultError::WrongPassword)?
        };
        drop(password);
        Self::load(path, file, vault_key)
    }
    /// Locks the vault. Dropping it drops the Vault Key, which zeroizes on drop.
    pub fn lock(self) {
        drop(self);
    }
    /// Verifies the header MAC and every record, then builds the index. The caller has already unwrapped
    /// the Vault Key.
    fn load(path: &Path, file: VaultFile, vault_key: VaultKey) -> Result<Self, VaultError> {
        // The lock comes first: restore and join write the file after `load` returns, and no other handle may write
        // it in between.
        let lock = file::VaultLock::acquire(path)?;
        let VaultFile { header, records } = file;
        verify_header(&vault_key, &header, records.len())?;
        let entries = index_records(&vault_key, &header.vault_id, &records)?;
        let mut vault = Self {
            path: path.to_owned(),
            header,
            vault_key,
            records,
            entries,
            _lock: lock,
        };
        vault.settle_identical_forks()?;
        Ok(vault)
    }
}

/// A new writer identifier: 16 random bytes for a device that has none yet. The writer names the device that writes a
/// header, and it must not repeat across devices (ADR 0011, D2 and D3). Keeping one per device is Planned (M1).
///
/// # Errors
///
/// Returns [`VaultError::Crypto`] when the system's random source fails.
pub fn new_writer() -> Result<WriterId, VaultError> {
    Ok(WriterId::from_bytes(random_array::<16>()?))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod sim;
