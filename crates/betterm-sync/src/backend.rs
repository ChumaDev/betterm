use crate::{
    Cursor, Manifest, PutOutcome, RecordEnvelope, RecordId, RecordPage, SyncError, VaultHeader,
};

/// What a backend can guarantee (ADR 0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// True when the backend checks `expected_*` on every header and manifest write.
    /// True for the server, false for folder and S3 backends.
    pub conditional_writes: bool,
}

/// A place where encrypted records, headers, and manifests are stored and synced.
///
/// Backends never decrypt anything. The accept rule is the same for every
/// backend (ADR 0007):
///
/// - `record_id` absent: store it (`Created`).
/// - `record_id` present with identical bytes: `Identical`, a success.
/// - `record_id` present with different bytes: `Integrity`. Nothing is overwritten.
///
/// Record operations never read a revision number. Header and manifest writes
/// check an expected version, and only those checks use `PreconditionFailed`
/// (CLAUDE.md rule 12).
#[allow(
    async_fn_in_trait,
    reason = "Betterm calls backends through concrete types, so the auto-trait bounds the lint asks for are not needed yet"
)]
pub trait SyncBackend {
    /// Reports which conditional writes this backend enforces.
    fn capabilities(&self) -> Capabilities;

    /// Lists records in server sequence order, starting after `cursor`. `None` starts from the beginning.
    /// A backend without a server sequence returns the whole set with `next_cursor` set to `None`.
    async fn list_records(&self, cursor: Option<Cursor>) -> Result<RecordPage, SyncError>;

    /// Returns the record with `record_id`, or `None` if it is not stored.
    async fn get_record(&self, record_id: RecordId) -> Result<Option<RecordEnvelope>, SyncError>;

    /// Stores `record` under the accept rule.
    async fn put_record(&self, record: &RecordEnvelope) -> Result<PutOutcome, SyncError>;

    /// Returns the header with `header_revision`, or the current header when `header_revision` is `None`.
    /// Returns `None` when no such header is stored.
    async fn get_header(
        &self,
        header_revision: Option<u64>,
    ) -> Result<Option<VaultHeader>, SyncError>;

    /// Stores `header`. `expected_header_revision` is the revision the caller last read, or `0`
    /// when no header exists yet (ARCHITECTURE section 8, PUT /v1/vault/header).
    ///
    /// A backend with `conditional_writes` returns `PreconditionFailed` when the stored revision differs.
    /// A folder backend writes a file whose name carries the revision and a writer suffix. Two writers
    /// then leave two headers, which the user sees as a header fork.
    async fn put_header(
        &self,
        header: &VaultHeader,
        expected_header_revision: u64,
    ) -> Result<(), SyncError>;

    /// Returns the current manifest, or `None` if no manifest exists.
    async fn get_manifest(&self) -> Result<Option<Manifest>, SyncError>;

    /// Stores `manifest`. `expected_sequence` is the sequence the caller last read, or `0` when no
    /// manifest exists (ARCHITECTURE section 8, PUT /v1/vault/manifest).
    async fn put_manifest(
        &self,
        manifest: &Manifest,
        expected_sequence: u64,
    ) -> Result<(), SyncError>;
}
