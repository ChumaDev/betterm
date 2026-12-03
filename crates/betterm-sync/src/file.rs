mod blocking;
mod create;
mod layout;
pub mod names;
mod reads;

pub use create::Created;
pub use layout::{FolderLayout, Subdir};

use core::fmt;
use std::path::{Path, PathBuf};

use crate::{
    Capabilities, Cursor, HeaderId, PutOutcome, RecordId, RecordPage, SyncBackend, SyncError,
};
use blocking::blocking;

/// Syncs through a local or shared folder, meant for Syncthing, iCloud Drive, Dropbox, and git folders.
///
/// The record operations are implemented (M1). They apply the accept rule of ADR 0007 to the bytes of a record, through
/// [`FolderLayout`]: a record or a header is created without replacing a file, an identical repeat is `Identical`, and a
/// different repeat is `Integrity`. The manifest operations (M1) keep every manifest file, and this device writes its
/// manifests under its own writer (ADR 0007, Folder layout; ADR 0011, D8).
#[derive(Clone)]
pub struct FileBackend {
    root: PathBuf,
    /// The writer identifier of this device. It names the manifest files this backend writes.
    writer: names::WriterId,
}

impl fmt::Debug for FileBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The root is a user folder, often inside a cloud-sync folder, so it is not printed.
        f.debug_struct("FileBackend").finish_non_exhaustive()
    }
}

impl FileBackend {
    /// Creates a backend that stores records under `root`, and writes its manifests as `writer`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, writer: names::WriterId) -> Self {
        Self {
            root: root.into(),
            writer,
        }
    }

    /// The folder that holds the records.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn layout(&self) -> FolderLayout {
        FolderLayout::new(self.root.clone())
    }
}

impl SyncBackend for FileBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            conditional_writes: false,
        }
    }

    async fn list_records(&self, cursor: Option<Cursor>) -> Result<RecordPage, SyncError> {
        // A folder has no server sequence, so the cursor is ignored and the page is the whole set.
        let _ = cursor;
        let this = self.clone();
        blocking(move || this.records_page()).await
    }

    async fn get_record(&self, record_id: RecordId) -> Result<Option<Vec<u8>>, SyncError> {
        let this = self.clone();
        blocking(move || this.record_bytes(record_id)).await
    }

    async fn put_record(&self, record_id: RecordId, bytes: &[u8]) -> Result<PutOutcome, SyncError> {
        let this = self.clone();
        let bytes = bytes.to_vec();
        blocking(move || this.store_record(record_id, &bytes)).await
    }

    async fn list_headers(&self) -> Result<Vec<HeaderId>, SyncError> {
        let this = self.clone();
        blocking(move || this.header_ids()).await
    }

    async fn get_header(&self, header_id: HeaderId) -> Result<Option<Vec<u8>>, SyncError> {
        let this = self.clone();
        blocking(move || this.header_bytes(header_id)).await
    }

    async fn put_header(
        &self,
        header_id: HeaderId,
        bytes: &[u8],
        expected_header_revision: u64,
    ) -> Result<PutOutcome, SyncError> {
        // A folder has no conditional writes, so the expected revision is not checked here (ADR 0011, D9). The accept
        // rule is the record rule: a header file is never replaced.
        let _ = expected_header_revision;
        let this = self.clone();
        let bytes = bytes.to_vec();
        blocking(move || this.store_header(header_id, &bytes)).await
    }

    async fn get_manifests(&self) -> Result<Vec<Vec<u8>>, SyncError> {
        let this = self.clone();
        blocking(move || this.manifest_bytes()).await
    }

    async fn put_manifest(
        &self,
        sequence: u64,
        bytes: &[u8],
        expected_sequence: u64,
    ) -> Result<PutOutcome, SyncError> {
        // A folder cannot check the expected sequence (ADR 0011, D8). The name holds this device's writer, so two devices
        // never write the same file, and a repeat of this device's own file must match it.
        let _ = expected_sequence;
        let this = self.clone();
        let bytes = bytes.to_vec();
        blocking(move || this.store_manifest(sequence, &bytes)).await
    }
}
