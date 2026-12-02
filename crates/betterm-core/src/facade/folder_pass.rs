//! One folder sync pass: the header, record and manifest passes, in that order, under one folder gate (ADR 0007, Sync
//! cycle; ADR 0011, D3, D4, D8 and D10). The manifest pass comes last, because the manifest lists the records the record
//! pass has stored. The timer that runs passes is in `folder_timer`.

use betterm_sync::SyncBackend;

use super::Betterm;
use super::folder::{FolderHeaderSync, FolderRecordSync};
use super::folder_manifest::FolderManifestSync;
use crate::error::CoreError;
use crate::vault::missing::unix_now;

/// The outcome of one folder sync pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSyncPass {
    pub header: FolderHeaderSync,
    pub records: FolderRecordSync,
    pub manifest: FolderManifestSync,
}

impl Betterm {
    /// Runs the header, record and manifest passes against `backend`, in that order. No other folder operation of this vault starts while the pass runs. A pass that a deadline cuts can leave a call running (ARCHITECTURE section 10).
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
        let _gate = self.folder_gate.lock().await;
        let header = self.header_pass(backend).await?;
        let records = self.record_pass(backend).await?;
        let manifest = self.manifest_pass(backend, unix_now()).await?;
        Ok(FolderSyncPass {
            header,
            records,
            manifest,
        })
    }
}
