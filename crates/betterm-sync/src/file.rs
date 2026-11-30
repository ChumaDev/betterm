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
        let layout = self.layout();
        layout.ensure()?;
        let records = layout
            .list(Subdir::Records)?
            .iter()
            .map(String::as_str)
            .filter_map(names::parse_record_file_name)
            .collect();
        Ok(RecordPage {
            records,
            next_cursor: None,
        })
    }

    async fn get_record(&self, record_id: RecordId) -> Result<Option<Vec<u8>>, SyncError> {
        let layout = self.layout();
        layout.ensure()?;
        layout.read_record(record_id)
    }

    async fn put_record(&self, record_id: RecordId, bytes: &[u8]) -> Result<PutOutcome, SyncError> {
        // The accept rule of ADR 0007 (lines 69 to 73). A file is never replaced, so a stored record never changes.
        let layout = self.layout();
        layout.ensure()?;
        match layout.create_record(record_id, bytes)? {
            Created::New => Ok(PutOutcome::Created),
            Created::Existing => match layout.read_record(record_id)? {
                Some(stored) if stored == bytes => Ok(PutOutcome::Identical),
                Some(_) => Err(SyncError::Integrity),
                // The file was there a moment ago and is gone now. The write is unknown, so the caller retries.
                None => Err(SyncError::Unavailable),
            },
        }
    }

    async fn list_headers(&self) -> Result<Vec<HeaderId>, SyncError> {
        let layout = self.layout();
        layout.ensure()?;
        Ok(layout
            .list(Subdir::Headers)?
            .iter()
            .map(String::as_str)
            .filter_map(names::parse_header_file_name)
            .collect())
    }

    async fn get_header(&self, header_id: HeaderId) -> Result<Option<Vec<u8>>, SyncError> {
        let layout = self.layout();
        layout.ensure()?;
        layout.read_header(header_id)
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
        let layout = self.layout();
        layout.ensure()?;
        match layout.create_header(header_id, bytes)? {
            Created::New => Ok(PutOutcome::Created),
            Created::Existing => match layout.read_header(header_id)? {
                Some(stored) if stored == bytes => Ok(PutOutcome::Identical),
                Some(_) => Err(SyncError::Integrity),
                // The file was there a moment ago and is gone now. The write is unknown, so the caller retries.
                None => Err(SyncError::Unavailable),
            },
        }
    }

    async fn get_manifests(&self) -> Result<Vec<Vec<u8>>, SyncError> {
        let layout = self.layout();
        layout.ensure()?;
        let mut manifests = Vec::new();
        for name in layout.list(Subdir::Manifests)? {
            let Some((sequence, writer)) = names::parse_manifest_file_name(&name) else {
                continue;
            };
            // A file that vanished after the listing was taken is skipped: the listing is a snapshot of the folder.
            if let Some(bytes) = layout.read_manifest(sequence, writer)? {
                manifests.push(bytes);
            }
        }
        Ok(manifests)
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
        let layout = self.layout();
        layout.ensure()?;
        match layout.create_manifest(sequence, self.writer, bytes)? {
            Created::New => Ok(PutOutcome::Created),
            Created::Existing => match layout.read_manifest(sequence, self.writer)? {
                Some(stored) if stored == bytes => Ok(PutOutcome::Identical),
                Some(_) => Err(SyncError::Integrity),
                None => Err(SyncError::Unavailable),
            },
        }
    }
}
