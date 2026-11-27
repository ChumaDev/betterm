//! The local vault: create, open, restore, and the item operations (ADR 0002, ADR 0006, ADR 0007).
//!
//! The file holds one header and an append-only list of records. Every write rewrites the file
//! atomically (see `file::write_atomic`). The vault keeps the sealed records and a small index of
//! non-secret facts about each item: its id, its type, its current head, its revision, and whether it is
//! deleted. Secret fields are decrypted per operation and never kept in the index (ADR 0009).
//!
//! Known gaps in this pass, all Planned in the ADRs: the file holds no manifest and no high-water mark,
//! so dropping whole records or rolling the file back is not detected here (ADR 0007, Manifest and
//! High-water marks); a fork in the file is an integrity error, not a resolution (ADR 0007, Forks and
//! resolution); key rotation is not implemented (key epoch 0 only).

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
use betterm_sync::{RecordEnvelope, RecordId, VaultId};
use zeroize::Zeroize;

use crate::codec::{decode_payload, encode_payload};
use crate::file::{
    self, ENVELOPE_VERSION, HeaderState, KEY_EPOCH, SALT_LEN, VaultFile, WRAP_LEN, record_aad,
    slot_aad,
};
use crate::random::{new_vault_key, random_array};
use crate::{
    Body, Group, Host, HostAuth, Item, ItemId, ItemType, KnownHost, Payload, SshKey, VaultError,
};

/// The recovery code, shown once when the vault is created. It has no `Clone` and no `Display`
/// (CLAUDE.md rule 4). The caller displays it once and drops it.
#[derive(Debug)]
pub struct RecoveryCode(SecretString);

impl RecoveryCode {
    /// Borrows the code text for the one display. Never log or persist it.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        self.0.expose_secret()
    }
}

/// What the index keeps about one item. None of it is secret.
#[derive(Debug, Clone, Copy)]
struct Entry {
    item_id: ItemId,
    item_type: ItemType,
    /// The `record_id` of the current head.
    head: RecordId,
    /// The position of the head in `Vault::records`.
    head_index: usize,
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
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault")
            .field("items", &self.entries.len())
            .field("records", &self.records.len())
            .finish_non_exhaustive()
    }
}

impl Vault {
    /// Creates a vault at `path` with the desktop Argon2id defaults (ADR 0009). Returns the open vault
    /// and the recovery code, which the caller shows once.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::AlreadyExists`] if anything is at `path`, [`VaultError::Crypto`] if the
    /// random source or the KDF fails, and [`VaultError::Io`] if the file cannot be written.
    pub fn create(path: &Path, password: SecretString) -> Result<(Self, RecoveryCode), VaultError> {
        Self::create_with_kdf(path, password, DESKTOP_KDF_DEFAULTS)
    }

    /// Creates a vault with explicit Argon2id costs. The costs are checked against the ADR 0009 bounds
    /// before any memory is allocated.
    ///
    /// # Errors
    ///
    /// As [`Vault::create`], and [`VaultError::Crypto`] for costs outside the bounds.
    pub fn create_with_kdf(
        path: &Path,
        password: SecretString,
        kdf: KdfParams,
    ) -> Result<(Self, RecoveryCode), VaultError> {
        if file::exists(path)? {
            return Err(VaultError::AlreadyExists);
        }
        validate_kdf_params(&kdf)?;
        let vault_id = VaultId(random_array::<16>()?);
        let salt = random_array::<SALT_LEN>()?;
        let vault_key = new_vault_key()?;
        let recovery_key = generate_recovery_key()?;
        let code = encode_recovery_key(&recovery_key);
        let wrap_key = derive_folder_wrap_key(&password, &salt, &kdf)?;
        drop(password);

        let mut header = HeaderState {
            vault_id,
            header_revision: 1,
            kdf,
            salt,
            password_wrap: Vec::new(),
            recovery_wrap: Vec::new(),
            mac: [0; file::MAC_LEN],
        };
        header.password_wrap = wrap_slot(
            wrap_key.expose_bytes(),
            SLOT_LABEL_PASSWORD,
            &header,
            &vault_key,
        )?;
        header.recovery_wrap = wrap_slot(
            recovery_key.expose_bytes(),
            SLOT_LABEL_RECOVERY,
            &header,
            &vault_key,
        )?;
        header.mac = header_mac(&vault_key, &header.message()?)?;

        let bytes = file::encode(&header, &[])?;
        file::write_atomic(path, &bytes)?;
        let vault = Self {
            path: path.to_owned(),
            header,
            vault_key,
            records: Vec::new(),
            entries: Vec::new(),
        };
        Ok((vault, RecoveryCode(code)))
    }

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
    ) -> Result<Self, VaultError> {
        let file = file::parse(&file::read(path)?)?;
        let recovery_key =
            decode_recovery_key(&recovery_code).map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_code);
        let vault_key = unwrap_slot(
            recovery_key.expose_bytes(),
            SLOT_LABEL_RECOVERY,
            &file.header,
            &file.header.recovery_wrap,
        )
        .map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_key);
        let mut vault = Self::load(path, file, vault_key)?;

        let mut header = vault.header.clone();
        header.header_revision = header
            .header_revision
            .checked_add(1)
            .ok_or(VaultError::Format)?;
        let wrap_key = derive_folder_wrap_key(&new_password, &header.salt, &header.kdf)?;
        drop(new_password);
        header.password_wrap = wrap_slot(
            wrap_key.expose_bytes(),
            SLOT_LABEL_PASSWORD,
            &header,
            &vault.vault_key,
        )?;
        header.mac = header_mac(&vault.vault_key, &header.message()?)?;
        {
            let records: Vec<&RecordEnvelope> = vault.records.iter().collect();
            file::write_atomic(path, &file::encode(&header, &records)?)?;
        }
        vault.header = header;
        Ok(vault)
    }

    /// Stores a host. A new id creates the item. An existing id adds a record whose parent is the current
    /// head. Returns the revision of the new record.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::AlreadyExists`] when the id belongs to an item of another type, and
    /// [`VaultError::Io`] when the file cannot be written. On error nothing changes.
    pub fn put_host(&mut self, host: Host) -> Result<u64, VaultError> {
        self.put_item(Item::Host(host))
    }

    /// Stores a trusted host key. Same rules as [`Vault::put_host`].
    ///
    /// # Errors
    ///
    /// As [`Vault::put_host`].
    pub fn put_known_host(&mut self, known: KnownHost) -> Result<u64, VaultError> {
        self.put_item(Item::KnownHost(known))
    }

    /// Stores a group. A new id creates the group, and an existing id adds a record. Same rules as
    /// [`Vault::put_host`].
    ///
    /// # Errors
    ///
    /// As [`Vault::put_host`].
    pub fn put_group(&mut self, group: Group) -> Result<u64, VaultError> {
        self.put_item(Item::Group(group))
    }

    /// Stores an SSH key with its passphrase. Same rules as [`Vault::put_host`]. The PEM bytes and the
    /// passphrase are sealed with the record and never written in plaintext.
    ///
    /// # Errors
    ///
    /// As [`Vault::put_host`].
    pub fn put_ssh_key(&mut self, key: SshKey) -> Result<u64, VaultError> {
        self.put_item(Item::SshKey(key))
    }

    /// Deletes a host. Writes a tombstone whose parent is the current head. The history stays in the
    /// file (ADR 0007, Tombstones).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live host has the id.
    pub fn remove_host(&mut self, id: ItemId) -> Result<(), VaultError> {
        self.remove_item(id, ItemType::Host)
    }

    /// Deletes an SSH key. Its tombstone keeps the history, as for a host (ADR 0007, Tombstones).
    ///
    /// The key is removed only when no live host refers to it. A host is the only item that refers to a
    /// key in this pass. An `Identity` may refer to a key too, but no identity can be stored yet, so the
    /// check does not read identities.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live key has the id, and [`VaultError::InUse`] when a live
    /// host refers to it. Nothing is written on error.
    pub fn remove_ssh_key(&mut self, id: ItemId) -> Result<(), VaultError> {
        self.live_entry(id, ItemType::SshKey)?;
        let referenced = self
            .hosts()?
            .iter()
            .any(|host| matches!(host.auth, HostAuth::Key(key) if key == id));
        if referenced {
            return Err(VaultError::InUse);
        }
        self.remove_item(id, ItemType::SshKey)
    }

    /// Writes a tombstone for the live item `id` of `item_type`, whose parent is the current head.
    fn remove_item(&mut self, id: ItemId, item_type: ItemType) -> Result<(), VaultError> {
        let existing = self.live_entry(id, item_type)?;
        let revision = existing.revision.checked_add(1).ok_or(VaultError::Format)?;
        let record_id = RecordId(random_array::<16>()?);
        let payload = Payload {
            record_id,
            item_id: id,
            item_type,
            parents: vec![existing.head],
            revision,
            body: Body::Tombstone,
        };
        let envelope = self.seal_payload(&payload)?;
        let entry = Entry {
            item_id: id,
            item_type,
            head: record_id,
            head_index: self.records.len(),
            revision,
            live: false,
        };
        self.commit(envelope, entry)
    }

    /// Returns one live host, decrypted for this call.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live host has the id.
    pub fn get_host(&self, id: ItemId) -> Result<Host, VaultError> {
        let entry = self.live_entry(id, ItemType::Host)?;
        match self.decode_head(&entry)?.body {
            Body::Item(Item::Host(host)) => Ok(host),
            _ => Err(VaultError::Format),
        }
    }

    /// Returns every live group, decrypted for this call, in id order.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] or [`VaultError::Format`] if a record fails on decryption.
    pub fn groups(&self) -> Result<Vec<Group>, VaultError> {
        let mut groups = Vec::new();
        for entry in self.live_entries(ItemType::Group) {
            match self.decode_head(&entry)?.body {
                Body::Item(Item::Group(group)) => groups.push(group),
                _ => return Err(VaultError::Format),
            }
        }
        groups.sort_by_key(|group| group.id.0);
        Ok(groups)
    }

    /// Returns the live group whose name equals `name`, or `None`. The match is case-sensitive and exact.
    /// When two live groups have that name, the one with the smaller id is returned.
    ///
    /// # Errors
    ///
    /// As [`Vault::groups`].
    pub fn get_group_by_name(&self, name: &str) -> Result<Option<Group>, VaultError> {
        Ok(self.groups()?.into_iter().find(|group| group.name == name))
    }

    /// Returns one live SSH key, decrypted for this call, or `None` when no live key has the id. A record
    /// that fails to decrypt is an error, not `None`.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] or [`VaultError::Format`] if the record fails on decryption.
    pub fn get_ssh_key(&self, id: ItemId) -> Result<Option<SshKey>, VaultError> {
        let Some(entry) = self
            .live_entries(ItemType::SshKey)
            .into_iter()
            .find(|entry| entry.item_id == id)
        else {
            return Ok(None);
        };
        match self.decode_head(&entry)?.body {
            Body::Item(Item::SshKey(key)) => Ok(Some(key)),
            _ => Err(VaultError::Format),
        }
    }

    /// Returns every live host, decrypted for this call.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] or [`VaultError::Format`] if a record fails on decryption.
    pub fn hosts(&self) -> Result<Vec<Host>, VaultError> {
        let mut hosts = Vec::new();
        for entry in self.live_entries(ItemType::Host) {
            match self.decode_head(&entry)?.body {
                Body::Item(Item::Host(host)) => hosts.push(host),
                _ => return Err(VaultError::Format),
            }
        }
        Ok(hosts)
    }

    /// Returns every live trusted host key, decrypted for this call.
    ///
    /// # Errors
    ///
    /// As [`Vault::hosts`].
    pub fn known_hosts(&self) -> Result<Vec<KnownHost>, VaultError> {
        let mut known = Vec::new();
        for entry in self.live_entries(ItemType::KnownHost) {
            match self.decode_head(&entry)?.body {
                Body::Item(Item::KnownHost(key)) => known.push(key),
                _ => return Err(VaultError::Format),
            }
        }
        Ok(known)
    }

    /// Returns the revision of the current head of an item, live or deleted. Informational only.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when the id is not in the vault.
    pub fn revision(&self, item_id: ItemId) -> Result<u64, VaultError> {
        self.entries
            .iter()
            .find(|entry| entry.item_id == item_id)
            .map(|entry| entry.revision)
            .ok_or(VaultError::NotFound)
    }

    /// Locks the vault. Dropping it drops the Vault Key, which zeroizes on drop.
    pub fn lock(self) {
        drop(self);
    }

    /// Verifies the header MAC and every record, then builds the index. The caller has already unwrapped
    /// the Vault Key.
    fn load(path: &Path, file: VaultFile, vault_key: VaultKey) -> Result<Self, VaultError> {
        let VaultFile { header, records } = file;
        verify_header_mac(&vault_key, &header.message()?, &header.mac).map_err(mac_error)?;
        let entries = index_records(&vault_key, &header.vault_id, &records)?;
        Ok(Self {
            path: path.to_owned(),
            header,
            vault_key,
            records,
            entries,
        })
    }

    fn put_item(&mut self, item: Item) -> Result<u64, VaultError> {
        let item_id = item.id();
        let item_type = item.item_type();
        let (parents, revision) = match self
            .entries
            .iter()
            .copied()
            .find(|entry| entry.item_id == item_id)
        {
            Some(existing) if existing.item_type == item_type => (
                vec![existing.head],
                existing.revision.checked_add(1).ok_or(VaultError::Format)?,
            ),
            Some(_) => return Err(VaultError::AlreadyExists),
            None => (Vec::new(), 1),
        };
        let record_id = RecordId(random_array::<16>()?);
        let payload = Payload {
            record_id,
            item_id,
            item_type,
            parents,
            revision,
            body: Body::Item(item),
        };
        let envelope = self.seal_payload(&payload)?;
        let entry = Entry {
            item_id,
            item_type,
            head: record_id,
            head_index: self.records.len(),
            revision,
            live: true,
        };
        self.commit(envelope, entry)?;
        Ok(revision)
    }

    fn seal_payload(&self, payload: &Payload) -> Result<RecordEnvelope, VaultError> {
        let plaintext = encode_payload(payload)?;
        let aad = record_aad(
            &self.header.vault_id,
            KEY_EPOCH,
            ENVELOPE_VERSION,
            &payload.record_id,
            payload.revision,
        );
        let sealed = aead_seal(&self.vault_key, &aad, plaintext.as_slice())?;
        Ok(RecordEnvelope {
            record_id: payload.record_id,
            revision: payload.revision,
            parents: payload.parents.clone(),
            key_epoch: KEY_EPOCH,
            envelope_version: ENVELOPE_VERSION,
            nonce: sealed.nonce,
            ciphertext: sealed.ciphertext,
        })
    }

    /// Writes the file with the new record appended. The in-memory state changes only after the write
    /// succeeds.
    fn commit(&mut self, envelope: RecordEnvelope, entry: Entry) -> Result<(), VaultError> {
        let bytes = {
            let mut records: Vec<&RecordEnvelope> = self.records.iter().collect();
            records.push(&envelope);
            file::encode(&self.header, &records)?
        };
        file::write_atomic(&self.path, &bytes)?;
        self.records.push(envelope);
        match self
            .entries
            .iter()
            .position(|existing| existing.item_id == entry.item_id)
        {
            Some(index) => self.entries[index] = entry,
            None => self.entries.push(entry),
        }
        Ok(())
    }

    fn live_entry(&self, id: ItemId, item_type: ItemType) -> Result<Entry, VaultError> {
        self.live_entries(item_type)
            .into_iter()
            .find(|entry| entry.item_id == id)
            .ok_or(VaultError::NotFound)
    }

    fn live_entries(&self, item_type: ItemType) -> Vec<Entry> {
        self.entries
            .iter()
            .copied()
            .filter(|entry| entry.live && entry.item_type == item_type)
            .collect()
    }

    fn decode_head(&self, entry: &Entry) -> Result<Payload, VaultError> {
        let envelope = self
            .records
            .get(entry.head_index)
            .ok_or(VaultError::Format)?;
        if envelope.record_id != entry.head {
            return Err(VaultError::Format);
        }
        open_record(&self.vault_key, &self.header.vault_id, envelope)
    }
}

/// Opens and checks one record: the AEAD tag under the record AAD, the payload, and the repeated fields.
fn open_record(
    vault_key: &VaultKey,
    vault_id: &VaultId,
    envelope: &RecordEnvelope,
) -> Result<Payload, VaultError> {
    let aad = record_aad(
        vault_id,
        envelope.key_epoch,
        envelope.envelope_version,
        &envelope.record_id,
        envelope.revision,
    );
    let sealed = Sealed {
        nonce: envelope.nonce,
        ciphertext: envelope.ciphertext.clone(),
    };
    let plaintext = aead_open(vault_key, &aad, &sealed).map_err(|_| VaultError::Integrity)?;
    let payload = decode_payload(plaintext.expose_secret())?;
    payload.check_against(envelope)?;
    Ok(payload)
}

/// Builds the item index from the records. Every record is opened here, so a bad record fails the open.
///
/// Each item must have exactly one head: a record that no other record of the same item lists as a
/// parent. Every parent must be a record of the same item, listed once and in byte order. A file that
/// breaks any of these rules is an integrity error (ADR 0007, Record format and Forks and resolution).
fn index_records(
    vault_key: &VaultKey,
    vault_id: &VaultId,
    records: &[RecordEnvelope],
) -> Result<Vec<Entry>, VaultError> {
    let mut seen = HashSet::with_capacity(records.len());
    let mut payloads = Vec::with_capacity(records.len());
    for envelope in records {
        if !seen.insert(envelope.record_id) {
            return Err(VaultError::Integrity);
        }
        if envelope.key_epoch != KEY_EPOCH || envelope.envelope_version != ENVELOPE_VERSION {
            return Err(VaultError::Format);
        }
        payloads.push(open_record(vault_key, vault_id, envelope)?);
    }

    let mut members: HashMap<ItemId, Vec<usize>> = HashMap::new();
    let mut item_order = Vec::new();
    for (index, payload) in payloads.iter().enumerate() {
        let slot = members.entry(payload.item_id).or_default();
        if slot.is_empty() {
            item_order.push(payload.item_id);
        }
        slot.push(index);
    }

    let mut entries = Vec::with_capacity(item_order.len());
    for item_id in item_order {
        let indices = members.get(&item_id).ok_or(VaultError::Integrity)?;
        let &first = indices.first().ok_or(VaultError::Integrity)?;
        let item_type = payloads[first].item_type;
        let own: HashSet<RecordId> = indices.iter().map(|&i| payloads[i].record_id).collect();

        let mut referenced = HashSet::new();
        for &index in indices {
            let payload = &payloads[index];
            if payload.item_type != item_type || !parents_are_well_formed(payload, &own) {
                return Err(VaultError::Integrity);
            }
            referenced.extend(payload.parents.iter().copied());
        }

        let heads: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&index| !referenced.contains(&payloads[index].record_id))
            .collect();
        let [head] = heads.as_slice() else {
            return Err(VaultError::Integrity);
        };
        let head_payload = &payloads[*head];
        entries.push(Entry {
            item_id,
            item_type,
            head: head_payload.record_id,
            head_index: *head,
            revision: head_payload.revision,
            live: matches!(head_payload.body, Body::Item(_)),
        });
    }
    Ok(entries)
}

/// A record's parents are its own item's records, never the record itself, sorted and without repeats.
fn parents_are_well_formed(payload: &Payload, own: &HashSet<RecordId>) -> bool {
    payload
        .parents
        .iter()
        .all(|parent| own.contains(parent) && *parent != payload.record_id)
        && payload.parents.windows(2).all(|pair| pair[0].0 < pair[1].0)
}

/// Builds the key for a wrap. `seal` and `open` take a `VaultKey`, and a wrap uses the same cipher under
/// the WrapKey or RecoveryKey bytes. The bytes move into a `VaultKey` for the call, and that value
/// zeroizes on drop. The crypto crate should expose the AEAD over a generic key (see the report).
fn slot_key(bytes: &[u8; KEY_LEN]) -> VaultKey {
    VaultKey::from_bytes(*bytes)
}

/// Wraps the Vault Key for one slot: `nonce || ciphertext`, 72 bytes (ADR 0006, Wraps and their AAD).
fn wrap_slot(
    key: &[u8; KEY_LEN],
    label: &[u8],
    header: &HeaderState,
    vault_key: &VaultKey,
) -> Result<Vec<u8>, VaultError> {
    let aad = slot_aad(&header.vault_id, label);
    let sealed = aead_seal(&slot_key(key), &aad, vault_key.expose_bytes())?;
    let mut wrap = Vec::with_capacity(WRAP_LEN);
    wrap.extend_from_slice(&sealed.nonce);
    wrap.extend_from_slice(&sealed.ciphertext);
    Ok(wrap)
}

/// Unwraps the Vault Key from one slot. Any failure is a decryption failure: a wrong key, a changed
/// byte, or a changed AAD (vault id or format version) look the same to the caller.
fn unwrap_slot(
    key: &[u8; KEY_LEN],
    label: &[u8],
    header: &HeaderState,
    wrap: &[u8],
) -> Result<VaultKey, CryptoError> {
    let (nonce_bytes, ciphertext) = wrap
        .split_at_checked(NONCE_LEN)
        .ok_or(CryptoError::Decryption)?;
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(nonce_bytes);
    let sealed = Sealed {
        nonce,
        ciphertext: ciphertext.to_vec(),
    };
    let aad = slot_aad(&header.vault_id, label);
    let plaintext = aead_open(&slot_key(key), &aad, &sealed)?;
    let mut raw: [u8; KEY_LEN] = plaintext
        .expose_secret()
        .try_into()
        .map_err(|_| CryptoError::Decryption)?;
    let vault_key = VaultKey::from_bytes(raw);
    raw.zeroize();
    Ok(vault_key)
}

fn mac_error(error: CryptoError) -> VaultError {
    match error {
        CryptoError::MacMismatch => VaultError::Integrity,
        other => VaultError::Crypto(other),
    }
}

#[cfg(test)]
mod tests;
