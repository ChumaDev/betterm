use crate::{Cursor, HeaderId, Manifest, PutOutcome, RecordId, RecordPage, SyncError};

/// What a backend can guarantee (ADR 0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// True when the backend checks `expected_*` on every header and manifest write.
    /// True for the server, false for folder and S3 backends.
    pub conditional_writes: bool,
}

/// A place where encrypted records, headers, and manifests are stored and synced.
///
/// Backends never decrypt anything, and they never encode a record. The vault encodes a record to
/// bytes and decodes them, so the backend sees only the id and the bytes (ADR 0011, D4). The accept
/// rule is the same for every backend (ADR 0007, lines 69 to 73):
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

    /// Lists the ids of the stored records, starting after `cursor`. `None` starts from the beginning.
    /// A backend without a server sequence returns the whole set with `next_cursor` set to `None`.
    async fn list_records(&self, cursor: Option<Cursor>) -> Result<RecordPage, SyncError>;

    /// Returns the bytes stored under `record_id`, or `None` if no record has that id.
    async fn get_record(&self, record_id: RecordId) -> Result<Option<Vec<u8>>, SyncError>;

    /// Stores `bytes` under `record_id` by the accept rule. The bytes are the vault's encoding of the record.
    async fn put_record(&self, record_id: RecordId, bytes: &[u8]) -> Result<PutOutcome, SyncError>;

    /// Lists the ids of the stored headers. The vault reads them, decodes them, and selects among them with
    /// `select_header` (ADR 0011, D3). The backend does not choose.
    async fn list_headers(&self) -> Result<Vec<HeaderId>, SyncError>;

    /// Returns the bytes of the header `header_id`, or `None` when no such header is stored (ADR 0011, D4).
    async fn get_header(&self, header_id: HeaderId) -> Result<Option<Vec<u8>>, SyncError>;

    /// Stores `bytes` under `header_id` by the accept rule: absent, store it (`Created`); identical bytes, `Identical`;
    /// different bytes, `Integrity`, and nothing is overwritten. `expected_header_revision` is the revision the caller
    /// last read, or `0` when no header exists yet (ADR 0007, PUT /v1/vault/header). Only a backend with
    /// `conditional_writes` checks it, and the folder backend has none (ADR 0011, D9).
    async fn put_header(
        &self,
        header_id: HeaderId,
        bytes: &[u8],
        expected_header_revision: u64,
    ) -> Result<PutOutcome, SyncError>;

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
