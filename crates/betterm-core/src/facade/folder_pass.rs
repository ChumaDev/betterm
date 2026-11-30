//! One folder sync pass: the header pass, the record pass and the manifest pass, in that order (ADR 0007, Sync cycle;
//! ADR 0011, D3, D4, D8 and D10). The manifest pass comes last, because the manifest lists the records the record pass
//! has stored. The timer that runs passes is Planned (M1).

use betterm_sync::SyncBackend;

use super::Betterm;
use super::folder::{FolderHeaderSync, FolderRecordSync};
use super::folder_manifest::FolderManifestSync;
use crate::error::CoreError;

/// The outcome of one folder sync pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSyncPass {
    pub header: FolderHeaderSync,
    pub records: FolderRecordSync,
    pub manifest: FolderManifestSync,
}

impl Betterm {
    /// Runs the header, record and manifest passes against `backend`, in that order.
    ///
    /// # Errors
    ///
    /// Returns the errors of the three passes: `vault-locked` or `vault-absent` when the vault is not open,
    /// `vault-integrity` for a folder state that conflicts with this vault, and `unreachable` when the folder cannot be
    /// read or written.
    pub async fn folder_sync_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderSyncPass, CoreError> {
        let header = self.folder_header_sync(backend).await?;
        let records = self.folder_record_sync(backend).await?;
        let manifest = self.folder_manifest_sync(backend).await?;
        Ok(FolderSyncPass {
            header,
            records,
            manifest,
        })
    }
}
