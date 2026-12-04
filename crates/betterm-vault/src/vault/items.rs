//! Writes of hosts, groups, keys and known hosts, and their removal as tombstones (ADR 0007).

use super::*;

impl Vault {
    /// Stores a host. A new id creates the item. An existing id adds a record whose parents are all the current
    /// heads. Returns the revision of the new record.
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

    /// Deletes a host. Writes a tombstone whose parents are all the current heads. The history stays in the
    /// file (ADR 0007, Tombstones).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live host has the id.
    pub fn remove_host(&mut self, id: ItemId) -> Result<(), VaultError> {
        self.remove_item(id, ItemType::Host)
    }

    /// Deletes a known host key, live or replaced. Its tombstone keeps the history (ADR 0007, Tombstones).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live known host has the id. Nothing is written on error.
    pub fn remove_known_host(&mut self, id: ItemId) -> Result<(), VaultError> {
        self.remove_item(id, ItemType::KnownHost)
    }

    /// Marks the live known host `id` as replaced at `replaced_at` (Unix seconds). The record keeps its key, so
    /// the replaced key stays in the vault as history. The new key of the host is a new record.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live known host that is not already replaced has the id.
    pub fn archive_known_host(&mut self, id: ItemId, replaced_at: i64) -> Result<u64, VaultError> {
        let mut known = self
            .known_hosts()?
            .into_iter()
            .find(|known| known.id == id && known.replaced_at.is_none())
            .ok_or(VaultError::NotFound)?;
        known.replaced_at = Some(replaced_at);
        self.put_known_host(known)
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

    /// Writes a tombstone for the live item `id` of `item_type`, whose parents are all the current heads.
    pub(super) fn remove_item(
        &mut self,
        id: ItemId,
        item_type: ItemType,
    ) -> Result<(), VaultError> {
        let existing = self.live_entry(id, item_type)?;
        let revision = existing.revision.checked_add(1).ok_or(VaultError::Format)?;
        let record_id = RecordId(random_array::<16>()?);
        let payload = Payload {
            record_id,
            item_id: id,
            item_type,
            parents: existing.heads.clone(),
            revision,
            body: Body::Tombstone,
        };
        let envelope = self.seal_payload(&payload)?;
        let entry = Entry {
            item_id: id,
            item_type,
            head: record_id,
            heads: vec![record_id],
            forked: false,
            head_index: self.records.len(),
            revision,
            live: false,
        };
        self.commit(envelope, entry)
    }
}
