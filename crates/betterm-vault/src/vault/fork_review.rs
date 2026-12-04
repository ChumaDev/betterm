//! Choosing a version of a fork (ADR 0007, Forks and resolution). The user sees the heads of a forked item, picks the
//! body of one of them, and one resolution record closes the fork. Heads with equal bodies are not a fork and are never
//! resolved (ADR 0012).
//!
//! A resolution checks the heads the user was shown against the heads the item has now. A fork that changed since
//! then is refused, and nothing is written. No revision number is read to decide anything (CLAUDE.md rule 12).

use std::fmt;

use super::*;

/// One head of a forked item: a record that holds one version of it. The body holds item content, so this struct
/// derives no `Debug`. Its `Debug` lists the record and whether it is a deletion (CLAUDE.md rule 11).
pub struct ForkHead {
    /// The record that holds this version.
    pub record_id: RecordId,
    /// The version: an item body, or a deletion.
    pub body: Body,
}

impl ForkHead {
    /// Whether this version is a deletion.
    #[must_use]
    pub fn is_tombstone(&self) -> bool {
        matches!(self.body, Body::Tombstone)
    }
}

impl fmt::Debug for ForkHead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ForkHead")
            .field("record_id", &self.record_id)
            .field("tombstone", &self.is_tombstone())
            .finish_non_exhaustive()
    }
}

/// A forked item and its kind. None of its content is in this value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForkedItem {
    pub item_id: ItemId,
    pub item_type: ItemType,
}

impl Vault {
    /// Lists the forked items, in item id order. Nothing is decrypted.
    #[must_use]
    pub fn forked_items(&self) -> Vec<ForkedItem> {
        let mut forked: Vec<ForkedItem> = self
            .entries
            .iter()
            .filter(|entry| entry.forked)
            .map(|entry| ForkedItem {
                item_id: entry.item_id,
                item_type: entry.item_type,
            })
            .collect();
        forked.sort_by_key(|item| item.item_id.0);
        forked
    }

    /// Returns the heads of a forked item, each with its body decrypted for this call. The heads are in record id order.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when the id is not in the vault, and [`VaultError::NotForked`] when the item has
    /// one head.
    pub fn fork_heads(&self, item_id: ItemId) -> Result<Vec<ForkHead>, VaultError> {
        Ok(self
            .head_payloads(item_id)?
            .into_iter()
            .map(|payload| ForkHead {
                record_id: payload.record_id,
                body: payload.body,
            })
            .collect())
    }

    /// Closes a fork with the body of `chosen_head`. `seen_heads` are the heads the caller was shown. When they are not
    /// the heads the item has now, as a set, the call returns [`VaultError::ForkChanged`] and writes nothing. When
    /// `chosen_head` is not one of `seen_heads`, the call returns [`VaultError::HeadNotSeen`] and writes nothing.
    /// Otherwise one resolution record is written: its body is the chosen head's body (a deletion when the chosen head is
    /// a tombstone), and its parents are all the heads. The file is written once, and the item has one head afterwards.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] for an unknown item, [`VaultError::ForkChanged`] for stale heads,
    /// [`VaultError::NotForked`] for an item with one head, and [`VaultError::HeadNotSeen`] for a chosen head the caller
    /// did not see. The file is unchanged on error.
    pub fn resolve_fork(
        &mut self,
        item_id: ItemId,
        seen_heads: &[RecordId],
        chosen_head: RecordId,
    ) -> Result<(), VaultError> {
        let unchanged = same_set(&self.entry(item_id)?.heads, seen_heads);
        if !unchanged {
            return Err(VaultError::ForkChanged);
        }
        let heads = self.head_payloads(item_id)?;
        if !seen_heads.contains(&chosen_head) {
            return Err(VaultError::HeadNotSeen);
        }
        let chosen = heads
            .iter()
            .find(|payload| payload.record_id == chosen_head)
            .ok_or(VaultError::HeadNotSeen)?;
        let refs: Vec<&Payload> = heads.iter().collect();
        self.write_resolution(chosen, &refs)
    }

    /// Writes the record that closes a fork with different bodies (ADR 0007, Forks and resolution). Its body is a copy of
    /// `chosen`'s body, its parents are all of `heads` in byte order, and its revision is one more than the largest revision
    /// of `heads`. It is sealed and committed like any record, so the item has one head after the write.
    ///
    /// # Errors
    ///
    /// Returns the error of the seal or of the write. Nothing changes on error.
    pub(super) fn write_resolution(
        &mut self,
        chosen: &Payload,
        heads: &[&Payload],
    ) -> Result<(), VaultError> {
        let mut parents: Vec<RecordId> = heads.iter().map(|payload| payload.record_id).collect();
        parents.sort_by_key(|id| id.0);
        let revision = heads
            .iter()
            .map(|payload| payload.revision)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(VaultError::Format)?;
        // The body is copied through the codec, because a payload is not Clone (CLAUDE.md rule 11).
        let mut resolved = decode_payload(encode_payload(chosen)?.as_slice())?;
        resolved.record_id = RecordId(random_array::<16>()?);
        resolved.parents = parents;
        resolved.revision = revision;

        let envelope = self.seal_payload(&resolved)?;
        let entry = Entry {
            item_id: resolved.item_id,
            item_type: resolved.item_type,
            head: resolved.record_id,
            heads: vec![resolved.record_id],
            head_index: self.records.len(),
            revision,
            live: matches!(resolved.body, Body::Item(_)),
            forked: false,
        };
        self.commit(envelope, entry)
    }

    /// The index entry of an item.
    fn entry(&self, item_id: ItemId) -> Result<&Entry, VaultError> {
        self.entries
            .iter()
            .find(|entry| entry.item_id == item_id)
            .ok_or(VaultError::NotFound)
    }

    /// The decrypted heads of a forked item, in record id order. Each record is opened under the vault key.
    fn head_payloads(&self, item_id: ItemId) -> Result<Vec<Payload>, VaultError> {
        let entry = self.entry(item_id)?;
        if !entry.forked {
            return Err(VaultError::NotForked);
        }
        entry
            .heads
            .iter()
            .map(|head| {
                let envelope = self
                    .records
                    .iter()
                    .find(|envelope| envelope.record_id == *head)
                    .ok_or(VaultError::Integrity)?;
                open_record(&self.vault_key, &self.header.vault_id, envelope)
            })
            .collect()
    }
}

/// Whether two lists hold the same record ids, as sets. The order of the shown heads does not matter.
fn same_set(current: &[RecordId], seen: &[RecordId]) -> bool {
    let current: HashSet<RecordId> = current.iter().copied().collect();
    let seen: HashSet<RecordId> = seen.iter().copied().collect();
    current == seen
}
