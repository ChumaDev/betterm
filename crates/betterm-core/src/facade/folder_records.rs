//! Record sync against a folder (ADR 0007, accept rule; ADR 0011, D4 and D15). The pass lists the folder once. It sends the
//! local records that the folder does not list, and it accepts the listed records that this vault does not hold, in batches:
//! the vault is written once per batch. A record the folder already lists is not sent again (ADR 0011, D15).

use std::collections::HashSet;

use betterm_sync::{PutOutcome, RecordId, SyncBackend, SyncError};
use betterm_vault::AcceptOutcome;

use super::Betterm;
use super::folder::folder_error;
use crate::error::{CoreError, ErrorCode};

/// The outcome of one folder record sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRecordSync {
    /// Records this device stored in the folder.
    pub pushed: usize,
    /// Records this device accepted from the folder.
    pub pulled: usize,
    /// Records whose parent has not arrived yet. They wait for the next sync (ADR 0007, PENDING).
    pub pending: Vec<RecordId>,
    /// Records that do not verify under this vault's key, or that conflict with a file under their name. They are not
    /// applied (THREAT_MODEL I49).
    pub refused: Vec<RecordId>,
}

/// What the pull did with the records the folder listed that this vault did not hold.
#[derive(Default)]
struct Pulled {
    accepted: usize,
    pending: Vec<RecordId>,
    refused: Vec<RecordId>,
}

impl Betterm {
    /// Stores the open vault's records that the folder does not list, then accepts the listed records this vault does not
    /// hold (ADR 0007, accept rule; ADR 0011, D4 and D15). A record whose parent is missing waits, and the pass repeats
    /// while any record is accepted.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `vault-integrity` when the folder holds a
    /// record that conflicts with one this vault holds, and `unreachable` when the folder cannot be read or written, or
    /// when the call runs past the pass deadline.
    pub async fn folder_record_sync(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderRecordSync, CoreError> {
        self.within_deadline(async {
            let _gate = self.folder_gate.lock().await;
            self.record_pass(backend).await
        })
        .await
    }

    /// The body of [`Betterm::folder_record_sync`]. The caller holds the folder gate.
    pub(super) async fn record_pass(
        &self,
        backend: &impl SyncBackend,
    ) -> Result<FolderRecordSync, CoreError> {
        let local = self
            .vault
            .with_open(|vault| vault.record_bytes().map_err(CoreError::from))?;
        let held: HashSet<RecordId> = local.iter().map(|(id, _)| *id).collect();
        // One listing serves the push and the pull (ADR 0011, D15).
        let listed: HashSet<RecordId> = backend
            .list_records(None)
            .await
            .map_err(folder_error)?
            .records
            .into_iter()
            .collect();

        let mut pushed = 0;
        let mut refused = Vec::new();
        for (record_id, bytes) in &local {
            if listed.contains(record_id) {
                continue;
            }
            match backend.put_record(*record_id, bytes).await {
                Ok(PutOutcome::Created) => pushed += 1,
                Ok(PutOutcome::Identical) => {}
                // A file appeared under this id after the listing, and it differs. It is refused, and the other records
                // still move.
                Err(SyncError::Integrity) => refused.push(*record_id),
                Err(error) => return Err(folder_error(error)),
            }
        }

        let waiting: Vec<RecordId> = listed
            .iter()
            .filter(|record_id| !held.contains(record_id))
            .copied()
            .collect();
        let pulled = self.pull_records(backend, waiting).await?;
        refused.extend(pulled.refused);
        Ok(FolderRecordSync {
            pushed,
            pulled: pulled.accepted,
            pending: pulled.pending,
            refused,
        })
    }

    /// Accepts the listed records in rounds. Each round is one batch, so the vault is written once per round. A round that
    /// accepts nothing ends the pass.
    async fn pull_records(
        &self,
        backend: &impl SyncBackend,
        waiting: Vec<RecordId>,
    ) -> Result<Pulled, CoreError> {
        // The bytes are fetched once. A record that is gone by the time it is fetched is not waited for.
        let mut fetched: Vec<(RecordId, Vec<u8>)> = Vec::new();
        for record_id in waiting {
            if let Some(bytes) = backend.get_record(record_id).await.map_err(folder_error)? {
                fetched.push((record_id, bytes));
            }
        }

        let mut pulled = Pulled::default();
        while !fetched.is_empty() {
            let batch: Vec<&[u8]> = fetched.iter().map(|(_, bytes)| bytes.as_slice()).collect();
            let outcomes = self
                .vault
                .with_open(|vault| vault.accept_records(&batch).map_err(CoreError::from))?;
            let mut progressed = false;
            let mut still_waiting = Vec::new();
            for ((record_id, bytes), outcome) in fetched.into_iter().zip(outcomes) {
                match outcome {
                    Ok(AcceptOutcome::Accepted) => {
                        pulled.accepted += 1;
                        progressed = true;
                    }
                    Ok(AcceptOutcome::Identical) => {}
                    Ok(AcceptOutcome::Pending) => still_waiting.push((record_id, bytes)),
                    // Bytes that do not verify or do not decode are refused. Every other error stops the pass.
                    Err(error) => {
                        let error = CoreError::from(error);
                        if error.code() != ErrorCode::VaultIntegrity {
                            return Err(error);
                        }
                        pulled.refused.push(record_id);
                    }
                }
            }
            fetched = still_waiting;
            if !progressed {
                break;
            }
        }
        pulled.pending = fetched
            .into_iter()
            .map(|(record_id, _)| record_id)
            .collect();
        Ok(pulled)
    }
}
