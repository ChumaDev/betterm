use betterm_sync::{PutOutcome, RecordEnvelope, RecordId};

use crate::VaultError;

/// Encrypted local store for records (ARCHITECTURE section 7.6).
///
/// Implementations keep records as they are. They never see plaintext and
/// never hold the Vault Key.
pub trait VaultStore {
    /// Returns every stored record, including tombstones and superseded history.
    fn list(&self) -> Result<Vec<RecordEnvelope>, VaultError>;

    /// Returns the record with `record_id`, or `None` if it is not stored.
    fn get(&self, record_id: RecordId) -> Result<Option<RecordEnvelope>, VaultError>;

    /// Stores `record` under the accept rule of ADR 0007.
    ///
    /// Absent: stored, `Created`. Present with identical bytes: `Identical`. Present with different
    /// bytes: `VaultError::Integrity`, and nothing is overwritten. No check reads a revision number.
    fn put(&mut self, record: &RecordEnvelope) -> Result<PutOutcome, VaultError>;
}
