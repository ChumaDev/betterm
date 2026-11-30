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

            let revision = head_payloads
                .iter()
                .map(|payload| payload.revision)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or(VaultError::Format)?;
            // The body is copied through the codec, because a payload is not Clone (CLAUDE.md rule 11).
            let mut resolved = decode_payload(encode_payload(first)?.as_slice())?;
            resolved.record_id = RecordId(random_array::<16>()?);
            resolved.parents = head_ids;
            resolved.revision = revision;

            let envelope = self.seal_payload(&resolved)?;
            let entry = Entry {
                item_id,
                item_type: resolved.item_type,
                head: resolved.record_id,
                heads: vec![resolved.record_id],
                head_index: self.records.len(),
                revision,
                live: matches!(resolved.body, Body::Item(_)),
                forked: false,
            };
            self.commit(envelope, entry)?;
        }
        Ok(())
    }
}
