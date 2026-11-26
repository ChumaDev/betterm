//! Head detection and fork resolution (ADR 0007).
//!
//! A head is a verified current-epoch record that no other verified current-epoch record lists as a
//! parent. More than one head for one item is a fork. The user picks a body or a combined body, and
//! the resolution is one new record whose parents are all the heads. No record is dropped.
//!
//! The function takes verified payloads, not envelopes. The item id is inside the encrypted payload
//! (ADR 0007, Record format), so only a decrypted payload says which item a record belongs to.
//!
//! M1: not implemented. The M1 implementation adds property tests (project rule 3).

use betterm_sync::RecordId;

use crate::{ItemId, Payload, VaultError};

/// Returns the heads of one item among `payloads`, which must already be verified.
///
/// # Errors
///
/// Returns [`VaultError::NotImplemented`] until milestone M1. The function never
/// returns an empty list as a placeholder, because an empty list would look like valid output.
pub fn heads(item_id: ItemId, payloads: &[Payload]) -> Result<Vec<RecordId>, VaultError> {
    let _ = (item_id, payloads);
    Err(VaultError::NotImplemented)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_is_an_error_until_m1() {
        assert_eq!(heads(ItemId([0; 16]), &[]), Err(VaultError::NotImplemented));
    }
}
