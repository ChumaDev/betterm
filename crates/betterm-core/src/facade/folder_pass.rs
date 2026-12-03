//! One folder sync pass: the header, record and manifest passes, in that order, under one folder gate (ADR 0007, Sync
//! cycle; ADR 0011, D3, D4, D8 and D10). The manifest pass comes last, because the manifest lists the records the record
//! pass has stored. The timer that runs passes is in `folder_timer`.

use std::future::Future;
use std::sync::Arc;

use betterm_sync::SyncBackend;

use super::Betterm;
use super::folder::FolderHeaderSync;
use super::folder_manifest::FolderManifestSync;
use super::folder_records::FolderRecordSync;
use crate::error::{CoreError, ErrorCode};
use crate::vault::VaultSlot;
use crate::vault::missing::unix_now;

/// The outcome of one folder sync pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSyncPass {
    pub header: FolderHeaderSync,
    pub records: FolderRecordSync,
    pub manifest: FolderManifestSync,
}

impl Betterm {
    /// Runs the header, record and manifest passes against `backend`, in that order, for at most the pass deadline. No other
    /// folder operation of this vault starts while the pass runs. A pass that the deadline cuts can leave a call running
    /// (ARCHITECTURE section 10).
    ///
    /// # Errors
    ///
    /// Returns the errors of the three passes: `vault-locked` or `vault-absent` when the vault is not open, `vault-integrity`
    /// for a folder state that conflicts with this vault, and `unreachable` when the folder cannot be read or written, or
    /// the pass runs past the deadline.
    pub async fn folder_sync_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderSyncPass, CoreError> {
        self.within_deadline(self.sync_pass(backend)).await
    }

    /// The three passes under the folder gate, with no deadline of their own. The timer runs them under its own deadline.
    pub(super) async fn sync_pass(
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

    /// The instant at which the pass deadline of a call that starts now runs out (ADR 0011, D12). A call with two folder
    /// steps, such as the gate and then the folder reads, shares this one deadline.
    pub(super) fn deadline(&self) -> tokio::time::Instant {
        tokio::time::Instant::now() + self.pass_deadline
    }

    /// Takes the folder gate, for as long as `deadline` allows.
    pub(super) async fn gate_until(
        &self,
        deadline: tokio::time::Instant,
    ) -> Result<tokio::sync::MutexGuard<'_, ()>, CoreError> {
        tokio::time::timeout_at(deadline, self.folder_gate.lock())
            .await
            .map_err(|_elapsed| CoreError::of(ErrorCode::Unreachable))
    }

    /// Runs `work` until `deadline`. A call that the deadline cuts is not stopped (ARCHITECTURE section 10).
    pub(super) async fn until<T>(
        &self,
        deadline: tokio::time::Instant,
        work: impl Future<Output = Result<T, CoreError>>,
    ) -> Result<T, CoreError> {
        match tokio::time::timeout_at(deadline, work).await {
            Ok(outcome) => outcome,
            Err(_elapsed) => Err(CoreError::of(ErrorCode::Unreachable)),
        }
    }

    /// Runs `work` for at most the pass deadline. A call that the deadline cuts is not stopped (ARCHITECTURE section 10).
    pub(super) async fn within_deadline<T>(
        &self,
        work: impl Future<Output = Result<T, CoreError>>,
    ) -> Result<T, CoreError> {
        match tokio::time::timeout(self.pass_deadline, work).await {
            Ok(outcome) => outcome,
            Err(_elapsed) => Err(CoreError::of(ErrorCode::Unreachable)),
        }
    }

    /// Runs `work` on the blocking pool with the vault slot. Argon2id runs there, not on the runtime thread (ADR 0009). A
    /// panic in `work` is resumed here.
    pub(super) async fn on_vault_blocking<T>(
        &self,
        work: impl FnOnce(&VaultSlot) -> Result<T, CoreError> + Send + 'static,
    ) -> Result<T, CoreError>
    where
        T: Send + 'static,
    {
        let vault: Arc<VaultSlot> = Arc::clone(&self.vault);
        match tokio::task::spawn_blocking(move || work(&vault)).await {
            Ok(outcome) => outcome,
            Err(error) => match error.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                Err(_) => Err(CoreError::of(ErrorCode::VaultIo)),
            },
        }
    }
}
