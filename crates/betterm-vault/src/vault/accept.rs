//! Accepting records another device wrote (ADR 0007, accept rule; ADR 0011, D4). The folder backend stores the bytes.
//! The vault decodes them, checks them against the records it holds, and writes the file once for a batch.

use std::collections::HashMap;

use betterm_sync::RecordId;

use super::index::open_record;
use super::*;

/// What accepting a record did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptOutcome {
    /// The record is new, and the vault now holds it.
    Accepted,
    /// The vault already holds this record with the same bytes. Nothing changed.
    Identical,
    /// A parent of the record is not held yet. The record waits, and the caller offers it again later (ADR 0007).
    Pending,
}

impl Vault {
    /// The bytes of every local record, with the record id that names each one (ADR 0011, D4).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Format`] when a record cannot be encoded.
    pub fn record_bytes(&self) -> Result<Vec<(RecordId, Vec<u8>)>, VaultError> {
        self.records
            .iter()
            .map(|record| Ok((record.record_id, file::encode_record_bytes(record)?)))
            .collect()
    }

    /// Accepts one record from its bytes. See [`Vault::accept_records`].
    ///
    /// # Errors
    ///
    /// As [`Vault::accept_records`], for the one record.
    pub fn accept_record_bytes(&mut self, bytes: &[u8]) -> Result<AcceptOutcome, VaultError> {
        match self.accept_records(&[bytes])?.pop() {
            Some(outcome) => outcome,
            None => Err(VaultError::Format),
        }
    }

    /// Accepts a batch of records, in the order given, and returns the outcome of each one. A record is verified under this
    /// vault's key and checked against the records held and the ones accepted earlier in the batch. The index is rebuilt
    /// and the file is written once, after the whole batch, and only when a record was accepted. The memory changes after
    /// the write. Forks are kept, not resolved, except identical ones, which settle as the open path settles them.
    ///
    /// A record that fails does not stop the others. The outcome of each record is its own `Result`.
    ///
    /// # Errors
    ///
    /// Returns the error of the index or of the write, which leaves the vault as it was. The per-record errors are
    /// [`VaultError::Integrity`] for bytes that do not verify, or for a record with the same id and other bytes, and
    /// [`VaultError::Format`] for bytes that are not one record.
    pub fn accept_records<B: AsRef<[u8]>>(
        &mut self,
        batch: &[B],
    ) -> Result<Vec<Result<AcceptOutcome, VaultError>>, VaultError> {
        let mut candidate = self.records.clone();
        let mut index: HashMap<RecordId, usize> = candidate
            .iter()
            .enumerate()
            .map(|(at, record)| (record.record_id, at))
            .collect();
        let outcomes: Vec<_> = batch
            .iter()
            .map(|bytes| self.accept_one(bytes.as_ref(), &mut candidate, &mut index))
            .collect();
        if candidate.len() == self.records.len() {
            return Ok(outcomes);
        }

        let entries = index_records(&self.vault_key, &self.header.vault_id, &candidate)?;
        let mut header = self.header.clone();
        seal_header(&self.vault_key, &mut header, candidate.len())?;
        let refs: Vec<&RecordEnvelope> = candidate.iter().collect();
        file::write_atomic(&self.path, &file::encode(&header, &refs)?)?;
        self.header = header;
        self.records = candidate;
        self.entries = entries;
        self.settle_identical_forks()?;
        Ok(outcomes)
    }

    /// Checks one record against the candidate set, and adds it when it is new and its parents are present.
    fn accept_one(
        &self,
        bytes: &[u8],
        candidate: &mut Vec<RecordEnvelope>,
        index: &mut HashMap<RecordId, usize>,
    ) -> Result<AcceptOutcome, VaultError> {
        let envelope = file::decode_record_bytes(bytes)?;
        if let Some(&at) = index.get(&envelope.record_id) {
            return if candidate[at] == envelope {
                Ok(AcceptOutcome::Identical)
            } else {
                Err(VaultError::Integrity)
            };
        }
        // The record must verify before its parents are considered. A damaged record is an integrity error, not a record
        // that waits for a parent (ADR 0007, Verification).
        open_record(&self.vault_key, &self.header.vault_id, &envelope)?;
        if envelope
            .parents
            .iter()
            .any(|parent| !index.contains_key(parent))
        {
            return Ok(AcceptOutcome::Pending);
        }
        index.insert(envelope.record_id, candidate.len());
        candidate.push(envelope);
        Ok(AcceptOutcome::Accepted)
    }
}
