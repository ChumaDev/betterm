//! Head detection and fork resolution (ADR 0007).
//!
//! A head is a verified current-epoch record that no other verified current-epoch record lists as a
//! parent. More than one head for one item is a fork. The user picks a body or a combined body, and
//! the resolution is one new record whose parents are all the heads. No record is dropped.
//!
//! The function takes verified payloads, not envelopes. The item id is inside the encrypted payload
//! (ADR 0007, Record format), so only a decrypted payload says which item a record belongs to.
//!
//! Done in M1: `heads` and its property tests (`merge/tests.rs`, run with the `merge` filter). The index
//! keeps every head of an item and marks a fork (`vault/index.rs`), and an identical-body fork is settled
//! with one resolution record on open (`vault/settle.rs`). Not yet done: the user's choice of a body for a
//! fork with different bodies (ARCHITECTURE 13).

use std::collections::HashSet;

use betterm_sync::RecordId;

use crate::{ItemId, Payload, VaultError};

#[cfg(test)]
#[path = "merge/tests.rs"]
mod tests;

/// Returns the heads of one item among `payloads`, which must already be verified. Payloads of other items
/// are ignored. The result is sorted by record id, so it does not depend on the order of `payloads`.
///
/// An item with no records has no heads, and the result is an empty list.
///
/// # Errors
///
/// Returns [`VaultError::Integrity`] when the same record id appears twice, because a record is stored once
/// (ADR 0007, Record format).
pub fn heads(item_id: ItemId, payloads: &[Payload]) -> Result<Vec<RecordId>, VaultError> {
    let own: Vec<&Payload> = payloads
        .iter()
        .filter(|payload| payload.item_id == item_id)
        .collect();

    let mut seen = HashSet::with_capacity(own.len());
    for payload in &own {
        if !seen.insert(payload.record_id) {
            return Err(VaultError::Integrity);
        }
    }

    let listed: HashSet<RecordId> = own
        .iter()
        .flat_map(|payload| payload.parents.iter().copied())
        .collect();
    let mut heads: Vec<RecordId> = own
        .iter()
        .map(|payload| payload.record_id)
        .filter(|record_id| !listed.contains(record_id))
        .collect();
    heads.sort_by_key(|id| id.0);
    Ok(heads)
}
