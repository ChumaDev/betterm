//! The folder operations as blocking calls, and the helper that runs them off the executor (ADR 0007, Folder layout).
//!
//! A folder can be a network share, where one call can block inside the kernel for a long time. On the executor, that
//! call would stop every other task. Each operation therefore runs on tokio's blocking pool. A deadline that the caller
//! sets still applies to the awaiting task. The blocked call itself cannot be interrupted, and it finishes on its own.

use super::{Created, FileBackend, Subdir, names};
use crate::{HeaderId, PutOutcome, RecordId, RecordPage, SyncError};

/// Runs `operation` on the blocking pool. A panic inside the operation is a bug, and it is resumed here, so it is not
/// reported as a folder outage. A task that is cancelled is `Unavailable`.
pub(super) async fn blocking<T, F>(operation: F) -> Result<T, SyncError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, SyncError> + Send + 'static,
{
    match tokio::task::spawn_blocking(operation).await {
        Ok(result) => result,
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        Err(_) => Err(SyncError::Unavailable),
    }
}

impl FileBackend {
    /// Every record name in the folder, as a page with no cursor.
    pub(super) fn records_page(&self) -> Result<RecordPage, SyncError> {
        let layout = self.layout();
        layout.require_root()?;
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

    pub(super) fn record_bytes(&self, record_id: RecordId) -> Result<Option<Vec<u8>>, SyncError> {
        let layout = self.layout();
        layout.require_root()?;
        layout.read_record(record_id)
    }

    /// The accept rule of ADR 0007 (lines 69 to 73). A file is never replaced, so a stored record never changes.
    pub(super) fn store_record(
        &self,
        record_id: RecordId,
        bytes: &[u8],
    ) -> Result<PutOutcome, SyncError> {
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

    pub(super) fn header_ids(&self) -> Result<Vec<HeaderId>, SyncError> {
        let layout = self.layout();
        layout.require_root()?;
        Ok(layout
            .list(Subdir::Headers)?
            .iter()
            .map(String::as_str)
            .filter_map(names::parse_header_file_name)
            .collect())
    }

    pub(super) fn header_bytes(&self, header_id: HeaderId) -> Result<Option<Vec<u8>>, SyncError> {
        let layout = self.layout();
        layout.require_root()?;
        layout.read_header(header_id)
    }

    /// A header file is never replaced, the same rule as a record (ADR 0011, D4).
    pub(super) fn store_header(
        &self,
        header_id: HeaderId,
        bytes: &[u8],
    ) -> Result<PutOutcome, SyncError> {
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

    /// Every manifest file's bytes. A file that vanished after the listing is skipped: the listing is a snapshot.
    pub(super) fn manifest_bytes(&self) -> Result<Vec<Vec<u8>>, SyncError> {
        let layout = self.layout();
        layout.require_root()?;
        let mut manifests = Vec::new();
        for name in layout.list(Subdir::Manifests)? {
            let Some((sequence, writer)) = names::parse_manifest_file_name(&name) else {
                continue;
            };
            if let Some(bytes) = layout.read_manifest(sequence, writer)? {
                manifests.push(bytes);
            }
        }
        Ok(manifests)
    }

    /// Writes this device's manifest. The name holds this device's writer, so two devices never write the same file.
    pub(super) fn store_manifest(
        &self,
        sequence: u64,
        bytes: &[u8],
    ) -> Result<PutOutcome, SyncError> {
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
