//! Settling identical-body forks on open (ADR 0007, Forks and resolution). A fork whose heads all hold the same
//! content resolves with no user action: one record whose parents are all the heads is written. A fork whose
//! bodies differ stays a fork, and the user picks a body.

use super::*;
use crate::codec::body_bytes;
use crate::merge::heads;

impl Vault {
    /// Writes one resolution record for each fork whose heads hold equal bodies. The file is written only when a
    /// fork resolves. A fork with different bodies is left as it is.
    pub(super) fn settle_identical_forks(&mut self) -> Result<(), VaultError> {
        let forked: Vec<ItemId> = self
            .entries
            .iter()
            .filter(|entry| entry.forked)
            .map(|entry| entry.item_id)
            .collect();
        if forked.is_empty() {
            return Ok(());
        }
        let payloads: Vec<Payload> = self
            .records
            .iter()
            .map(|envelope| open_record(&self.vault_key, &self.header.vault_id, envelope))
            .collect::<Result<_, _>>()?;

        for item_id in forked {
            let head_ids = heads(item_id, &payloads)?;
            let head_payloads: Vec<&Payload> = payloads
                .iter()
                .filter(|payload| head_ids.contains(&payload.record_id))
                .collect();
            let first = *head_payloads.first().ok_or(VaultError::Integrity)?;
            let reference = body_bytes(first)?;
            let identical = head_payloads[1..].iter().all(|payload| {
                body_bytes(payload).is_ok_and(|bytes| bytes.as_slice() == reference.as_slice())
            });
            if !identical {
                continue;
            }
            self.write_resolution(first, &head_payloads)?;
        }
        Ok(())
    }

    /// Writes the record that closes a fork (ADR 0007, Forks and resolution). Its body is a copy of `chosen`'s body,
    /// its parents are all of `heads` in byte order, and its revision is one more than the largest revision of
    /// `heads`. It is sealed and committed like any record, so the item has one head after the write. The settle
    /// on open and the user's choice (`fork_review.rs`) both write through here.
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
}
