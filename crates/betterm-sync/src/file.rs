mod create;
mod layout;
pub mod names;
mod reads;

pub use create::Created;
pub use layout::{FolderLayout, Subdir};

use core::fmt;
use std::path::{Path, PathBuf};

use crate::{
    Capabilities, Cursor, Manifest, PutOutcome, RecordEnvelope, RecordId, RecordPage, SyncBackend,
    SyncError, VaultHeader,
};

/// Syncs through a local or shared folder, meant for Syncthing, iCloud Drive, Dropbox, and git folders.
///
/// Placeholder for the `SyncBackend` operations. The folder primitives in [`FolderLayout`] are implemented (M1): the
/// layout, the file names, and the no-replace create. The operations that decide what a write means (the record accept
/// rule, headers, and manifests) are Planned (M1). Every operation returns `SyncError::Unavailable` until then.
#[derive(Clone)]
pub struct FileBackend {
    root: PathBuf,
}

impl fmt::Debug for FileBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The root is a user folder, often inside a cloud-sync folder, so it is not printed.
        f.debug_struct("FileBackend").finish_non_exhaustive()
    }
}

impl FileBackend {
    /// Creates a backend that stores records under `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The folder that holds the records.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl SyncBackend for FileBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            conditional_writes: false,
        }
    }

    async fn list_records(&self, cursor: Option<Cursor>) -> Result<RecordPage, SyncError> {
        // M1: not implemented.
        let _ = cursor;
        Err(SyncError::Unavailable)
    }

    async fn get_record(&self, record_id: RecordId) -> Result<Option<RecordEnvelope>, SyncError> {
        // M1: not implemented.
        let _ = record_id;
        Err(SyncError::Unavailable)
    }

    async fn put_record(&self, record: &RecordEnvelope) -> Result<PutOutcome, SyncError> {
        // M1: not implemented.
        let _ = record;
        Err(SyncError::Unavailable)
    }

    async fn get_header(
        &self,
        header_revision: Option<u64>,
    ) -> Result<Option<VaultHeader>, SyncError> {
        // M1: not implemented.
        let _ = header_revision;
        Err(SyncError::Unavailable)
    }

    async fn put_header(
        &self,
        header: &VaultHeader,
        expected_header_revision: u64,
    ) -> Result<(), SyncError> {
        // M1: not implemented.
        let _ = (header, expected_header_revision);
        Err(SyncError::Unavailable)
    }

    async fn get_manifest(&self) -> Result<Option<Manifest>, SyncError> {
        // M1: not implemented.
        Err(SyncError::Unavailable)
    }

    async fn put_manifest(
        &self,
        manifest: &Manifest,
        expected_sequence: u64,
    ) -> Result<(), SyncError> {
        // M1: not implemented.
        let _ = (manifest, expected_sequence);
        Err(SyncError::Unavailable)
    }
}
